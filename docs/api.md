**English** | [Русский](ru/api.md)

# API & Protocols

Twir Stream Deck exposes one local loopback API and talks to Twir over HTTPS REST and GraphQL WebSocket:

1. **Embedded Studio HTTP API** (`crates/twir-deck-server`, bound strictly to `127.0.0.1:38417`, falling back to an ephemeral port if busy).
2. **Twir External API Contract** (`crates/twir-deck-core/src/{api.rs,oauth.rs,realtime.rs}`, defaulting to `https://twir.app/api` and `wss://twir.app/api/query`).

---

## 1. Local Studio HTTP API (`twir-deck-server`)

### Conventions

- Bound exclusively to loopback (`127.0.0.1`) with `CorsLayer::permissive()` for the local SPA and Property Inspector.
- Requests and responses use `application/json`, except `GET /` (`text/html`).
- Errors return `{ "error": "message" }` with HTTP `400` (invalid config/URL), `401` (not authenticated), `404` (slot not found), upstream Twir API status, or `500`.

### Endpoints

| Method   | Path                       | Purpose                                                                                                     |
| -------- | -------------------------- | ----------------------------------------------------------------------------------------------------------- |
| `GET`    | `/`                        | Embedded Web Configurator & Virtual Web Deck SPA (`static/index.html`)                                      |
| `GET`    | `/api/status`              | OAuth status (`AuthStatus`, no secrets), `user`, `realtime_status`, `config`, and built-in `icons` list     |
| `PUT`    | `/api/config`              | Update `api_base_url`, `client_id`, `active_channel_id`, `long_press_ms`, `poll_interval_ms`                |
| `POST`   | `/api/auth/start`          | Start OAuth 2.1 + PKCE loopback login (`{ "scopes"?: "..." }` → `{ authorize_url, redirect_uri, client_id }`) |
| `POST`   | `/api/auth/logout`         | Best-effort token revoke and delete `tokens.json` (`{ "ok": true }`)                                        |
| `GET`    | `/api/channels`            | List accessible channels (`GET /v1/dashboards`, fallback to `/api/oauth/userinfo` → `{ channels, source }`) |
| `GET`    | `/api/resources/{kind}`    | Autocomplete channel resources: `kind` ∈ `events \| commands \| timers \| keywords \| variables \| giveaways \| alert-boxes` |
| `GET`    | `/api/slots`               | All saved slots with `config`, `runtime`, and `preview_data_uri`                                            |
| `PUT`    | `/api/slots/{id}`          | Create/update `SlotConfig`, refresh slot state, and notify OpenAction (`SlotUpdated`)                       |
| `DELETE` | `/api/slots/{id}`          | Delete a slot from `config.json`                                                                            |
| `POST`   | `/api/slots/{id}/trigger`  | Trigger a slot from Virtual Web Deck (`{ "long_press"?: bool }` → `{ runtime, preview_data_uri }`)          |
| `POST`   | `/api/preview`             | Render an arbitrary `ButtonVisualConfig` with demo variables → `{ data_uri, width, height }`                |

### Property Inspector → Plugin Commands (`sendToPlugin`)

The lightweight [`plugin/propertyInspector/index.html`](../plugin/propertyInspector/index.html) sends three commands handled in `crates/twir-deck-openaction/src/actions.rs`:

| `command`          | Payload Fields   | Action                                                                                                     |
| ------------------ | ---------------- | ---------------------------------------------------------------------------------------------------------- |
| `openConfigurator` | —                | Opens `http://127.0.0.1:<port>/?slot=<context>` in the user's browser                                      |
| `getStatus`        | —                | Requests a `status` event (`authenticated`, `realtimeStatus`, `apiBaseUrl`, `configuratorUrl`, `slotConfig`) |
| `quickLabel`       | `label: string`  | Updates `visual.label` and immediately re-renders the button without opening Studio                        |

---

## 2. Twir REST API Contract (`<origin>/api`)

