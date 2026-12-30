# API и протоколы

У плагина два HTTP-контура:
1. **Локальный HTTP API встроенной студии** (`crates/twir-deck-server`, слушает только `127.0.0.1:38417`, при занятом порте — эфемерный порт).
2. **Внешний контракт с Twir API** (`crates/twir-deck-core/src/api.rs` и `oauth.rs`, по умолчанию `https://twir.app/api`).

---

## 1. Локальный HTTP API (`twir-deck-server`)

### Соглашения

- Привязка строго к loopback (`127.0.0.1`), включён `CorsLayer::permissive()` для локального UI/Property Inspector.
- Формат запросов и ответов — `application/json`, кроме `GET /` (`text/html`).
- Формат ошибки: `{ "error": "описание" }` со статусом `400` (неверный конфиг/URL), `401` (не авторизован), `404` (слот не найден), статус upstream Twir API или `500`.

### Эндпоинты студии

| Метод    | Путь                    | Назначение                                                                                      |
| -------- | ----------------------- | ----------------------------------------------------------------------------------------------- |
| `GET`    | `/`                     | Встроенный SPA Web Configurator & Virtual Web Deck (`static/index.html`)                        |
| `GET`    | `/api/status`           | Статус OAuth (`AuthStatus`, без секретов), `user` (`/api/oauth/userinfo`), конфиг и список иконок |
| `PUT`    | `/api/config`           | Обновление `api_base_url`, `client_id`, `active_channel_id`, `long_press_ms`, `poll_interval_ms` |
| `POST`   | `/api/auth/start`       | Запуск OAuth 2.1 + PKCE loopback-потока (`{ "scopes"?: "..." }` → `{ authorize_url, redirect_uri, client_id }`) |
| `POST`   | `/api/auth/logout`      | Отзыв токена (best-effort) и удаление `tokens.json` (`{ "ok": true }`)                          |
| `GET`    | `/api/channels`         | Доступные каналы (`GET /v1/dashboards`, с фоллбэком на `/api/oauth/userinfo` → `{ channels, source }`) |
| `GET`    | `/api/resources/{kind}` | Список ресурсов канала для автодополнения: `kind` ∈ `events \| commands \| timers \| variables \| giveaways` |
| `GET`    | `/api/slots`            | Все сохранённые слоты с `config`, `runtime` и `preview_data_uri`                                |
| `PUT`    | `/api/slots/{id}`       | Создать/обновить `SlotConfig`, немедленно синхронизировать слот и уведомить OpenAction (`SlotUpdated`) |
| `DELETE` | `/api/slots/{id}`       | Удалить слот из `config.json`                                                                   |
| `POST`   | `/api/slots/{id}/trigger`| Выполнить слот из Virtual Web Deck (`{ "long_press"?: bool }` → `{ runtime, preview_data_uri }`) |
| `POST`   | `/api/preview`          | Рендер произвольного `ButtonVisualConfig` с демо-переменными → `{ data_uri, width, height }`    |

### Команды Property Inspector → плагин (`sendToPlugin`)

Тонкий `plugin/propertyInspector/index.html` общается с `crates/twir-deck-openaction/src/actions.rs` тремя командами:

| `command`          | Поля payload       | Действие                                                                  |
| ------------------ | ------------------ | ------------------------------------------------------------------------- |
| `openConfigurator` | —                  | Открывает в системном браузере `http://127.0.0.1:<port>/?slot=<context>`  |
| `getStatus`        | —                  | Запрашивает `status`-сообщение (`authenticated`, `apiBaseUrl`, `configuratorUrl`, `slotConfig`) |
| `quickLabel`       | `label: string`    | Быстро меняет `visual.label` слота и перерисовывает кнопку без открытия студии |

---

## 2. Контракт с Twir API (`<origin>/api`)

Все запросы к ресурсам `/v1/*` несут заголовки:
- `Authorization: Bearer <access_token>` (с автоматическим single-flight рефрешем при `401`)
- `X-Channel-ID: <active_channel_id>` (если выбран канал в настройках)

### OAuth 2.1

| Метод  | Путь                   | Назначение                                                 |
| ------ | ---------------------- | ---------------------------------------------------------- |
| `POST` | `/api/oauth/register`  | RFC 7591 динамическая регистрация публичного клиента       |
| `GET`  | `/api/oauth/authorize` | Согласие пользователя (`PKCE S256`, `resource=<origin>/api`) |
| `POST` | `/api/oauth/token`     | Обмен `authorization_code` и ротация `refresh_token`       |
| `POST` | `/api/oauth/revoke`    | Отзыв refresh-токена при `logout`                          |
| `GET`  | `/api/oauth/userinfo`  | Информация о пользователе и его собственном канале         |

