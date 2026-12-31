# Twir Stream Deck

Кроссплатформенный нативный плагин на Rust для управления **Twir** с любых Stream Deck устройств — **OpenDeck** (включая **Fifine AmpliGame D6**), **Elgato Stream Deck** и **StreamDock** — с real-time **GraphQL WebSocket** подписками, встроенным **Web Configurator** и **Virtual Web Deck**, без Python и Node.js.

## Возможности

- **Работа на любых деках** — стандартный протокол OpenAction `.sdPlugin` (`SDKVersion: 2`), кросс-дековое ядро `ButtonSlot` и поддержка рендера как PNG (OpenDeck / Elgato / Web), так и JPEG с поворотом на 180° (для будущих Direct USB HID адаптеров).
- **13 экшенов для стримеров (Twir REST + MR `!577`)** — Live Stats KPI (viewers / uptime / followers / messages / subs / emotes), BRB Timer с живым посекундным отсчётом `MM:SS`, Song Requests (Play/Pause, Skip, Play Next, Volume +/- и энкодер, Clear Queue, Now Playing), TTS Control (enabled / auto-read / громкость энкодером), Stream Info Preset (смена заголовка и категории в 1 клик), Donation Goal (прогресс-бар + `±step` / энкодер), End Credits Roll, Alert Box (mute/unmute и live test preview), Giveaway (старт/стоп + живой счётчик участников + выбор победителя), универсальный Toggle для Events/Commands/Timers/Keywords, Variable Counter/Script, Dudes Safe Mode и Custom Twir REST Action.
- **Real-time GraphQL WebSocket (`graphql-transport-ws`)** — мгновенные пуши состояния кнопок по `/api/query` с OAuth `Bearer`-авторизацией и `X-Channel-ID`, динамическим мультиплексированием подписок под видимые кнопки и автоматическим фоллбэком на REST-поллинг для старых инстансов Twir без `!577`.
- **Глубокая визуальная кастомизация** — 5 встроенных SVG-шаблонов (`icon_label`, `toggle`, `counter`, `progress`, `custom_svg`), подстановка `{{placeholder}}`-переменных, отдельные стили для 5 состояний (`idle`, `active`, `offline`, `loading`, `error`), 21 векторная иконка и live-рендер через `resvg` + `tiny-skia`.
- **Встроенная студия (`--studio`)** — локальный HTTP-сервер на `127.0.0.1` с визуальным редактором кнопок, индикатором статуса Realtime WS / Polling, живым превью, автообнаружением каналов/команд/ивентов/таймеров/ключевых слов/переменных/алертов/розыгрышей и виртуальной декой в браузере.
- **Безопасный OAuth 2.1 + PKCE (`S256`)** — динамическая регистрация клиента (`POST /api/oauth/register`), loopback-callback, single-flight ротация refresh-токенов без риска отзыва семейства и атомарная запись токенов с правами `0600`.
- **Self-hosted и мульти-канал** — поддержка собственного инстанса Twir (`api_base_url`) и переключения целевого канала через `X-Channel-ID` (для модераторов и владельцев нескольких каналов).
- **Совместимость с Multi-Action** — все экшены объявляют `SupportedInMultiActions: true`, чтобы комбинировать действия Twir с OBS и другими плагинами на одной кнопке.

## Стек технологий

| Слой              | Технологии                                                                                                |
| ----------------- | --------------------------------------------------------------------------------------------------------- |
| Язык и сборка     | Rust (edition 2024), Cargo workspace (4 крейта), `unsafe_code = "forbid"`                                 |
| Ядро и сеть       | `tokio`, `reqwest` (`rustls-tls`), `tokio-tungstenite` (`rustls`), `serde` / `serde_json`, `sha2`, `url`  |
| Рендер кнопок     | `resvg` + `tiny-skia` + `image` (PNG / JPEG 180°), `fontdb` (системные шрифты)                            |
| Встроенная студия | `axum` 0.8 (`127.0.0.1`), `tower-http`, встроенный SPA (`static/index.html`)                              |
| Хост-адаптер      | `openaction` 2.8 (OpenDeck, Elgato Stream Deck, StreamDock), `tracing` / `tracing-subscriber`             |

## Структура репозитория

Cargo-воркспейс из четырёх крейтов, ресурсов `.sdPlugin` и скрипта установки:

- `crates/twir-deck-core/` — железонезависимое ядро: `AppConfig` / `ConfigStore`, OAuth 2.1 + PKCE (`OAuthManager`), типизированный REST-клиент `TwirClient`, GraphQL WS клиент (`RealtimeHandle`), `ButtonSlot`, `ActionEngine`, `SlotFrameCache`, `PressDetector`
- `crates/twir-deck-render/` — чисто-Rust SVG → PNG/JPEG рендерер (`ButtonRenderer`), 5 шаблонов, `{{placeholder}}`-интерполятор и 21 встроенная векторная иконка
- `crates/twir-deck-server/` — встроенный Axum HTTP-сервер (`127.0.0.1:38417`) для Web Configurator, живого превью и Virtual Web Deck
- `crates/twir-deck-openaction/` — нативный бинарник `.sdPlugin` (`twir-streamdeck-plugin`), 13 OpenAction экшенов, пресеты и генератор статических иконок (`twir-render-icons`)
- `plugin/` — манифест `manifest.json`, статические PNG-иконки и тонкий `propertyInspector/index.html`
- `scripts/` — скрипт сборки и установки `install-opendeck.sh`

## Документация

| Файл                                               | О чём                                                                                       |
| -------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| [docs/getting-started.md](docs/getting-started.md) | Быстрый старт, установка в OpenDeck (в т.ч. Fifine D6), режим `--studio`, тесты и советы    |
| [docs/configuration.md](docs/configuration.md)     | `config.json`, `tokens.json`, переменные окружения, OAuth 2.1 + PKCE и self-hosted Twir     |
| [docs/architecture.md](docs/architecture.md)       | Слои, диаграмма потоков, `ButtonSlot`, GraphQL WS realtime + fallback, single-flight OAuth  |
| [docs/actions.md](docs/actions.md)                 | Все 13 экшенов, пресеты, 5 SVG-шаблонов, состояния, `{{placeholder}}`-переменные и иконки   |
| [docs/api.md](docs/api.md)                         | Локальный HTTP API студии, протокол PI, контракт Twir REST (`!577`) и `graphql-transport-ws`|
| [docs/backlog.md](docs/backlog.md)                 | Дорожная карта, оставшиеся серверные/UX улучшения и релизный пайплайн                       |
| [docs/DESIGN.md](docs/DESIGN.md)                   | Исходный дизайн-документ и архитектурное обоснование                                        |
| [AGENTS.md](AGENTS.md)                             | Правила, инварианты и карта репозитория для AI-агентов                                      |
