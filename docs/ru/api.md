[English](../api.md) | **Русский**

# API и протоколы

Twir Stream Deck предоставляет один локальный loopback HTTP API и общается с Twir по HTTPS REST и GraphQL WebSocket:

1. **Встроенный Studio HTTP API** (`crates/twir-deck-server`, слушает строго на `127.0.0.1:38417`, при занятости переходит на свободный эфемерный порт).
2. **Контракт внешнего Twir API** (`crates/twir-deck-core/src/{api.rs,oauth.rs,realtime.rs}`, по умолчанию `https://twir.app/api` и `wss://twir.app/api/query`).

---

## 1. Локальный Studio HTTP API (`twir-deck-server`)

### Соглашения

- Привязан исключительно к loopback (`127.0.0.1`) с `CorsLayer::permissive()` для локального SPA и Property Inspector.
- Запросы и ответы используют `application/json`, кроме `GET /` (`text/html`).
- Ошибки возвращают `{ "error": "message" }` с HTTP `400` (невалидный конфиг/URL), `401` (нет авторизации), `404` (слот не найден), статусом внешнего Twir API либо `500`.

### Эндпоинты

| Метод    | Путь                       | Назначение                                                                                                  |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `GET`    | `/`                        | Встроенное SPA веб-конфигуратора и Virtual Web Deck (`static/index.html`)                                   |
| `GET`    | `/api/status`              | Статус OAuth (`AuthStatus`, без секретов), `user`, `realtime_status`, `config` и список встроенных `icons`  |
| `PUT`    | `/api/config`              | Обновить `api_base_url`, `client_id`, `active_channel_id`, `long_press_ms`, `poll_interval_ms`              |
| `POST`   | `/api/auth/start`          | Запустить loopback-авторизацию OAuth 2.1 + PKCE (`{ "scopes"?: "..." }` → `{ authorize_url, redirect_uri, client_id }`) |
| `POST`   | `/api/auth/logout`         | Best-effort отзыв токена и удаление `tokens.json` (`{ "ok": true }`)                                        |
| `GET`    | `/api/channels`            | Список доступных каналов (`GET /v1/dashboards`, фолбэк на `/api/oauth/userinfo` → `{ channels, source }`)   |
| `GET`    | `/api/resources/{kind}`    | Автодополнение ресурсов канала: `kind` ∈ `events \| commands \| timers \| keywords \| variables \| giveaways \| alert-boxes` |
| `GET`    | `/api/slots`               | Все сохранённые слоты с полями `config`, `runtime` и `preview_data_uri`                                     |
| `PUT`    | `/api/slots/{id}`          | Создать/обновить `SlotConfig`, обновить состояние слота и уведомить OpenAction (`SlotUpdated`)              |
| `DELETE` | `/api/slots/{id}`          | Удалить слот из `config.json`                                                                               |
| `POST`   | `/api/slots/{id}/trigger`  | Сработать слот из Virtual Web Deck (`{ "long_press"?: bool }` → `{ runtime, preview_data_uri }`)            |
| `POST`   | `/api/preview`             | Отрендерить произвольный `ButtonVisualConfig` с демо-переменными → `{ data_uri, width, height }`            |

### Команды Property Inspector → Плагин (`sendToPlugin`)

Лёгкий [`plugin/propertyInspector/index.html`](../../plugin/propertyInspector/index.html) отправляет три команды, обрабатываемые в `crates/twir-deck-openaction/src/actions.rs`:

| `command`          | Поля payload     | Действие                                                                                                   |
| ------------------ | ---------------- | ---------------------------------------------------------------------------------------------------------- |
| `openConfigurator` | —                | Открывает `http://127.0.0.1:<port>/?slot=<context>` в браузере пользователя                                |
| `getStatus`        | —                | Запрашивает событие `status` (`authenticated`, `realtimeStatus`, `apiBaseUrl`, `configuratorUrl`, `slotConfig`) |
| `quickLabel`       | `label: string`  | Обновляет `visual.label` и сразу перерисовывает кнопку без открытия Studio                                 |

---

## 2. Контракт Twir REST API (`<origin>/api`)

