[English](../architecture.md) | **Русский**

# Архитектура

Twir Stream Deck собирается в единый нативный Rust-бинарник без внешних сред выполнения (без Python и Node.js). Доменная логика, OAuth, клиенты Twir REST и GraphQL WebSocket, а также SVG-рендеринг кнопок полностью отделены от OpenAction, поэтому одно и то же ядро обслуживает **OpenDeck** (включая Fifine AmpliGame D6), **Elgato Stream Deck**, **StreamDock**, встроенную **Virtual Web Deck** и будущие прямые USB HID адаптеры.

## Общая схема

```text
┌───────────────────────────┐       OpenAction WS       ┌─────────────────────────────┐
│ OpenDeck / Elgato / D6    │ ◄───────────────────────► │ twir-deck-openaction        │
│ + Property Inspector (PI) │                           │ main.rs / actions / presets │
└─────────────┬─────────────┘                           └──────────────┬──────────────┘
              │ openUrl(127.0.0.1:38417/?slot=...)                     │
              ▼                                                        │ ServerNotification
┌───────────────────────────┐       HTTP JSON / SPA     ┌──────────────▼──────────────┐
│ Browser: Web Configurator │ ◄───────────────────────► │ twir-deck-server (Axum)     │
│ & Virtual Web Deck        │                           │ 127.0.0.1:38417             │
└───────────────────────────┘                           └──────────────┬──────────────┘
                                                                       │
                          ┌────────────────────────────────────────────┴───────────────┐
                          ▼                                                            ▼
           ┌──────────────────────────────┐                             ┌──────────────────────────────┐
           │ twir-deck-core               │                             │ twir-deck-render             │
           │ ActionEngine / TwirClient    │                             │ ButtonRenderer (resvg)       │
           │ RealtimeHandle (GraphQL WS)  │                             │ 5 SVG templates + 21 icons   │
           │ OAuthManager / ConfigStore   │                             │ PNG & 180°-rotated JPEG      │
           │ ButtonSlot / SlotFrameCache  │                             └──────────────────────────────┘
           └──────────────┬───────────────┘
                          │ HTTPS REST + WSS /api/query (graphql-transport-ws)
                          │ OAuth 2.1 Bearer + X-Channel-ID
                          ▼
           ┌──────────────────────────────┐
           │ Twir API (twir.app/api or    │
           │ self-hosted api_base_url)    │
           └──────────────────────────────┘
```

## Крейты воркспейса

| Крейт                         | Ответственность                                                                                                     | Не должен зависеть от                     |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------- | ----------------------------------------- |
| `crates/twir-deck-core`       | `AppConfig`/`ConfigStore`, `OAuthManager`, `TwirClient`, `RealtimeHandle`, `ButtonSlot`, `ActionEngine`, `SlotFrameCache`, `PressDetector` | OpenAction, Axum, SVG/PNG рендеринг, HID |
| `crates/twir-deck-render`     | `ButtonRenderer` (`resvg` + `tiny-skia` + `image`), 5 SVG-шаблонов, интерполятор `{{placeholder}}`, 21 иконка       | HTTP, Twir API, OpenAction, OAuth         |
| `crates/twir-deck-server`     | Встроенный сервер Axum (`127.0.0.1`), Studio SPA (`static/index.html`), живой превью, Virtual Web Deck               | OpenAction SDK, аппаратные адаптеры       |
| `crates/twir-deck-openaction` | Корень композиции (`main.rs`), 13 OpenAction-экшенов (`actions.rs`), пресеты (`presets.rs`), `twir-render-icons`    | Внутренности OAuth / SVG                  |

Граф зависимостей строго однонаправленный:

```text
twir-deck-openaction ─┬─► twir-deck-server ─┬─► twir-deck-render ─► twir-deck-core
                      │                     └─────────────────────► twir-deck-core
                      └───────────────────────────────────────────► twir-deck-core
```

## Жизненный цикл событий

### Нажатия кнопок и ввод с энкодеров

1. Хост (OpenDeck / Elgato) присылает `key_down` → `PressDetector::on_key_down` фиксирует `Instant::now()` для `instance_id`.
2. При `key_up` метод `PressDetector::on_key_up` сравнивает прошедшее время с `long_press_ms` (по умолчанию `550 ms`) и генерирует `SlotEvent::ShortPress` или `SlotEvent::LongPress`. Энкодеры напрямую отправляют `SlotEvent::DialRotate { ticks, pressed }` и `SlotEvent::DialPress`.
3. `PluginRuntime::execute_and_render` определяет `SlotConfig` (приоритет: сохранённый `config.json` → настройки OpenAction → стандартный пресет из `presets.rs`).
4. `ActionEngine::handle_event` выполняет запрос к Twir API через `TwirClient`, обновляет `LiveStateCache` и возвращает `SlotRuntimeState` (`state`, `vars`, `progress`, `primary_value`, `is_on`).
   - `CoreError::NotAuthenticated` преобразуется в `ButtonStateKind::Offline`.
   - Остальные ошибки преобразуются в `ButtonStateKind::Error` и вызывают `instance.show_alert()`.