Every `/v1/*` request carries:
- `Authorization: Bearer <access_token>` (with automatic single-flight refresh on `401`)
- `X-Channel-ID: <active_channel_id>` (when a target channel is selected)

### OAuth 2.1

| Method | Path                   | Purpose                                                     |
| ------ | ---------------------- | ----------------------------------------------------------- |
| `POST` | `/api/oauth/register`  | RFC 7591 dynamic public client registration                 |
| `GET`  | `/api/oauth/authorize` | User consent (`PKCE S256`, `resource=<origin>/api`)         |
| `POST` | `/api/oauth/token`     | Authorization code exchange and `refresh_token` rotation    |
| `POST` | `/api/oauth/revoke`    | Revoke refresh token on sign-out                            |
| `GET`  | `/api/oauth/userinfo`  | Authenticated user profile and own channel metadata         |

### REST Endpoints Used by `TwirClient`

| Area            | Method   | Path                                                     | OAuth Scope           | Notes                          |
| --------------- | -------- | -------------------------------------------------------- | --------------------- | ------------------------------ |
| Channels/Stream | `GET`    | `/v1/dashboards`                                         | `dashboard:read`      | Accessible channel list        |
|                 | `GET`    | `/v1/dashboard/stats`                                    | `dashboard:read`      | Live channel stats & stream    |
|                 | `PATCH`  | `/v1/channels/stream-info`                               | `dashboard:edit`      | Update stream title & category |
| BRB             | `GET`    | `/v1/channels/overlays/brb/state`                        | `overlays:read`       | Current BRB countdown state    |
|                 | `PUT`    | `/v1/channels/overlays/brb/start`                        | `overlays:edit`       | `{ time, text }`               |
|                 | `PUT`    | `/v1/channels/overlays/brb/stop`                         | `overlays:edit`       | Stop BRB overlay               |
| TTS Overlay     | `GET`    | `/v1/channels/overlays/tts`                              | `overlays:read`       | TTS overlay settings           |
|                 | `PATCH`  | `/v1/channels/overlays/tts`                              | `overlays:edit`       | Update enabled, auto-read, volume |
| Donation Goal   | `GET`    | `/v1/channels/overlays/donation-goal`                    | `overlays:read`       | Active donation goal           |
|                 | `POST`   | `/v1/channels/overlays/donation-goal/{id}/progress`      | `overlays:edit`       | Adjust progress (`ADD`/`SUBTRACT`/`SET`) |
| End Credits     | `GET`    | `/v1/channels/overlays/end-credits`                      | `overlays:read`       | End Credits settings           |
|                 | `POST`   | `/v1/channels/overlays/end-credits/roll`                 | `overlays:edit`       | Trigger End Credits playback   |
| Alert Boxes     | `GET`    | `/v1/alert-boxes`, `/v1/alert-boxes/{id}`                | `alerts:read`         | List & box details             |
|                 | `PATCH`  | `/v1/alert-boxes/{id}`                                   | `alerts:edit`         | Enable or mute alert box       |
|                 | `POST`   | `/v1/alert-boxes/{id}/preview`                           | `alerts:edit`         | Trigger live alert preview     |
| Dudes           | `GET`    | `/v1/channels/overlays/dudes/policy`                     | `overlays:read`       | Sprite policy                  |
|                 | `PUT`    | `/v1/channels/overlays/dudes/safe-mode`                  | `overlays:edit`       | Safe Mode toggle               |
| Song Requests   | `GET`    | `/v1/song-requests/current`, `/v1/song-requests/queue`   | `song_requests:read`  | Current track & queue          |
|                 | `POST`   | `/v1/song-requests/{play,play-next,pause,skip,volume}`   | `song_requests:edit`  | Playback & volume control      |
|                 | `DELETE` | `/v1/song-requests/queue`                                | `song_requests:edit`  | Clear queue                    |
|                 | `PUT`    | `/v1/song-requests/playback-output`                      | `song_requests:edit`  | Playback output                |
|                 | `POST`   | `/v1/song-requests/playlist/items/{id}/play`             | `song_requests:edit`  | Playlist item playback         |
| Giveaways       | `GET`    | `/v1/giveaways`, `/v1/giveaways/{id}`, `/v1/giveaways/{id}/participants` | `giveaways:read` | List & participants     |
|                 | `POST`   | `/v1/giveaways/{id}/{start,stop,choose-winners}`         | `giveaways:edit`      | Lifecycle & winner selection   |
| Events          | `GET`    | `/v1/events`                                             | `events:read`         | List                           |
|                 | `POST`   | `/v1/events/{id}/toggle`                                 | `events:edit`         | Toggle                         |
| Commands        | `GET`    | `/v1/commands`, `/v1/commands/{id}`                      | `commands:read`       | List & detail                  |
|                 | `PATCH`  | `/v1/commands/{id}`                                      | `commands:edit`       | Read-modify-write              |
| Timers          | `GET`    | `/v1/timers`                                             | `timers:read`         | List                           |
|                 | `PATCH`  | `/v1/timers/{id}`                                        | `timers:edit`         | Read-modify-write              |
| Keywords        | `GET`    | `/v1/keywords`                                           | `keywords:read`       | List                           |
|                 | `PATCH`  | `/v1/keywords/{id}`                                      | `keywords:edit`       | Read-modify-write              |
| Variables       | `GET`    | `/v1/variables`                                          | `variables:read`      | List                           |
|                 | `PATCH`  | `/v1/variables/{id}`                                     | `variables:edit`      | Update value                   |
|                 | `POST`   | `/v1/variables/evaluate`                                 | `variables:edit`      | Evaluate JS script             |

