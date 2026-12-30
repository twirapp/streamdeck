# Технический бэклог и дорожная карта

Список запланированных улучшений и follow-up задач после MVP (`v0.1.0`).

## Фаза 1: Интеграция с серверным Twir MR `!577`

Зависит от мёрджа `!577` в `Satont/twir`:

- **Realtime SSE вместо поллинга:** подключить `GET /v1/events/stream` в `twir-deck-core` с экспоненциальным реконнектом, подпиской только на топики реально размещённых на деке кнопок и фоллбэком на поллинг для старых self-hosted инстансов.
- **Живой таймер BRB:** заменить локальное состояние BRB на `GET /v1/channels/overlays/brb/state` + SSE топик `brb` с локальным посекундным обратным отсчётом `ends_at - now` без запросов к сети.
- **Новые экшены:**
  - **TTS Toggle / Auto-Read / Volume** (`GET`/`PATCH /v1/channels/overlays/tts` + SSE `tts`, поддержка энкодера громкости)
  - **Donation Goal** (`GET /v1/channels/overlays/donation-goal`, `POST .../progress` с `ADD`/`SUBTRACT`/`SET` + шаблон `progress` + SSE `donation_goal`)
  - **End Credits Roll** (`POST /v1/channels/overlays/end-credits/roll`)
  - **Alert Box Toggle / Test Preview** (`GET`/`PATCH /v1/alert-boxes/{id}`, `POST .../preview` с `deliver_to_overlay: true`)
  - **Stream Title & Category Preset** (`PATCH /v1/channels/stream-info` — пресеты «Just Chatting», «Игра» и т.д. в одно нажатие)
  - **Now Playing** (живая обложка/трек по SSE `now_playing`)
- **Дать актуальный `client_uri` в `oauth.rs`:** обновить `https://github.com/twirapp/twir-streamdeck` → `https://github.com/twirapp/streamdeck` при динамической регистрации OAuth-клиента.

## Фаза 2: UX, кастомизация и надёжность

- **Хранение токенов в системном keyring:** опциональный бэкенд `TokenStorage` поверх Secret Service (Linux) / Keychain (macOS) / Credential Manager (Windows) с фоллбэком на `AtomicFileTokenStorage` (`0600`).
- **Профили и экспорт/импорт:** экспорт/импорт наборов кнопок (`slots` + темы) в JSON-файл прямо из Web Configurator для обмена пресетами между стримерами.
- **Локализация UI (RU / EN):** переключатель языка в Web Configurator и Property Inspector.
- **Продвинутый детектор нажатий:** добавить `DoublePress` (если потребуется для отдельных экшенов без задержки обычного тапа по умолчанию).
- **Улучшение безопасности `CustomSvg`:** ограничить размер пользовательского SVG и отклонять внешние `<image href="http...">` перед передачей в `resvg`.

## Фаза 3: Дистрибуция и дополнительные адаптеры

- **GitHub Actions Release Pipeline:** кроссплатформенная сборка бинарников под `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `x86_64-apple-darwin`, `aarch64-apple-darwin` и автоматическая упаковка единого архива `app.twir.streamdeck.sdPlugin.zip` в GitHub Releases по тегу `vX.Y.Z`.
- **Публикация в OpenAction Marketplace** (для установки в 1 клик внутри OpenDeck) и подготовка к Elgato Marketplace.
- **Direct USB HID адаптер (`twir-deck-hid`, опционально):** прямой драйвер для Fifine AmpliGame D6 (`3142:0060`) и совместимых Mirabox-дек с использованием уже готового `ImageFormat::JpegRotated180` — на случай работы без OpenDeck.
