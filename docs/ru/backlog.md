[English](../backlog.md) | **Русский**

# Дорожная карта и технический бэклог

Реализованные этапы и запланированные улучшения **Twir Stream Deck**.

## Уже выпущено

### `v0.2.0` — GraphQL-подписки в реальном времени и расширенный набор экшенов
- **GraphQL WebSocket в реальном времени (`graphql-transport-ws`):** подключение к `/api/query` с OAuth `Bearer` + `X-Channel-ID`, динамическим мультиплексированием топиков, `ping`/`pong`, single-flight ротацией токенов и автоматическим переходом на REST-опрос, если WebSocket-транспорт временно недоступен или заблокирован сетью/прокси.
- **Живой обратный отсчёт BRB:** интеграция `GET /v1/channels/overlays/brb/state`, `overlaysBeRightBackStart` / `overlaysBeRightBackStop` и локального тикера `MM:SS` раз в секунду без сетевых запросов.
- **Расширенный набор из 13 экшенов:** добавлены `TTS Control`, `Stream Info Preset`, `Donation Goal`, `End Credits Roll`, `Alert Box`, `Giveaway`, поддержка `Keyword` в `Resource Toggle` и `Uptime` в `Live Stats`.
- **Кроссплатформенный CI и сборка релизов:** добавлены GitHub Actions CI (`ci.yml`) и релизная сборка (`release.yml`), формирующие нативные Linux (`x86_64`), Windows (`x86_64`) и универсальные macOS (`arm64` + `x86_64`) пакеты `.sdPlugin.zip` и `.streamDeckPlugin` с `SHA256SUMS.txt`.

## Этап 1: Расширения Twir API

- **REST-эндпоинт пропуска TTS:** как только в Twir появится `POST /v1/channels/overlays/tts/skip`, добавить режим `Skip` напрямую в `TtsControl`.
- **Автодополнение категорий в Studio:** добавить живой поиск игр и категорий для `Stream Info Preset` после появления соответствующего OAuth REST-эндпоинта.
- **Обложки треков Now Playing:** опциональная кэшируемая загрузка `imageUrl` из `nowPlayingCurrentTrack` в качестве фона кнопки `Song Requests`.

## Этап 2: UX, кастомизация и безопасность

- **Хранилище токенов в системном Keyring:** опциональный бэкенд `TokenStorage` на базе Secret Service (Linux) / Keychain (macOS) / Credential Manager (Windows) с фолбэком на `AtomicFileTokenStorage` (`0600`).
- **Экспорт / импорт профилей:** экспорт и импорт раскладок кнопок (`slots` + темы) в JSON прямо в веб-конфигураторе Studio, чтобы стримеры могли делиться пресетами.
- **Локализация интерфейса Studio (EN / RU):** переключатель языка внутри Web Configurator Studio и Property Inspector.
- **Расширенный детектор нажатий:** опциональный триггер `DoublePress` для экшенов с явным включением — без добавления задержки для обычных коротких нажатий.
- **Усиление безопасности `CustomSvg`:** ограничение размера пользовательской SVG-разметки и отклонение внешних ссылок `<image href="http...">` до растеризации в `resvg`.

## Этап 3: Дистрибуция и дополнительные адаптеры

- **Релизный бинарник Linux ARM64 (`aarch64-unknown-linux-gnu`):** добавить сборку Linux ARM64 в матрицу релизов для стримеров на Raspberry Pi и ARM-системах.
- **Публикация в маркетплейсах:** размещение в **OpenAction Marketplace** (установка в один клик прямо из OpenDeck) и подготовка к **Elgato Marketplace** (включая нотаризацию macOS и подпись кода Windows).
- **Прямой USB HID адаптер (`twir-deck-hid`, опционально):** нативный драйвер для Fifine AmpliGame D6 (`3142:0060`) и совместимых дек Mirabox поверх уже готового формата `ImageFormat::JpegRotated180` для работы без OpenDeck.