---

## 3. Real-Time GraphQL WebSocket (`graphql-transport-ws`)

Implemented in `crates/twir-deck-core/src/realtime.rs` on `tokio-tungstenite` (`rustls`):

- **URL:** `wss://<host>/api/query` (or `ws://<host>/api/query` for local HTTP instances), computed by `TwirEndpoints::graphql_ws_url()`.
- **Subprotocol:** `Sec-WebSocket-Protocol: graphql-transport-ws`.
- **Authentication:**
  - HTTP Upgrade headers: `Authorization: Bearer <access_token>` and (when selected) `X-Channel-ID: <channel_id>`.
  - `connection_init` payload:
    ```json
    {
      "type": "connection_init",
      "payload": {
        "authorization": "Bearer <access_token>",
        "X-Channel-ID": "<optional-channel-uuid>"
      }
    }
    ```
- **Subscriptions (dynamically multiplexed for visible buttons only):**
  - `dashboardStats` (`dashboard:read`) → `Live Stats`, `Stream Info Preset`
  - `overlaysBeRightBackStart` + `overlaysBeRightBackStop` (`overlays:read`) → `BRB Timer`
  - `overlaysTTS` (`overlays:read`) → `TTS Control`
  - `overlaysDonationGoal` (`overlays:read`) → `Donation Goal`
  - `nowPlayingCurrentTrack` (`overlays:read`) + `songRequestPlaybackState` + `songRequestQueueUpdated` (`song_requests:read`) → `Song Requests`
  - `giveawaysParticipants(giveawayId: $id)` (`giveaways:read`) → `Giveaway`
- **Keep-Alive & Resilience:** Responds with `pong` to server `ping` frames, rotates OAuth tokens through `OAuthManager::refresh_after_unauthorized` on HTTP `401` / WS close `4401`, and uses exponential backoff with ±20% jitter.
- **Graceful Fallback:** If WebSocket real-time transport is temporarily unavailable or blocked by a network/proxy (e.g., HTTP `401`/`403`/`404`, close during `connection_init`, or `FORBIDDEN` subscription errors), the client transitions quietly to `fallback_polling` with long backoff (60–300 s) while REST polling continues updating buttons without log spam.
