# Архитектура

Плагин собран как единый нативный бинарник Rust без внешних рантаймов (Python/Node.js). Бизнес-логика, OAuth, API Twir, GraphQL WebSocket подписки и рендеринг кнопок полностью отделены от OpenAction, поэтому один и тот же код работает в OpenDeck (в т.ч. на Fifine AmpliGame D6), Elgato Stream Deck, StreamDock, встроенной Virtual Web Deck и в будущих Direct HID адаптерах.

## Общая картина

```
┌───────────────────────────┐       OpenAction WS       ┌─────────────────────────────┐
│ OpenDeck / Elgato / D6    │ ◄───────────────────────► │ twir-deck-openaction        │
│ + Property Inspector (PI) │                           │ main.rs / actions / presets │
└─────────────┬─────────────┘                           └──────────────┬──────────────┘
              │ openUrl(127.0.0.1:38417/?slot=...)                     │
              ▼                                                        │ ServerNotification
┌───────────────────────────┐       HTTP JSON / SPA     ┌──────────────▼──────────────┐
│ Браузер: Web Configurator │ ◄───────────────────────► │ twir-deck-server (Axum)     │
│ и Virtual Web Deck        │                           │ 127.0.0.1:38417             │
└───────────────────────────┘                           └──────────────┬──────────────┘
                                                                       │
                          ┌────────────────────────────────────────────┴───────────────┐
                          ▼                                                            ▼
           ┌──────────────────────────────┐                             ┌──────────────────────────────┐
           │ twir-deck-core               │                             │ twir-deck-render             │
           │ ActionEngine / TwirClient    │                             │ ButtonRenderer (resvg)       │
           │ RealtimeHandle (GraphQL WS)  │                             │ SVG templates + 21 icons     │
           │ OAuthManager / ConfigStore   │                             │ PNG & 180°-rotated JPEG      │
           │ ButtonSlot / SlotFrameCache  │                             └──────────────────────────────┘
           └──────────────┬───────────────┘
                          │ HTTPS REST + WSS /api/query (graphql-transport-ws)
                          │ OAuth 2.1 Bearer + X-Channel-ID
                          ▼
           ┌──────────────────────────────┐
           │ Twir API (twir.app/api или   │
           │ self-hosted api_base_url)    │
           └──────────────────────────────┘
```

## Слои (крейты workspace)

| Крейт                           | Отвечает за                                                                                         | Не знает про                               |
| ------------------------------- | --------------------------------------------------------------------------------------------------- | ------------------------------------------ |
| `crates/twir-deck-core`         | `AppConfig`/`ConfigStore`, `OAuthManager`, `TwirClient`, `RealtimeHandle`, `ButtonSlot`, `ActionEngine`, `SlotFrameCache`, `PressDetector` | OpenAction, Axum, SVG/PNG рендер, USB HID  |
| `crates/twir-deck-render`       | `ButtonRenderer` (`resvg` + `tiny-skia` + `image`), 5 SVG-шаблонов, `{{placeholder}}`, 21 иконка    | HTTP, Twir API, OpenAction, OAuth          |
| `crates/twir-deck-server`       | Встроенный Axum-сервер (`127.0.0.1`), SPA конфигуратора (`static/index.html`), превью, Virtual Deck | OpenAction SDK, конкретные деки            |
| `crates/twir-deck-openaction`   | Composition root (`main.rs`), 13 OpenAction экшенов (`actions.rs`), дефолтные пресеты (`presets.rs`), `twir-render-icons` | детали внутренней реализации OAuth/SVG |

Направление зависимостей строго однонаправленное:

```
twir-deck-openaction ─┬─► twir-deck-server ─┬─► twir-deck-render ─► twir-deck-core
                      │                     └─────────────────────► twir-deck-core
                      └───────────────────────────────────────────► twir-deck-core
```

## Жизненный цикл события

### Нажатие кнопки / поворот энкодера

1. Хост (OpenDeck / Elgato) присылает `key_down` → `PressDetector::on_key_down` фиксирует `Instant::now()` для `instance_id`.
2. При `key_up` → `PressDetector::on_key_up` сравнивает длительность с `long_press_ms` (по умолчанию `550 мс`) и возвращает `SlotEvent::ShortPress` или `SlotEvent::LongPress`.
   Для энкодеров события приходят напрямую как `SlotEvent::DialRotate { ticks, pressed }` и `SlotEvent::DialPress`.
3. `PluginRuntime::execute_and_render` гарантирует наличие `SlotConfig` (приоритет: сохранённый `config.json` → настройки OpenAction → пресет из `presets.rs`).
4. `ActionEngine::handle_event` выполняет операцию через `TwirClient`, обновляет `LiveStateCache` и возвращает `SlotRuntimeState` (состояние, `vars`, `progress`, `primary_value`, `is_on`).
   - При `CoreError::NotAuthenticated` слот переводится в `ButtonStateKind::Offline`.
   - При другой ошибке — в `ButtonStateKind::Error` + вызывается `instance.show_alert()`.
