# API и протоколы

У плагина два внешних/локальных сетевых контура:
1. **Локальный HTTP API встроенной студии** (`crates/twir-deck-server`, слушает только `127.0.0.1:38417`, при занятом порте — эфемерный порт).
2. **Внешний контракт с Twir API** (`crates/twir-deck-core/src/{api.rs,oauth.rs,realtime.rs}`, по умолчанию `https://twir.app/api` и `wss://twir.app/api/query`).

---

## 1. Локальный HTTP API (`twir-deck-server`)

### Соглашения

- Привязка строго к loopback (`127.0.0.1`), включён `CorsLayer::permissive()` для локального UI/Property Inspector.
- Формат запросов и ответов — `application/json`, кроме `GET /` (`text/html`).
- Формат ошибки: `{ "error": "описание" }` со статусом `400` (неверный конфиг/URL), `401` (не авторизован), `404` (слот не найден), статус upstream Twir API или `500`.

### Эндпоинты студии

| Метод    | Путь                     | Назначение                                                                                                |
| -------- | ------------------------ | --------------------------------------------------------------------------------------------------------- |
| `GET`    | `/`                      | Встроенный SPA Web Configurator & Virtual Web Deck (`static/index.html`)                                  |
| `GET`    | `/api/status`            | Статус OAuth (`AuthStatus`, без секретов), `user`, `realtime_status`, конфиг и список иконок              |
| `PUT`    | `/api/config`            | Обновление `api_base_url`, `client_id`, `active_channel_id`, `long_press_ms`, `poll_interval_ms`          |
| `POST`   | `/api/auth/start`        | Запуск OAuth 2.1 + PKCE loopback-потока (`{ "scopes"?: "..." }` → `{ authorize_url, redirect_uri, client_id }`) |
| `POST`   | `/api/auth/logout`       | Отзыв токена (best-effort) и удаление `tokens.json` (`{ "ok": true }`)                                    |
| `GET`    | `/api/channels`          | Доступные каналы (`GET /v1/dashboards`, с фоллбэком на `/api/oauth/userinfo` → `{ channels, source }`)    |
| `GET`    | `/api/resources/{kind}`  | Автодополнение ресурсов канала: `kind` ∈ `events \| commands \| timers \| keywords \| variables \| giveaways \| alert-boxes` |
| `GET`    | `/api/slots`             | Все сохранённые слоты с `config`, `runtime` и `preview_data_uri`                                          |
| `PUT`    | `/api/slots/{id}`        | Создать/обновить `SlotConfig`, синхронизировать слот и уведомить OpenAction (`SlotUpdated`)               |
| `DELETE` | `/api/slots/{id}`        | Удалить слот из `config.json`                                                                             |
| `POST`   | `/api/slots/{id}/trigger`| Выполнить слот из Virtual Web Deck (`{ "long_press"?: bool }` → `{ runtime, preview_data_uri }`)          |
| `POST`   | `/api/preview`           | Рендер произвольного `ButtonVisualConfig` с демо-переменными → `{ data_uri, width, height }`              |

### Команды Property Inspector → плагин (`sendToPlugin`)

Тонкий `plugin/propertyInspector/index.html` общается с `crates/twir-deck-openaction/src/actions.rs` тремя командами:

| `command`          | Поля payload       | Действие                                                                                         |
| ------------------ | ------------------ | ------------------------------------------------------------------------------------------------ |
| `openConfigurator` | —                  | Открывает в системном браузере `http://127.0.0.1:<port>/?slot=<context>`                         |
| `getStatus`        | —                  | Запрашивает `status`-сообщение (`authenticated`, `realtimeStatus`, `apiBaseUrl`, `configuratorUrl`, `slotConfig`) |
| `quickLabel`       | `label: string`    | Быстро меняет `visual.label` слота и перерисовывает кнопку без открытия студии                   |

---

## 2. Контракт с Twir REST API (`<origin>/api`)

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

### Используемые REST-эндпоинты (`TwirClient`)

