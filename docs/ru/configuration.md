[English](../configuration.md) | **Русский**

# Конфигурация и OAuth

Twir Stream Deck хранит настройки и OAuth-токены локально в двух отдельных файлах, записываемых атомарно (временный файл → права `0600` на Unix → `fsync` → `rename`).

## Расположение файлов

Каталог конфигурации вычисляется функцией `default_config_dir()` (`crates/twir-deck-core/src/config.rs`, с использованием `directories::ProjectDirs::from("app", "twir", "twir-streamdeck")`):

| ОС      | Каталог по умолчанию                                             |
| ------- | ---------------------------------------------------------------- |
| Linux   | `$XDG_CONFIG_HOME/twir-streamdeck` (`~/.config/twir-streamdeck`) |
| macOS   | `~/Library/Application Support/app.twir.twir-streamdeck`         |
| Windows | `%APPDATA%\twir\twir-streamdeck\config`                          |

Внутри каталога лежат два файла:

- **`config.json`** — параметры подключения, тайминги и сохранённые конфигурации слотов кнопок (`AppConfig`).
- **`tokens.json`** — активные `access_token` / `refresh_token`, время истечения, выданные scopes, `client_id` и `api_origin` (`TokenSet`). **Считайте этот файл секретом — никогда не коммитьте и не пересылайте его.**

## Переменные окружения и флаги CLI

| Переменная / Флаг            | Где читается                             | По умолчанию                     | Назначение                                                              |
| ---------------------------- | ---------------------------------------- | -------------------------------- | ----------------------------------------------------------------------- |
| `TWIR_STREAMDECK_CONFIG_DIR` | `twir-deck-core/src/config.rs`           | Путь ОС по умолчанию (таблица выше) | Переопределяет каталог с `config.json` и `tokens.json`               |
| `RUST_LOG`                   | `twir-deck-openaction/src/main.rs`       | `info`                           | Фильтр логов `tracing_subscriber` (всегда пишется в `stderr`)           |
| `--studio` (флаг CLI)        | `twir-deck-openaction/src/main.rs`       | выкл.                            | Запускает только встроенный веб-конфигуратор и Virtual Deck без хоста   |
| `OPENDECK_PLUGINS_DIR`       | `scripts/install-opendeck.sh`            | Каталог `plugins` OpenDeck в ОС  | Переопределяет путь установки `.sdPlugin`                               |
| `BUILD_PROFILE`              | `scripts/install-opendeck.sh`            | `release`                        | Профиль сборки Cargo (`release` или `debug`)                            |

## Поля `config.json` (`AppConfig`)

Все поля имеют безопасные значения по умолчанию; файл создаётся автоматически при первом сохранении.

| Поле                | Тип                          | По умолчанию         | Примечания / Ограничения                                                                            |
| ------------------- | ---------------------------- | -------------------- | --------------------------------------------------------------------------------------------------- |
| `api_base_url`      | `string`                     | `"https://twir.app"` | Origin инстанса Twir (`http` или `https`). Конечные слеши и суффиксы путей нормализуются.           |
| `client_id`         | `string \| null`             | `null`               | Публичный `client_id` OAuth 2.1. Если не указан, регистрируется автоматически по RFC 7591.          |
| `active_channel_id` | `string \| null`             | `null`               | UUID целевого канала для заголовка `X-Channel-ID`. `null` = ваш собственный канал.                  |
| `local_server_port` | `u16`                        | `38417`              | Предпочитаемый порт на `127.0.0.1` для Studio (если занят, выбирается эфемерный порт `0`).          |
| `long_press_ms`     | `u64`                        | `550`                | Порог долгого нажатия в миллисекундах (через Studio API ограничивается диапазоном `200..=3000`).    |
| `poll_interval_ms`  | `u64`                        | `3500`               | Интервал фонового REST-опроса в миллисекундах (ограничивается диапазоном `1000..=60000`).           |
| `slots`             | `Record<string, SlotConfig>` | `{}`                 | Сохранённые настройки кнопок по ключу `SlotId`. Удалённые устаревшие типы экшенов безопасно пропускаются. |

Минимальный пример `config.json`:

```json
{
  "api_base_url": "https://twir.app",
  "client_id": null,
  "active_channel_id": null,
  "local_server_port": 38417,
  "long_press_ms": 550,
  "poll_interval_ms": 3500,
  "slots": {}
}
```

## OAuth 2.1 + PKCE (`S256`)

Авторизация реализована в `crates/twir-deck-core/src/oauth.rs` как публичный нативный клиент (без `client_secret`):

1. **Динамическая регистрация клиента (RFC 7591):** если `client_id` пуст, плагин регистрируется через `POST <origin>/api/oauth/register` (`redirect_uris: ["http://127.0.0.1/callback"]`, `grant_types: ["authorization_code", "refresh_token"]`, `token_endpoint_auth_method: "none"`) и кэширует полученный `client_id` в `config.json`.
2. **Loopback-колбэк:** `start_loopback_auth()` открывает временный TCP-слушатель на `127.0.0.1:0`, генерирует 64-байтный PKCE `code_verifier` (`S256`) и 32-байтный `state`, затем открывает `<origin>/api/oauth/authorize` с `resource=<origin>/api`. Таймаут ожидания входа — 5 минут.
3. **Запрашиваемые права (`DEFAULT_OAUTH_SCOPES`):**
   - `dashboard:read dashboard:edit`
   - `overlays:read overlays:edit`
   - `song_requests:read song_requests:edit`
   - `events:read events:edit`
   - `commands:read commands:edit`
   - `timers:read timers:edit`
   - `keywords:read keywords:edit`
   - `variables:read variables:edit`
   - `giveaways:read giveaways:edit`
   - `moderation:read moderation:edit`
   - `rewards:read rewards:edit`
   - `alerts:read alerts:edit`
   - `games:read games:edit`
   - `quotes:read quotes:edit`
4. **Однопоточная ротация refresh-токенов (Single-Flight):** Twir применяет строгую одноразовую ротацию `refresh_token` без льготного окна — повторная отправка уже провёрнутого refresh-токена отзывает всё семейство токенов.
   - `OAuthManager` проактивно обновляет токен за 60 секунд до истечения (`REFRESH_SKEW_SECS = 60`) или при ответе `401 Unauthorized`.
   - Каждый refresh сериализуется через `refresh_lock` (`tokio::sync::Mutex`), повторно проверяет текущий токен внутри блокировки и атомарно сохраняет новый `tokens.json` **до** освобождения блокировки.
   - Если сервер возвращает `invalid_grant`, локальные токены очищаются, а кнопки переходят в состояние `offline` (`SIGN IN`).
5. **Выход (`logout`):** отправляет best-effort запрос `POST <origin>/api/oauth/revoke` и удаляет `tokens.json`.

## Self-Hosted Twir и переключение каналов

- **Self-Hosted / локальный Twir:** укажите `api_base_url` в Studio (например, `http://127.0.0.1:3005` или `https://twir.example.com`). При смене `api_base_url` прежний автоматически зарегистрированный `client_id` сбрасывается, чтобы на новом сервере прошла чистая регистрация.
- **Мульти-канал (для модераторов и редакторов):** выберите любой доступный канал в выпадающем списке **Active Channel (X-Channel-ID)** в Studio (загружается через `GET /api/channels` → `GET /v1/dashboards`, с фолбэком на `GET /api/oauth/userinfo`). Выбранный UUID канала сохраняется в `active_channel_id` и передаётся в заголовке `X-Channel-ID` при каждом REST- и GraphQL WebSocket-запросе.