5. `ButtonRenderer::render` собирает `ButtonRenderInput` (`visual` + `runtime` + `capabilities`), считает SHA-256 `state_hash()` и возвращает `ButtonFrame` (из кэша до 256 записей или после рендера).
6. `SlotFrameCache::should_push` проверяет, изменился ли хэш для этого слота. Если кадр новый — сбрасывается нативный заголовок (`set_title("")`) и отправляется `set_image(data_uri)`.

### Real-Time GraphQL WS, локальный тик BRB и REST-фоллбэк

- **Динамический набор подписок (`RealtimeHandle`):** при появлении/исчезновении кнопок (`will_appear` / `will_disappear` / `SlotUpdated`) `PluginRuntime::sync_realtime_topics` вычисляет объединение нужных `RealtimeTopic` и обновляет подписки на открытом соединении (`subscribe` / `complete`) без лишних реконнектов.
- **Первичная гидратация:** при получении `RealtimeEvent::Connected` видимые live-кнопки один раз гидратируются через REST (включая `GET /v1/channels/overlays/brb/state` для точного `ends_at`), после чего обновления приходят по push из WS.
- **Локальный посекундный отсчёт BRB:** пока в `LiveStateCache` активен BRB-таймер, лёгкий 1-секундный таймер в `main.rs` пересчитывает `ends_at - Utc::now()` локально (`sync_instance_from_live`, ноль сетевых запросов) и пушит кадр в деку только при смене `MM:SS`.
- **Умный фоновый REST-поллинг:** раз в `poll_interval_ms` (по умолчанию `3500 мс`) обходит видимые кнопки. Если все топики кнопки активно обслуживаются GraphQL WS (`is_slot_covered_by_realtime`), избыточные REST-запросы пропускаются (для `Live Stats` локально пересчитывается uptime). При недоступности OAuth WS (`FallbackPolling`, например на сервере без `!577`) поллинг прозрачно берёт на себя все кнопки.
- **Живые правки из Web Configurator:** `twir-deck-server` публикует `ServerNotification`:
  - `SlotUpdated { slot_id, config }` → `main.rs` обновляет `realtime` топики, `instance.set_settings` и перерисовывает кнопку (`force = true`).
  - `AuthChanged` / `ConfigChanged` → сбрасывает `LiveStateCache`, переподключает `RealtimeHandle` и принудительно обновляет все видимые кнопки.

## Кросс-дековый контракт `ButtonSlot`

Вся логика завязана не на OpenAction, а на универсальные типы в `crates/twir-deck-core/src/slot.rs`:

- `SlotId = String` — непрозрачный идентификатор слота (`instance_id` в OpenAction, произвольный ID в Virtual Deck, индекс клавиши в HID).
- `SlotCapabilities { pixel_size, supports_dial, image_format }` — описывает размер экрана кнопки (например `144` для OpenAction/Elgato, `105` для Direct HID Fifine D6), наличие энкодера и формат кадра (`ImageFormat::Png` или `ImageFormat::JpegRotated180`).
- `SlotEvent` — нормализованные события ввода (`KeyDown`, `KeyUp`, `ShortPress`, `LongPress`, `DialRotate`, `DialPress`).
- `ButtonFrame` — готовый кадр с сырыми `bytes` (для Direct HID) и `data_uri` (`data:image/png;base64,...` для OpenAction/Web).

Чтобы добавить новый адаптер (например, прямой USB HID для Fifine D6 без OpenDeck), достаточно создать крейт `crates/twir-deck-hid`, подписаться на `ConfigStore`/`ServerNotification`/`RealtimeHandle`, передавать события в `ActionEngine::handle_event` и отправлять `ButtonFrame.bytes` (с `ImageFormat::JpegRotated180`) в устройство.

## Рендеринг и кэширование

`ButtonRenderer` (`crates/twir-deck-render/src/lib.rs`) инициализирует `fontdb::Database` один раз при старте (`load_system_fonts`) и хранит потокобезопасный кэш на 256 кадров (`HashMap<[u8; 32], ButtonFrame>`):

1. `templates::build_svg` резолвит палитру по `runtime.state` + оверрайды `visual.states[state]`, санитизирует CSS-цвета (`sanitize_color`), интерполирует `{{key}}` из `runtime.vars` и экранирует XML (`xml_escape`).
2. `resvg::usvg::Tree::from_str` + `resvg::render` растеризуют SVG в `tiny_skia::Pixmap` нужного размера (`32..=512`).
3. Premultiplied RGBA разворачивается в обычный RGBA перед кодированием в PNG или в 180°-повёрнутый RGB JPEG (`image::imageops::rotate180`).

## Безопасность и ошибки

- `unsafe_code = "forbid"` в корневом `Cargo.toml`.
- `CoreError` (`thiserror` в `twir-deck-core`) разделяет `NotAuthenticated`, `OAuth { code, description }`, `Api { status, message }`, `Config`, `Http`, `Io`, `Json`, `InvalidUrl`.
- `twir-deck-server` маппит `CoreError` в HTTP-статусы (`401`, `400`, статус upstream API или `500`) с JSON-телом `{ "error": "..." }`.
- Секретные токены из `tokens.json` никогда не попадают в `AuthStatus`, ответы локального HTTP API, Property Inspector или `tracing`-логи.
- Логи `tracing_subscriber` направлены строго в `stderr` (`RUST_LOG`, по умолчанию `info`).
