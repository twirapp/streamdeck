# Twir Stream Deck — Архитектура, аудит и план контрибьюта

> **Цель:** создать официальную, глубоко кастомизируемую интеграцию Stream Deck для **Twir**, которая работает на **Fifine AmpliGame D6** (Linux / Windows / macOS) и **любом другом стримдеке** (Elgato, Mirabox, Ajazz, Ulanzi, Loupedeck, виртуальная веб-дека), и при этом органично ложится в экосистему Twir для всех пользователей.

---

## 1. Аудит текущего окружения

### 1.1 Железо и хост-софт на текущей машине
Проверено через `lsusb`, `/etc/udev/rules.d/` и `~/.config/opendeck/plugins/`:
- **Устройство:** `3142:0060 HOTSPOTEKUSB HID DEMO` — это **Fifine AmpliGame D6 (Rev. 2)**, 15 LCD-кнопок (3×5), 1024-байтные USB HID пакеты, экран `105×105` JPEG с поворотом на 180°.
- **udev-правила:** уже установлены `40-opendeck-ampgd6.rules` (покрывают обе ревизии `3142:0007` и `3142:0060`) и `40-streamdeck.rules`.
- **Хост:** уже работает **OpenDeck** с:
  - `st.lynx.plugins.opendeck-ampgd6.sdPlugin` (драйвер D6);
  - `dev.lexot.d6audio.sdPlugin` (живые контролы PipeWire и OBS Studio).

> [!IMPORTANT]
> Этот факт сразу подтверждает главный архитектурный вывод: стримдека используется **вместе с OBS и системным аудио**. Отдельное приложение, которое эксклюзивно захватывает USB HID, сломало бы существующие кнопки OBS/аудио и вынудило бы переписывать OpenDeck с нуля.

### 1.2 Профиль канала в Twir (`etonelexot`, Twitch)
Собрано через `twir` MCP (`list_dashboards`, `get_stats`, `list_overlays`, `list_events`, `list_variables`, `list_commands`, `get_tts_overlay`, `get_brb_overlay`, `get_end_credits_overlay`, `get_stream_stats_overlay`, `list_dudes_overlays`):
- **Активные оверлеи:**
  - **Be Right Back (BRB):** настроен (`AFK FOR` / `LATE FOR`), команды `!brb` / `!brbstop`.
  - **TTS:** включён (`voice: yuriy`, `volume: 30`, `readChatMessages: false`) + кастомная команда `!autoread` и событие `TTS_SWITCH_AUTOREAD`.
  - **Dudes:** активен (кастомные спрайты, spitter emotes) — актуальна panic-кнопка `Safe Mode`.
  - **Kappagen:** настроен (`Confetti`, `Stampede`, `Burst`, `Fountain`, `Fireworks`, `Conga`, `Text`).
  - **End Credits:** включён (`cinema`, `roll`).
  - **Stream Stats:** включён (`VIEWERS`, `MESSAGES`, `UPTIME`, `SUBSCRIBERS`, `FOLLOWERS`).
- **События (Events):** 6 активных автоматизаций (включая `TTS_SWITCH_AUTOREAD`, TTS на фоллоу/донат, алерт на рейд).
- **Кастомные JS-переменные:** `lexotru_get_queue`, `lexotru_hltb`, `lexotru_suggest_record`.
- **Команды:** кастомные команды (`!donate`, `!ds`, `!gmdb`, `!autoread` и др.) + модульные (`7tv`, `clip`, `game`, `chat wall`, `dudes`).

---

## 2. Как делать лучше для пользователей Twir (выбор формата)

Если цель — **законтрибьютить решение в Twir**, чтобы им пользовались тысячи стримеров на разных ОС и железках, ключевой критерий — **нулевой конфликт с существующим софтом стримдеки**.

| Подход | Покрытие устройств | Живёт рядом с OBS/Discord? | Глубина кастомайза | Оценка для контрибьюта |
|---|---|---|---|---|
| **Только отдельная USB HID аппка** | Только написанные вручную драйверы | Нет (эксклюзивный захват USB) | Максимальная | Плохо как основной продукт |
| **Классический `.sdPlugin` (только Property Inspector)** | Elgato + OpenDeck (Fifine D6, Mirabox, Ajazz, Ulanzi) + StreamDock | Да | Ограничена тесным iframe PI | Средне |
| **Гибрид: Rust Core + `.sdPlugin` (OpenAction) + Rich Web Configurator + опц. адаптеры** | **Все деки сразу** + планшет/телефон + опц. Direct HID | **Да** | **Максимальная** | **Оптимальный выбор** |