Каждый запрос к `/v1/*` содержит заголовки:
- `Authorization: Bearer <access_token>` (с автоматическим single-flight обновлением при `401`)
- `X-Channel-ID: <active_channel_id>` (если выбран целевой канал)

### OAuth 2.1

| Метод  | Путь                   | Назначение                                                    |
| ------ | ---------------------- | ------------------------------------------------------------- |
| `POST` | `/api/oauth/register`  | Динамическая регистрация публичного клиента по RFC 7591       |
| `GET`  | `/api/oauth/authorize` | Подтверждение доступа (`PKCE S256`, `resource=<origin>/api`)  |
| `POST` | `/api/oauth/token`     | Обмен authorization code и ротация `refresh_token`            |
| `POST` | `/api/oauth/revoke`    | Отзыв refresh-токена при выходе                               |
| `GET`  | `/api/oauth/userinfo`  | Профиль авторизованного пользователя и метаданные его канала  |

### REST-эндпоинты, используемые в `TwirClient`

| Раздел          | Метод    | Путь                                                     | OAuth Scope           | Примечания                     |
| --------------- | -------- | -------------------------------------------------------- | --------------------- | ------------------------------ |
| Каналы/Стрим    | `GET`    | `/v1/dashboards`                                         | `dashboard:read`      | Список доступных каналов       |
|                 | `GET`    | `/v1/dashboard/stats`                                    | `dashboard:read`      | Живая статистика и стрим       |
|                 | `PATCH`  | `/v1/channels/stream-info`                               | `dashboard:edit`      | Обновление названия и категории |
| BRB             | `GET`    | `/v1/channels/overlays/brb/state`                        | `overlays:read`       | Текущее состояние таймера BRB  |
|                 | `PUT`    | `/v1/channels/overlays/brb/start`                        | `overlays:edit`       | `{ time, text }`               |
|                 | `PUT`    | `/v1/channels/overlays/brb/stop`                         | `overlays:edit`       | Остановка BRB-оверлея          |
| TTS-оверлей     | `GET`    | `/v1/channels/overlays/tts`                              | `overlays:read`       | Настройки TTS-оверлея          |
|                 | `PATCH`  | `/v1/channels/overlays/tts`                              | `overlays:edit`       | Вкл/выкл, авточтение и громкость |
| Donation Goal   | `GET`    | `/v1/channels/overlays/donation-goal`                    | `overlays:read`       | Активная цель сборов           |
|                 | `POST`   | `/v1/channels/overlays/donation-goal/{id}/progress`      | `overlays:edit`       | Корректировка прогресса (`ADD`/`SUBTRACT`/`SET`) |
| End Credits     | `GET`    | `/v1/channels/overlays/end-credits`                      | `overlays:read`       | Настройки End Credits          |
|                 | `POST`   | `/v1/channels/overlays/end-credits/roll`                 | `overlays:edit`       | Запуск прокрутки титров        |
| Alert Boxes     | `GET`    | `/v1/alert-boxes`, `/v1/alert-boxes/{id}`                | `alerts:read`         | Список и детали бокса          |
|                 | `PATCH`  | `/v1/alert-boxes/{id}`                                   | `alerts:edit`         | Включение или мьют бокса       |
|                 | `POST`   | `/v1/alert-boxes/{id}/preview`                           | `alerts:edit`         | Запуск тестового алерта        |
| Dudes           | `GET`    | `/v1/channels/overlays/dudes/policy`                     | `overlays:read`       | Политика спрайтов              |
|                 | `PUT`    | `/v1/channels/overlays/dudes/safe-mode`                  | `overlays:edit`       | Переключение Safe Mode         |
| Song Requests   | `GET`    | `/v1/song-requests/current`, `/v1/song-requests/queue`   | `song_requests:read`  | Текущий трек и очередь         |
|                 | `POST`   | `/v1/song-requests/{play,play-next,pause,skip,volume}`   | `song_requests:edit`  | Воспроизведение и громкость    |
|                 | `DELETE` | `/v1/song-requests/queue`                                | `song_requests:edit`  | Очистка очереди                |
|                 | `PUT`    | `/v1/song-requests/playback-output`                      | `song_requests:edit`  | Вывод звука                    |
|                 | `POST`   | `/v1/song-requests/playlist/items/{id}/play`             | `song_requests:edit`  | Запуск элемента плейлиста      |
| Giveaways       | `GET`    | `/v1/giveaways`, `/v1/giveaways/{id}`, `/v1/giveaways/{id}/participants` | `giveaways:read` | Список и участники       |
|                 | `POST`   | `/v1/giveaways/{id}/{start,stop,choose-winners}`         | `giveaways:edit`      | Управление и выбор победителя  |
| Events          | `GET`    | `/v1/events`                                             | `events:read`         | Список                         |
|                 | `POST`   | `/v1/events/{id}/toggle`                                 | `events:edit`         | Переключение                   |
| Commands        | `GET`    | `/v1/commands`, `/v1/commands/{id}`                      | `commands:read`       | Список и детали                |
|                 | `PATCH`  | `/v1/commands/{id}`                                      | `commands:edit`       | Read-modify-write              |
| Timers          | `GET`    | `/v1/timers`                                             | `timers:read`         | Список                         |
|                 | `PATCH`  | `/v1/timers/{id}`                                        | `timers:edit`         | Read-modify-write              |
| Keywords        | `GET`    | `/v1/keywords`                                           | `keywords:read`       | Список                         |
|                 | `PATCH`  | `/v1/keywords/{id}`                                      | `keywords:edit`       | Read-modify-write              |
| Variables       | `GET`    | `/v1/variables`                                          | `variables:read`      | Список                         |
|                 | `PATCH`  | `/v1/variables/{id}`                                     | `variables:edit`      | Обновление значения            |
|                 | `POST`   | `/v1/variables/evaluate`                                 | `variables:edit`      | Выполнение JS-скрипта          |