### Используемые сейчас REST-эндпоинты (`TwirClient`)

| Область         | Метод    | Путь                                             | OAuth Scope           | Статус на сервере |
| --------------- | -------- | ------------------------------------------------ | --------------------- | ----------------- |
| Каналы и статы  | `GET`    | `/v1/dashboards`                                 | `dashboard:read`      | Merged (`!574`)   |
|                 | `GET`    | `/v1/dashboard/stats`                            | `dashboard:read`      | Merged (`!574`)   |
| Бот             | `GET`    | `/v1/bot-settings/status`                        | `dashboard:read`      | Merged (`!574`)   |
|                 | `PATCH`  | `/v1/bot-settings/platforms/{platform}`          | `dashboard:edit`      | Merged (`!574`)   |
| BRB             | `PUT`    | `/v1/channels/overlays/brb/start`                | `overlays:edit`       | В проде           |
|                 | `PUT`    | `/v1/channels/overlays/brb/stop`                 | `overlays:edit`       | В проде           |
| Dudes           | `GET`    | `/v1/channels/overlays/dudes/policy`             | `overlays:read`       | В проде           |
|                 | `PUT`    | `/v1/channels/overlays/dudes/safe-mode`          | `overlays:edit`       | В проде           |
| Song Requests   | `GET`    | `/v1/song-requests/current`                      | `song_requests:read`  | В проде           |
|                 | `GET`    | `/v1/song-requests/queue`                        | `song_requests:read`  | В проде           |
|                 | `POST`   | `/v1/song-requests/{play,play-next,pause,skip,volume}` | `song_requests:edit` | В проде      |
|                 | `DELETE` | `/v1/song-requests/queue`                        | `song_requests:edit`  | В проде           |
|                 | `PUT`    | `/v1/song-requests/playback-output`              | `song_requests:edit`  | В проде           |
|                 | `POST`   | `/v1/song-requests/playlist/items/{id}/play`     | `song_requests:edit`  | В проде           |
| Events          | `GET`    | `/v1/events`                                     | `events:read`         | В проде           |
|                 | `POST`   | `/v1/events/{id}/toggle`                         | `events:edit`         | В проде           |
| Commands        | `GET`    | `/v1/commands`, `/v1/commands/{id}`              | `commands:read`       | В проде           |
|                 | `PATCH`  | `/v1/commands/{id}`                              | `commands:edit`       | В проде           |
| Timers          | `GET`    | `/v1/timers`                                     | `timers:read`         | В проде           |
|                 | `PATCH`  | `/v1/timers/{id}`                                | `timers:edit`         | В проде           |
| Variables       | `GET`    | `/v1/variables`                                  | `variables:read`      | В проде           |
|                 | `PATCH`  | `/v1/variables/{id}`                             | `variables:edit`      | В проде           |
|                 | `POST`   | `/v1/variables/evaluate`                         | `variables:edit`      | В проде           |
| Giveaways       | `GET`    | `/v1/giveaways`                                  | `giveaways:read`      | В проде           |
|                 | `POST`   | `/v1/giveaways/{id}/{start,stop,choose-winners}` | `giveaways:edit`      | В проде           |

### Серверные эндпоинты в Twir MR `!577` (готовы к подключению в плагине)

После мёрджа серверного MR `!577` станут доступны:

- **BRB live state:** `GET /v1/channels/overlays/brb/state` (`overlays:read`)
- **End Credits:** `GET /v1/channels/overlays/end-credits` (`overlays:read`), `POST /v1/channels/overlays/end-credits/roll` (`overlays:edit`)
- **TTS Overlay:** `GET` / `PATCH /v1/channels/overlays/tts` (`overlays:read` / `overlays:edit`)
- **Donation Goal:** `GET /v1/channels/overlays/donation-goal`, `POST /v1/channels/overlays/donation-goal/{id}/progress` (`overlays:read` / `overlays:edit`)
- **Alert Boxes:** `GET /v1/alert-boxes`, `GET` / `PATCH /v1/alert-boxes/{id}`, `POST /v1/alert-boxes/{id}/preview` (`alerts:read` / `alerts:edit`)
- **Stream Info:** `PATCH /v1/channels/stream-info` (`dashboard:edit`)
- **Realtime SSE:** `GET /v1/events/stream?topics=stats,bot_status,brb,tts,donation_goal,now_playing,song_requests` — единый push-поток с `event: ready`, начальными снапшотами в формате REST DTO и живыми обновлениями (keep-alive `: ping` раз в 15 с).