### Почему именно OpenAction / Elgato `.sdPlugin` как первый адаптер
Один и тот же WebSocket-протокол плагинов (`-port`, `-pluginUUID`, `-registerEvent`, `-info`) поддерживается **сразу тремя экосистемами**:
1. **Elgato Stream Deck** (Windows / macOS) — самая массовая база стримеров.
2. **OpenDeck** (Linux / Windows / macOS) — покрывает **Fifine D6** (`opendeck-ampgd6`), Mirabox, Ajazz, Ulanzi, Soomfon, Elgato и мобильный Tacto.
3. **Mirabox / Fifine StreamDock** (Windows / macOS) — использует тот же WebSocket-протокол.

А ограничение стандартного Property Inspector полностью снимается проверенным паттерном:
- Внутри PI остаются только статус подключения, быстрый выбор пресета и кнопка **«Open Studio / Configurator»** (`openUrl`).
- По клику открывается **локальный Web-конфигуратор** (на Vue 3 + Tailwind в дизайн-системе Twir), где доступны OAuth-логин, визуальный редактор кнопок/SVG, биндинги данных, макросы и импорт/экспорт пресетов.

---

## 3. Архитектура решения

```mermaid
flowchart TB
    UI["Rich Web Configurator (Vue 3 / Tailwind)<br/>OAuth • Редактор кнопок • Макросы • Пресеты"]
    Core["Twir Deck Core Engine (Rust)<br/>OAuth 2.1 PKCE • REST Client • State Store • Macro Engine"]
    Render["Button Renderer (Pure Rust)<br/>SVG Templates → resvg / tiny-skia → PNG / JPEG"]

    TwirAPI["Twir API (twir.app/api)<br/>OAuth 2.1 • REST /api/v1/* • (PR) SSE Realtime"]

    A1["Adapter 1 (Primary): OpenAction / Elgato<br/>openaction crate (.sdPlugin)<br/>Elgato SW • OpenDeck (Fifine D6) • StreamDock"]
    A2["Adapter 2 (Dev / Mobile): Virtual Web Deck<br/>WebSocket → Браузер / Планшет / Телефон"]
    A3["Adapter 3 (Optional): Direct USB HID<br/>mirajazz (D6 0007/0060) + elgato-streamdeck"]

    UI <-->|Local HTTP + WS| Core
    Core <-->|HTTPS Bearer + SSE| TwirAPI
    Core --> Render
    Render --> A1
    Render --> A2
    Render --> A3
    A1 -->|KeyDown / KeyUp / Dial| Core
    A2 -->|Tap / Hold| Core
    A3 -->|HID Events| Core
```

### 3.1 Почему Rust для ядра и плагина
1. **Единый стек с Twir:** весь бэкенд Twir (`apps/*-rs`) уже на Rust (edition 2024) — мейнтейнерам проще ревьюить и поддерживать.
2. **Один нативный бинарь в `.sdPlugin`:** никаких требований к установленному Python или Node.js у пользователя на Windows/macOS/Linux.
3. **Готовые сильные крейты:**
   - `openaction` — нативный async Rust SDK для OpenDeck + Elgato Stream Deck;
   - `resvg` + `tiny-skia` + `image` — чистый Rust рендеринг динамических SVG-шаблонов (шрифты, иконки, прогресс-бары, обложки треков, бейджи) без C-зависимостей, за миллисекунды;
   - `mirajazz` + `elgato-streamdeck` — если позже понадобится standalone Direct HID режим (без проблем `node-hid` под Bun).

### 3.2 Абстракция «Слот» vs «Устройство» (секрет кросс-дековости)
Важное архитектурное различие:
- В **OpenAction / Elgato** сеткой, страницами и папками владеет хост-приложение, а плагин получает непрозрачный `context_id` для каждой размещённой кнопки.
- В **Direct HID / Virtual Deck** сеткой и страницами владеет сам движок (`device_id`, `page`, `key_index`).

Поэтому в ядре базовая единица — **`ButtonSlot`**:
- **Вход:** события (`KeyDown`, `KeyUp`, `LongPress`, `DialRotate`, `DialPress`) + возможности слота (`pixel_size: 72 | 105 | 144`, `supports_dial`, `image_format: Png | JpegRotated180`).
- **Выход:** отрендеренный `ButtonFrame` (с кэшем/diff по хэшу состояния, чтобы не гонять лишние кадры по USB/WS).