| Область         | Метод    | Путь                                             | OAuth Scope           | Примечание       |
| --------------- | -------- | ------------------------------------------------ | --------------------- | ---------------- |
| Каналы и стрим  | `GET`    | `/v1/dashboards`                                 | `dashboard:read`      | Список каналов   |
|                 | `GET`    | `/v1/dashboard/stats`                            | `dashboard:read`      | Статистика и стрим|
|                 | `PATCH`  | `/v1/channels/stream-info`                       | `dashboard:edit`      | MR `!577`        |
| BRB             | `GET`    | `/v1/channels/overlays/brb/state`                | `overlays:read`       | MR `!577`        |
|                 | `PUT`    | `/v1/channels/overlays/brb/start`                | `overlays:edit`       | `{ time, text }` |
|                 | `PUT`    | `/v1/channels/overlays/brb/stop`                 | `overlays:edit`       | Остановка BRB    |
| TTS Overlay     | `GET`    | `/v1/channels/overlays/tts`                      | `overlays:read`       | MR `!577`        |
|                 | `PATCH`  | `/v1/channels/overlays/tts`                      | `overlays:edit`       | MR `!577`        |
| Donation Goal   | `GET`    | `/v1/channels/overlays/donation-goal`            | `overlays:read`       | MR `!577`        |
|                 | `POST`   | `/v1/channels/overlays/donation-goal/{id}/progress` | `overlays:edit`    | MR `!577` (`ADD`/`SUBTRACT`/`SET`) |
| End Credits     | `GET`    | `/v1/channels/overlays/end-credits`              | `overlays:read`       | MR `!577`        |
|                 | `POST`   | `/v1/channels/overlays/end-credits/roll`         | `overlays:edit`       | MR `!577`        |
| Alert Boxes     | `GET`    | `/v1/alert-boxes`, `/v1/alert-boxes/{id}`        | `alerts:read`         | MR `!577`        |
|                 | `PATCH`  | `/v1/alert-boxes/{id}`                           | `alerts:edit`         | MR `!577`        |
|                 | `POST`   | `/v1/alert-boxes/{id}/preview`                   | `alerts:edit`         | MR `!577`        |
| Dudes           | `GET`    | `/v1/channels/overlays/dudes/policy`             | `overlays:read`       | Политика спрайтов|
|                 | `PUT`    | `/v1/channels/overlays/dudes/safe-mode`          | `overlays:edit`       | Safe Mode        |
| Song Requests   | `GET`    | `/v1/song-requests/current`, `/v1/song-requests/queue` | `song_requests:read` | Трек и очередь |
|                 | `POST`   | `/v1/song-requests/{play,play-next,pause,skip,volume}` | `song_requests:edit` | Управление    |
|                 | `DELETE` | `/v1/song-requests/queue`                        | `song_requests:edit`  | Очистка очереди  |
|                 | `PUT`    | `/v1/song-requests/playback-output`              | `song_requests:edit`  | Выход плеера     |
|                 | `POST`   | `/v1/song-requests/playlist/items/{id}/play`     | `song_requests:edit`  | Плейлист         |
| Giveaways       | `GET`    | `/v1/giveaways`, `/v1/giveaways/{id}`, `/v1/giveaways/{id}/participants` | `giveaways:read` | Список и участники |
|                 | `POST`   | `/v1/giveaways/{id}/{start,stop,choose-winners}` | `giveaways:edit`      | Управление       |
| Events          | `GET`    | `/v1/events`                                     | `events:read`         | Список           |
|                 | `POST`   | `/v1/events/{id}/toggle`                         | `events:edit`         | Переключение     |
| Commands        | `GET`    | `/v1/commands`, `/v1/commands/{id}`              | `commands:read`       | Список и детали  |
|                 | `PATCH`  | `/v1/commands/{id}`                              | `commands:edit`       | Read-modify-write|
| Timers          | `GET`    | `/v1/timers`                                     | `timers:read`         | Список           |
|                 | `PATCH`  | `/v1/timers/{id}`                                | `timers:edit`         | Read-modify-write|
| Keywords        | `GET`    | `/v1/keywords`                                   | `keywords:read`       | Список           |
|                 | `PATCH`  | `/v1/keywords/{id}`                              | `keywords:edit`       | Read-modify-write|
| Variables       | `GET`    | `/v1/variables`                                  | `variables:read`      | Список           |
|                 | `PATCH`  | `/v1/variables/{id}`                             | `variables:edit`      | Изменение значения|
|                 | `POST`   | `/v1/variables/evaluate`                         | `variables:edit`      | Вычисление JS    |

---

## 3. Real-Time GraphQL WebSocket (`graphql-transport-ws`, MR `!577`)

Реализован в `crates/twir-deck-core/src/realtime.rs` поверх `tokio-tungstenite` (`rustls`):

- **URL:** `wss://<host>/api/query` (или `ws://<host>/api/query` для локального HTTP-инстанса), вычисляется через `TwirEndpoints::graphql_ws_url()`.
- **Субпротокол:** `Sec-WebSocket-Protocol: graphql-transport-ws`.
- **Авторизация:**
  - Заголовки HTTP Upgrade: `Authorization: Bearer <access_token>` и (если выбран канал) `X-Channel-ID: <channel_id>`.
  - Сообщение `connection_init`:
    ```json
    {
      "type": "connection_init",
      "payload": {
        "authorization": "Bearer <access_token>",
        "X-Channel-ID": "<optional-channel-uuid>"
      }
    }
    ```
- **Подписки (мультиплексируются динамически только для видимых кнопок):**
  - `dashboardStats` (`dashboard:read`) → `Live Stats`, `Stream Info Preset`
  - `overlaysBeRightBackStart` + `overlaysBeRightBackStop` (`overlays:read`) → `BRB Timer`
  - `overlaysTTS` (`overlays:read`) → `TTS Control`
  - `overlaysDonationGoal` (`overlays:read`) → `Donation Goal`
  - `nowPlayingCurrentTrack` (`overlays:read`) + `songRequestPlaybackState` + `songRequestQueueUpdated` (`song_requests:read`) → `Song Requests`
  - `giveawaysParticipants(giveawayId: $id)` (`giveaways:read`) → `Giveaway`
- **Keep-alive и устойчивость:** ответы `pong` на серверные `ping`, ротация OAuth-токена через `OAuthManager::refresh_after_unauthorized` при HTTP 401 / close `4401`, экспоненциальный backoff с джиттером (±20%).
- **Graceful Fallback:** если сервер Twir ещё не имеет MR `!577` (HTTP `401`/`403`/`404`, закрытие на `connection_init` или `FORBIDDEN` на подписки), клиент тихо переходит в статус `fallback_polling` с длинным бэкоффом (60–300 с), а существующий цикл REST-поллинга продолжает обновлять все кнопки без спама в логах.