---

## 3. GraphQL WebSocket в реальном времени (`graphql-transport-ws`)

Реализован в `crates/twir-deck-core/src/realtime.rs` на `tokio-tungstenite` (`rustls`):

- **URL:** `wss://<host>/api/query` (или `ws://<host>/api/query` для локальных HTTP-инстансов), вычисляется в `TwirEndpoints::graphql_ws_url()`.
- **Подпротокол:** `Sec-WebSocket-Protocol: graphql-transport-ws`.
- **Аутентификация:**
  - HTTP Upgrade заголовки: `Authorization: Bearer <access_token>` и (если выбран канал) `X-Channel-ID: <channel_id>`.
  - Payload сообщения `connection_init`:
    ```json
    {
      "type": "connection_init",
      "payload": {
        "authorization": "Bearer <access_token>",
        "X-Channel-ID": "<optional-channel-uuid>"
      }
    }
    ```
- **Подписки (динамически мультиплексируются только для видимых кнопок):**
  - `dashboardStats` (`dashboard:read`) → `Live Stats`, `Stream Info Preset`
  - `overlaysBeRightBackStart` + `overlaysBeRightBackStop` (`overlays:read`) → `BRB Timer`
  - `overlaysTTS` (`overlays:read`) → `TTS Control`
  - `overlaysDonationGoal` (`overlays:read`) → `Donation Goal`
  - `nowPlayingCurrentTrack` (`overlays:read`) + `songRequestPlaybackState` + `songRequestQueueUpdated` (`song_requests:read`) → `Song Requests`
  - `giveawaysParticipants(giveawayId: $id)` (`giveaways:read`) → `Giveaway`
- **Keep-Alive и устойчивость:** отвечает `pong` на серверные `ping`-фреймы, обновляет OAuth-токены через `OAuthManager::refresh_after_unauthorized` при HTTP `401` / закрытии WS с кодом `4401` и использует экспоненциальный backoff с разбросом ±20%.
- **Плавный фолбэк:** если WebSocket-транспорт временно недоступен или заблокирован сетью/прокси (например, HTTP `401`/`403`/`404`, закрытие на этапе `connection_init` или ошибки подписки `FORBIDDEN`), клиент тихо переходит в режим `fallback_polling` с длинным интервалом переподключения (60–300 с), а REST-опрос продолжает обновлять кнопки без спама в логах.