Благодаря этому **вся логика Twir, виджеты, кастомайз и рендеринг на 100% независимы от конкретной стримдеки**.

### 3.3 Авторизация в Twir (`twir.app/api`)
По коду `apps/api-rs/crates/mcp-oauth`:
- **Тип клиента:** Public Native OAuth 2.1 Application (PKCE `S256`, без `client_secret`), регистрируется как официальное приложение Twir (или пользователь может указать свой `client_id` / self-hosted origin).
- **Redirect URI:** `http://127.0.0.1/callback` — в [client.rs](file:///home/lexot/.t3/worktrees/twir/t3-bcd87dd8-23703390f4668dad/apps/api-rs/crates/mcp-oauth/src/client.rs#L246-L269) уже разрешён любой эфемерный порт на loopback (`127.0.0.1:0`), авторизация проходит в один клик в браузере.
- **Audience:** `https://twir.app/api` (REST).
- **Мультиканал:** заголовок `X-Channel-ID` для управления не только своим каналом, но и каналами, где пользователь модератор/редактор.
- **Критичное требование к refresh-токенам:** в [postgres.rs](file:///home/lexot/.t3/worktrees/twir/t3-bcd87dd8-23703390f4668dad/libs/repositories/rust/mcp_oauth/postgres.rs#L509-L585) действует строгая ротация **без grace window** — повторная отправка старого refresh-токена немедленно отзывает всю семью токенов. В Rust-ядре обязательны:
  1. **Single-flight `tokio::sync::Mutex`** вокруг операции refresh.
  2. **Атомарная запись** новой пары `(access_token, refresh_token)` в системный keyring / зашифрованный файл до освобождения мьютекса.

---

## 4. Система кастомизации (главная фишка)

Чтобы плагин не был набором скучных статичных кнопок, закладываем **3 уровня кастомизации**:

1. **Темы и визуальный конструктор кнопки (SVG-шаблоны):**
   - Выбор шаблона: `Icon + Label`, `Big Counter`, `Progress Bar` (горизонтальный / круговой), `Toggle Pill`, `Album Art + Ticker`, `Split Dual Metric`, `Custom SVG`.
   - Раздельные стили по состояниям: `idle`, `active`, `alert/warning`, `cooldown`, `offline/disconnected` (как в твоём `d6audio`, где офлайн-состояние приглушается серым).
   - Поддержка пользовательских иконок (PNG/SVG/7TV-эмоуты), шрифтов, цветов, градиентов, рамок, бейджей в углах.
   - Живые шаблонные подстановки в тексте и SVG: `{{stats.viewers}}`, `{{song.title}}`, `{{brb.remaining}}`, `{{goal.percent}}%`, `{{var.deaths}}`.
2. **Поведение нажатий:**
   - **Short press / Long press / Double tap** на одной кнопке (например: короткое нажатие — BRB 5 мин, длинное — стоп BRB; короткое — скип трека, длинное — пауза/очистка очереди).
   - **Dial-поддержка** (для Elgato Stream Deck+, Mirabox N3/N4, Loupedeck): крутилка громкости Song Requests / TTS, шаг +/- для счётчика переменной или донат-гола.
   - **Внутренние макросы (Action Chains):** одна кнопка последовательно выполняет несколько действий Twir с опциональными задержками (например: «Включить BRB 5 мин» + «Включить TTS Auto-Read» + «Отправить сообщение в чат»).
3. **Power-user режим и шаринг:**
   - Универсальное действие **«Custom Twir API Call»** (любой REST-эндпоинт + JSON body + извлечение значения по JSONPath для отображения на кнопке).
   - **Экспорт / импорт конфигов и тем в JSON** — стримеры смогут делиться готовыми наборами кнопок.

---

## 5. Каталог кнопок и виджетов (с привязкой к API Twir)

### Tier 1 — Работает на текущем OAuth REST (`twir.app/api/v1/*`) уже сегодня
Проверено по [oauth.rs](file:///home/lexot/.t3/worktrees/twir/t3-bcd87dd8-23703390f4668dad/apps/api-rs/crates/rest/src/oauth.rs):

| Категория | Кнопки / Виджеты | REST операции |
|---|---|---|
| **Song Requests** | Play / Pause (живой статус), Skip, Play Next, Громкость `+/-` (и Dial), Очистка очереди, Переключение вывода (OBS / Dashboard), Запуск трека из плейлиста, Виджет текущего трека | `song-requests-{play,pause,skip,play-next,set-volume,clear-queue,playback-output-set,current,queue,playlist-play-item}` |
| **BRB Overlay** | Старт BRB (пресет минут + текст) / Стоп BRB | `overlays-brb-{start,stop}` |
| **Dudes Overlay** | Panic-кнопка `Safe Mode` (ON/OFF), счётчик заявок на спрайты | `overlays-dudes-safe-mode-set`, `overlays-dudes-submissions-list` |
| **Giveaways** | Старт / Стоп розыгрыша, Выбрать победителя, Живой счётчик участников | `giveaways-{start,stop,choose-winners,participants}` |
| **Variables & Счётчики** | Счётчик (`+1`, `-1`, сброс — смерти/победы), Запуск JS-переменной (`evaluate`) с выводом результата на кнопку | `variables-{list,update,evaluate-script}` |
| **Commands / Timers / Events** | Тумблер вкл/выкл конкретной команды, таймера или события (`events-toggle`), быстрый триггер | `commands-update`, `timers-update`, `events-toggle` |
| **Moderation / Rewards / Games** | Вкл/выкл правил модерации, вкл/выкл наград за баллы канала, переключение игр/чат-алертов | `moderation-settings-update`, `rewards-update`, `chat-alerts-update`, `games-*-update` |
| **Stream Info (read)** | Текущий статус стрима / категория / тайтл, недавние сообщения | `channels-streams-current`, `chat-messages-list` |

### Tier 2 — Требует точечных доработок в `apps/api-rs` (отдельные PR в Twir)
Это именно те функции, которых не хватает в OAuth REST, хотя бизнес-сервисы и/или MCP-тулы для них **уже написаны в `apps/api-rs`**:

| Что добавить в `apps/api-rs` | Зачем нужно для стримдеки | Где лежит в коде |
|---|---|---|
| **TTS REST:** get/update settings (вкл/выкл, `readChatMessages`, громкость), `skip` / `say` | Кнопки «TTS Авточиталка ON/OFF», «Мьют TTS», «Скип TTS» (актуально сразу для твоего канала!) | `crates/overlays-stream/src/mcp/tts.rs`, `crates/rest` |
| **Alert Boxes REST:** list/get/update (вкл/выкл бокса) + `preview` (`deliverToOverlay: true`) | Саундборд / ручной запуск любого алерта в OBS, кнопка «Пауза алертов» | `crates/alerts/src/mcp/` |
| **Donation Goal REST:** get active goal + `adjust` (`SET`/`ADD`/`SUBTRACT`) | Живой прогресс-бар цели на кнопке + кнопки `+/-` | `crates/overlays-stream/src/mcp/donation_goal.rs` |
| **End Credits REST:** `roll` | Кнопка «Запустить титры» в конце стрима | `crates/overlays/src/mcp/end_credits.rs` |
| **Dashboard Stats + Bot Toggle + Dashboards list REST** | Живые KPI-кнопки (зрители, аптайм, сообщения, фолловеры), тумблер «Бот ON/OFF», выбор канала `X-Channel-ID` | `crates/realtime`, `crates/channels`, `crates/mcp/src/dashboards.rs` |
| **BRB live state** | Показывать на кнопке реальный обратный отсчёт и статус, запущен ли BRB сейчас | `crates/overlays` |
| **Stream Title / Category update REST** | Кнопки-пресеты «Сменить игру + тайтл» в один клик (сейчас только GraphQL `channelSetStreamInformation`) | `crates/platform` |
| **Kappagen trigger + Send chat message REST** | Кнопка «Запустить салют/конфетти эмоутов», быстрые анонсы/шаутауты в чат | `crates/overlays`, `crates/bots` / NATS |
| **OAuth Realtime SSE (`GET /api/v1/events/stream`)** | Мгновенная синхронизация всех кнопок без поллинга раз в 3–5 сек (поверх уже существующих внутренних подписок `dashboardStats`, `songRequestPlaybackState`, `nowPlayingCurrentTrack`, `overlaysDonationGoal`, `overlaysBeRightBackStart/Stop`) | `crates/realtime`, `crates/rest` |

---

## 6. План контрибьюта в Twir (по шагам)

### Где должен жить код?
- **Серверные доработки (OAuth REST + SSE):** напрямую в основном репозитории `twir` (`apps/api-rs`).
- **Сам Stream Deck плагин + Web Configurator:** лучше оформить **отдельным репозиторием** (например, `twirapp/twir-streamdeck`), потому что у него свой цикл релизов (`.streamDeckPlugin` / `.sdPlugin` архивы под Linux/Windows/macOS в GitHub/GitLab Releases, публикация в OpenDeck Plugin Catalog и Elgato Marketplace), не связанный с k8s-деплоем бэкенда Twir. В дашборде Twir (`web`) можно добавить аккуратную карточку/ссылку в раздел интеграций.

### Дорожная карта (утверждённый пронумерованный план)

Все MR в `twir` оформляются атомарными, строго типизированными, с полным покрытием тестами (`cargo nextest`, `clippy -D warnings`, `fmt`, проверка OpenAPI) и подробным описанием контекста и изменений.

#### Часть 1 — Серия MR в `twir` (`apps/api-rs`)
- **Шаг 1 (`MR 1/4`) — `feat(api): expose dashboards list, stats and bot settings in OAuth REST`:**
  - `GET /v1/dashboards` (список доступных пользователю каналов для `X-Channel-ID`),
  - `GET /v1/stats` (сводная статистика канала/стрима),
  - `GET /v1/bot-settings` и `PATCH /v1/bot-settings` (статус и вкл/выкл бота по платформам).
- **Шаг 2 (`MR 2/4`) — `feat(api): expose TTS, BRB state, End Credits and Donation Goal in OAuth REST`:**
  - TTS настройки/авточиталка/громкость, живой статус BRB, запуск End Credits (`roll`), активный Donation Goal и корректировка прогресса (`SET`/`ADD`/`SUBTRACT`).
- **Шаг 3 (`MR 3/4`) — `feat(api): expose Alert Boxes and Stream Info update in OAuth REST`:**
  - Alert Boxes (список, вкл/выкл бокса, `preview` с `deliverToOverlay: true`), смена названия и категории стрима.
- **Шаг 4 (`MR 4/4`) — `feat(api): add OAuth SSE realtime stream and user-scoped bearer rate limits`:**
  - `GET /v1/events/stream` поверх внутренних подписок + бакетирование rate-limit Bearer-токенов по `user:<id>` вместо `ip:<addr>` ([middleware.rs](file:///home/lexot/.t3/worktrees/twir/t3-bcd87dd8-23703390f4668dad/apps/api-rs/src/http/middleware.rs#L279-L283)).

#### Часть 2 — Плагин `twir-streamdeck` (отдельный репо, Rust + Vue 3)
- **Шаг 5 — MVP ядра и OpenAction `.sdPlugin`:**
  - Rust-ядро: OAuth 2.1 PKCE (loopback + single-flight refresh), настраиваемый `API Base URL` (по умолчанию `https://twir.app`), REST-клиент, `resvg`/`tiny-skia` рендерер SVG-кнопок.
  - Все действия Twir с `SupportedInMultiActions: true` (штатная комбинация с OBS / `d6audio` через Multi Action хоста без дублирования OBS-клиента).
  - Первые живые кнопки (BRB, TTS Auto-Read, Song Requests, Dudes Safe Mode, End Credits, Stats, Variable Counter) — живое тестирование на OpenDeck + Fifine D6 (`3142:0060`).
- **Шаг 6 — Rich Web Configurator + Virtual Web Deck:**
  - Локальный Web UI (`openUrl` из Property Inspector): визуальный редактор шаблонов кнопок, состояния (`idle`/`active`/`offline`), `{{шаблоны}}`, short/long press, Twir-макросы (+ опциональный универсальный HTTP/Webhook шаг), экспорт/импорт пресетов и виртуальная веб-дека.
- **Шаг 7 — Кросс-платформенная сборка и публикация:**
  - CI-архивы `.streamDeckPlugin` (Linux/Windows/macOS), документация, OpenDeck Catalog + Elgato Marketplace (и проверка на StreamDock).

---

## 7. Принятые решения

1. **Последовательность старта:** идём по пронумерованной серии MR (`Шаг 1` → `Шаг 4`) в `twir`, затем собираем плагин `twir-streamdeck` (`Шаг 5` → `Шаг 7`).
2. **Self-hosted / локальный Twir:** закладываем настраиваемый `API Base URL` (дефолт `https://twir.app`) с первого дня.
3. **Связка с OBS и макросы:** чистый Twir-плагин без встроенного OBS-клиента + `SupportedInMultiActions: true` (комбо с OBS/`d6audio` через Multi Action хоста) + внутренние цепочки Twir-действий (и опциональный `Webhook` шаг).