5. `ButtonRenderer::render` собирает `ButtonRenderInput` (`visual` + `runtime` + `capabilities`), хэширует его через SHA-256 (`state_hash()`) и возвращает `ButtonFrame` (кэш до 256 кадров).
6. `SlotFrameCache::should_push` дедуплицирует исходящие кадры по каждому слоту. Когда кадр изменился, нативный текст заголовка очищается (`set_title("")`), а на деку отправляется `set_image(data_uri)`.

### GraphQL WebSocket в реальном времени, локальный тик BRB и фолбэк на REST

- **Динамическое мультиплексирование топиков (`RealtimeHandle`):** по мере появления и исчезновения кнопок (`will_appear` / `will_disappear` / `SlotUpdated`) метод `PluginRuntime::sync_realtime_topics` вычисляет объединение нужных `RealtimeTopic` и отправляет фреймы `subscribe` / `complete` по активному сокету без лишних переподключений.
- **Начальная гидратация:** при получении `RealtimeEvent::Connected` видимые кнопки с live-подписками выполняют один стартовый REST-запрос (включая `GET /v1/channels/overlays/brb/state` для точного `ends_at`), после чего переходят на push-события WebSocket.
- **Локальный обратный отсчёт BRB без сети:** пока таймер BRB активен в `LiveStateCache`, лёгкий цикл раз в секунду в `main.rs` пересчитывает `ends_at - Utc::now()` локально (`sync_instance_from_live`) и отправляет новый кадр на кнопку только при изменении текста `MM:SS`.
- **Умный фоновый REST-опрос:** запускается каждые `poll_interval_ms` (по умолчанию `3500 ms`). Кнопки, чьи топики покрыты живым GraphQL WS, пропускают избыточные REST-запросы (при этом локальные таймеры вроде аптайма стрима продолжают пересчитываться). Если WebSocket-транспорт временно недоступен или заблокирован сетью/прокси (`FallbackPolling`), фоновый опрос незаметно берёт на себя все слоты.
- **Правки в Studio в реальном времени:** `twir-deck-server` рассылает `ServerNotification`:
  - `SlotUpdated { slot_id, config }` → обновляет realtime-топики, вызывает `instance.set_settings` и немедленно перерисовывает кнопку.
  - `AuthChanged` / `ConfigChanged` → очищает `LiveStateCache`, переподключает `RealtimeHandle` и обновляет все видимые кнопки.

## Кросс-дековый контракт `ButtonSlot`

Аппаратные адаптеры работают строго через доменные типы из `crates/twir-deck-core/src/slot.rs`:

- `SlotId = String` — непрозрачный идентификатор слота (`instance_id` в OpenAction, ID слота Virtual Deck или индекс клавиши HID).
- `SlotCapabilities { pixel_size, supports_dial, image_format }` — разрешение кнопки (например, `144` для OpenAction/Elgato, `105` для Direct HID Fifine D6), поддержка энкодера и формат кадра (`ImageFormat::Png` или `ImageFormat::JpegRotated180`).
- `SlotEvent` — нормализованные события ввода (`KeyDown`, `KeyUp`, `ShortPress`, `LongPress`, `DialRotate`, `DialPress`).
- `ButtonFrame` — отрендеренный кадр с сырыми `bytes` (для Direct HID) и `data_uri` (`data:image/png;base64,...` для OpenAction/Web).

Чтобы добавить новый аппаратный бэкенд (например, будущий крейт `crates/twir-deck-hid`), достаточно подписаться на `ConfigStore` / `ServerNotification` / `RealtimeHandle`, пробрасывать события ввода в `ActionEngine::handle_event` и отправлять `ButtonFrame.bytes` на устройство.

## Рендеринг и кэширование

`ButtonRenderer` (`crates/twir-deck-render/src/lib.rs`) один раз при старте загружает системные шрифты через `fontdb::Database` и поддерживает потокобезопасный кэш на 256 кадров (`HashMap<[u8; 32], ButtonFrame>`):

1. `templates::build_svg` собирает палитру состояния + переопределения из `visual.states[state]`, проверяет CSS-цвета (`sanitize_color`), подставляет плейсхолдеры `{{key}}` и экранирует динамический текст (`xml_escape`).
2. `resvg::usvg::Tree::from_str` + `resvg::render` растеризуют SVG в `tiny_skia::Pixmap` (`32..=512` px).
3. Предумноженные RGBA-пиксели переводятся в обычные перед кодированием в PNG или повёрнутый на 180° RGB JPEG (`image::imageops::rotate180`).

## Безопасность и обработка ошибок

- В корневом `Cargo.toml` включено `unsafe_code = "forbid"` на уровне всего воркспейса.
- `CoreError` (`thiserror` в `twir-deck-core`) разделяет `NotAuthenticated`, `OAuth { code, description }`, `Api { status, message }`, `Config`, `Http`, `Io`, `Json` и `InvalidUrl`.
- `twir-deck-server` преобразует `CoreError` в HTTP-статусы (`401`, `400`, статус upstream API или `500`) с JSON-телом `{ "error": "..." }`.
- OAuth-секреты из `tokens.json` никогда не попадают в `AuthStatus`, локальные HTTP-ответы, сообщения Property Inspector или логи.
- `tracing_subscriber` пишет строго в `stderr` (`RUST_LOG`, по умолчанию `info`).
