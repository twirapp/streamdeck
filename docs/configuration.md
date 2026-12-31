# Конфигурация и OAuth

Плагин хранит настройки и OAuth-токены локально в отдельных файлах с атомарной записью (временный файл → права `0600` на Unix → `fsync` → `rename`).

## Расположение файлов

Каталог конфигурации вычисляется через `default_config_dir()` (`crates/twir-deck-core/src/config.rs`, библиотека `directories::ProjectDirs::from("app", "twir", "twir-streamdeck")`):

| ОС      | Каталог по умолчанию                                          |
| ------- | ------------------------------------------------------------- |
| Linux   | `$XDG_CONFIG_HOME/twir-streamdeck` (`~/.config/twir-streamdeck`) |
| macOS   | `~/Library/Application Support/app.twir.twir-streamdeck`      |
| Windows | `%APPDATA%\twir\twir-streamdeck\config`                       |

Внутри каталога лежат два файла:

- **`config.json`** — настройки подключения, интервалы и сохранённые конфигурации всех слотов (`AppConfig`).
- **`tokens.json`** — текущая пара `access_token` / `refresh_token`, срок действия, скоупы, `client_id` и `api_origin` (`TokenSet`). **Файл секретный — никогда не коммитьте и не делитесь им.**

## Переменные окружения и CLI-флаги

| Переменная / флаг           | Где читается                             | По умолчанию                                | Назначение                                                              |
| --------------------------- | ---------------------------------------- | ------------------------------------------- | ----------------------------------------------------------------------- |
| `TWIR_STREAMDECK_CONFIG_DIR`| `twir-deck-core/src/config.rs`           | системный каталог (таблица выше)            | Переопределяет каталог для `config.json` и `tokens.json`                |
| `RUST_LOG`                  | `twir-deck-openaction/src/main.rs`       | `info`                                      | Фильтр логов `tracing_subscriber` (вывод в `stderr`)                    |
| `--studio` (CLI-флаг)       | `twir-deck-openaction/src/main.rs`       | выключен                                    | Запускает только локальный Web Configurator + Virtual Deck без OpenDeck |
| `OPENDECK_PLUGINS_DIR`      | `scripts/install-opendeck.sh`            | `~/.config/opendeck/plugins`                | Целевой каталог установки `.sdPlugin`                                   |
| `BUILD_PROFILE`             | `scripts/install-opendeck.sh`            | `release`                                   | Профиль Cargo (`release` или `debug`)                                   |

## Поля `config.json` (`AppConfig`)

Все поля имеют безопасные значения по умолчанию; при первом запуске файл создаётся автоматически при первом сохранении настроек.

| Поле                | Тип                        | По умолчанию         | Ограничения / описание                                                                           |
| ------------------- | -------------------------- | -------------------- | ------------------------------------------------------------------------------------------------ |
| `api_base_url`      | `string`                   | `"https://twir.app"` | Origin инстанса Twir (`http` или `https`). Хвостовые `/` и суффикс пути нормализуются до origin. |
| `client_id`         | `string \| null`           | `null`               | Публичный OAuth 2.1 `client_id`. Если пуст — регистрируется автоматически через RFC 7591.        |
| `active_channel_id` | `string \| null`           | `null`               | UUID целевого канала для заголовка `X-Channel-ID`. `null` = собственный канал пользователя.      |
| `local_server_port` | `u16`                      | `38417`              | Предпочтительный порт `127.0.0.1` для встроенной студии (если занят — берётся эфемерный порт `0`).|
| `long_press_ms`     | `u64`                      | `550`                | Порог долгого нажатия в миллисекундах (клампится в студии к `200..=3000`).                       |
| `poll_interval_ms`  | `u64`                      | `3500`               | Интервал фонового REST-поллинга для не-WS кнопок и режима фоллбэка (клампится к `1000..=60000`). |
| `slots`             | `Record<string, SlotConfig>`| `{}`                | Конфигурации всех слотов по их `SlotId`. Устаревшие типы слотов (например удалённый `bot_toggle`) безопасно пропускаются при чтении. |

Пример минимального `config.json`:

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

Авторизация реализована в `crates/twir-deck-core/src/oauth.rs` как публичный нативный клиент без `client_secret`:

1. **Динамическая регистрация клиента (RFC 7591):** если `client_id` не задан, перед входом выполняется `POST <origin>/api/oauth/register` с `redirect_uris: ["http://127.0.0.1/callback"]`, `grant_types: ["authorization_code", "refresh_token"]` и `token_endpoint_auth_method: "none"`. Полученный `client_id` сохраняется в `config.json`.
2. **Loopback-callback:** `start_loopback_auth()` открывает временный TCP-листенер на `127.0.0.1:0`, генерирует 64-байтный PKCE `code_verifier` (`S256`) и 32-байтный `state`, и формирует URL `<origin>/api/oauth/authorize` с `resource=<origin>/api`. Таймаут ожидания входа — 5 минут.
3. **Запрашиваемые скоупы (`DEFAULT_OAUTH_SCOPES`):**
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
4. **Безопасная ротация refresh-токенов (single-flight):** Twir строго ротирует `refresh_token` без grace-окна — повторное предъявление старого токена немедленно отзывает всё семейство.
   - `OAuthManager` заранее обновляет токен за 60 секунд до истечения (`REFRESH_SKEW_SECS = 60`) или при `401 Unauthorized`.
   - Все запросы на refresh сериализуются через `tokio::sync::Mutex` (`refresh_lock`); внутри лока токен перепроверяется, поэтому параллельные кнопки не отправляют один и тот же `refresh_token` дважды.
   - Новая пара сохраняется в `tokens.json` атомарно **до** освобождения мьютекса.
   - При ошибке `invalid_grant` локальные токены очищаются, и кнопки переводятся в состояние `offline` с подсказкой `SIGN IN`.
5. **Выход (`logout`):** отправляет best-effort `POST <origin>/api/oauth/revoke` и удаляет `tokens.json`.

## Self-hosted / локальный Twir и выбор канала

- **Свой инстанс Twir:** укажите `api_base_url` в Web Configurator (например `http://127.0.0.1:3005` или `https://twir.example.com`). При смене `api_base_url` ранее автоматически зарегистрированный `client_id` сбрасывается, чтобы на новом инстансе прошла свежая регистрация.
- **Мульти-канал (модератор / несколько каналов):** выберите нужный канал в выпадающем списке студии (`GET /api/channels` → `GET /v1/dashboards` с фоллбэком на `GET /api/oauth/userinfo`). Выбранный UUID сохраняется в `active_channel_id` и автоматически отправляется во всех запросах `TwirClient` в заголовке `X-Channel-ID`.
