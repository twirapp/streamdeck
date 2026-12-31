# Технический бэклог и дорожная карта

Список запланированных улучшений и follow-up задач после интеграции с Twir MR `!577` (`v0.2.0`).

## Завершено в `v0.2.0` (интеграция с Twir MR `!577`)

- **Real-time GraphQL WebSocket (`graphql-transport-ws`):** подключён `/api/query` с OAuth `Bearer` + `X-Channel-ID`, динамическими подписками, `ping`/`pong`, ротацией токенов и автоматическим фоллбэком на REST-поллинг для серверов без `!577`.
- **Живой таймер BRB:** подключён `GET /v1/channels/overlays/brb/state` + `overlaysBeRightBackStart` / `overlaysBeRightBackStop` + локальный посекундный отсчёт `MM:SS` без лишних запросов к сети.
- **Обновлённый набор экшенов (13 кнопок):** добавлены `TTS Control`, `Stream Info Preset`, `Donation Goal`, `End Credits Roll`, `Alert Box`, `Giveaway`, поддержка `Keyword` в `Resource Toggle` и `Uptime` в `Live Stats`; удалён рискованный `Bot Platform Toggle`.
- **Обновлён `client_uri`** в динамической регистрации OAuth-клиента (`https://github.com/twirapp/streamdeck`).

## Фаза 1: Расширения на стороне Twir API

- **TTS Skip REST-эндпоинт:** в Twir MR `!577` REST-поверхность TTS содержит `GET` и `PATCH /v1/channels/overlays/tts` (пропуск текущей речи пока доступен только через чат-команду / внутреннюю подписку `overlaysTTSSkip`). После добавления `POST /v1/channels/overlays/tts/skip` в `twir` можно добавить режим `Skip` прямо в `TtsControl`.
- **Поиск категорий в студии:** автодополнение `category_id` по названию игры в редакторе `Stream Info Preset` (как только появится OAuth REST-эндпоинт поиска категорий).
- **Обложка трека Now Playing:** опциональная подгрузка и кэширование обложки `imageUrl` из `nowPlayingCurrentTrack` на фон кнопки `Song Requests`.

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
