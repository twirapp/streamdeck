**English** | [Русский](ru/configuration.md)

# Configuration & OAuth

Twir Stream Deck stores configuration and OAuth tokens locally in separate files written atomically (temporary file → `0600` permissions on Unix → `fsync` → `rename`).

## File Locations

The config directory is resolved by `default_config_dir()` (`crates/twir-deck-core/src/config.rs`, using `directories::ProjectDirs::from("app", "twir", "twir-streamdeck")`):

| OS      | Default Directory                                                |
| ------- | ---------------------------------------------------------------- |
| Linux   | `$XDG_CONFIG_HOME/twir-streamdeck` (`~/.config/twir-streamdeck`) |
| macOS   | `~/Library/Application Support/app.twir.twir-streamdeck`         |
| Windows | `%APPDATA%\twir\twir-streamdeck\config`                          |

Two files live inside this directory:

- **`config.json`** — connection settings, timings, and saved button slot configurations (`AppConfig`).
- **`tokens.json`** — active `access_token` / `refresh_token`, expiration timestamp, granted scopes, `client_id`, and `api_origin` (`TokenSet`). **Treat this file as a secret — never commit or share it.**

## Environment Variables & CLI Flags

| Variable / Flag             | Read In                                  | Default                          | Purpose                                                               |
| --------------------------- | ---------------------------------------- | -------------------------------- | --------------------------------------------------------------------- |
| `TWIR_STREAMDECK_CONFIG_DIR`| `twir-deck-core/src/config.rs`           | OS default (table above)         | Overrides the directory holding `config.json` and `tokens.json`       |
| `RUST_LOG`                  | `twir-deck-openaction/src/main.rs`       | `info`                           | `tracing_subscriber` log filter (always written to `stderr`)          |
| `--studio` (CLI flag)       | `twir-deck-openaction/src/main.rs`       | off                              | Runs only the embedded Web Configurator & Virtual Deck without a host |
| `OPENDECK_PLUGINS_DIR`      | `scripts/install-opendeck.sh`            | OS OpenDeck `plugins` directory  | Overrides the `.sdPlugin` install path                                |
| `BUILD_PROFILE`             | `scripts/install-opendeck.sh`            | `release`                        | Cargo build profile (`release` or `debug`)                            |

## `config.json` Fields (`AppConfig`)

All fields have safe defaults; the file is created automatically on first save.

| Field               | Type                         | Default              | Notes / Constraints                                                                          |
| ------------------- | ---------------------------- | -------------------- | -------------------------------------------------------------------------------------------- |
| `api_base_url`      | `string`                     | `"https://twir.app"` | Twir instance origin (`http` or `https`). Trailing slashes and path suffixes are normalized. |
| `client_id`         | `string \| null`             | `null`               | Public OAuth 2.1 `client_id`. Auto-registered via RFC 7591 if omitted.                       |
| `active_channel_id` | `string \| null`             | `null`               | Target channel UUID sent via `X-Channel-ID`. `null` = your own channel.                      |
| `local_server_port` | `u16`                        | `38417`              | Preferred `127.0.0.1` port for Studio (falls back to an ephemeral port `0` if busy).         |
| `long_press_ms`     | `u64`                        | `550`                | Long-press threshold in milliseconds (clamped to `200..=3000` via Studio API).               |
| `poll_interval_ms`  | `u64`                        | `3500`               | Background REST polling interval in milliseconds (clamped to `1000..=60000`).                |
| `slots`             | `Record<string, SlotConfig>` | `{}`                 | Saved button configs keyed by `SlotId`. Removed legacy action variants are safely skipped.   |

Minimal example `config.json`:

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

Authentication is implemented in `crates/twir-deck-core/src/oauth.rs` as a public native client (no `client_secret`):

1. **Dynamic Client Registration (RFC 7591):** When `client_id` is empty, the plugin registers itself via `POST <origin>/api/oauth/register` (`redirect_uris: ["http://127.0.0.1/callback"]`, `grant_types: ["authorization_code", "refresh_token"]`, `token_endpoint_auth_method: "none"`) and caches the resulting `client_id` in `config.json`.
2. **Loopback Callback:** `start_loopback_auth()` binds a temporary TCP listener on `127.0.0.1:0`, generates a 64-byte PKCE `code_verifier` (`S256`) and 32-byte `state`, and opens `<origin>/api/oauth/authorize` with `resource=<origin>/api`. Login wait timeout is 5 minutes.
3. **Requested Scopes (`DEFAULT_OAUTH_SCOPES`):**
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
4. **Single-Flight Refresh-Token Rotation:** Twir enforces strict one-time `refresh_token` rotation with no grace window — re-presenting an already rotated refresh token revokes the entire token family.
   - `OAuthManager` proactively refreshes 60 seconds before expiry (`REFRESH_SKEW_SECS = 60`) or upon `401 Unauthorized`.
   - Every refresh is serialized behind `refresh_lock` (`tokio::sync::Mutex`), re-checks the current token inside the lock, and atomically writes the new `tokens.json` **before** releasing the lock.
   - If the server returns `invalid_grant`, local tokens are cleared and keys switch to `offline` (`SIGN IN`).
5. **Sign Out (`logout`):** Sends a best-effort `POST <origin>/api/oauth/revoke` and removes `tokens.json`.

## Self-Hosted Twir & Multi-Channel Switching

- **Self-Hosted / Local Twir:** Set `api_base_url` in Studio (e.g. `http://127.0.0.1:3005` or `https://twir.example.com`). Changing `api_base_url` clears any previously auto-registered `client_id` so the new instance performs a clean registration.
- **Multi-Channel (Moderators & Editors):** Choose any channel you have access to in Studio's **Active Channel (X-Channel-ID)** dropdown (loaded via `GET /api/channels` → `GET /v1/dashboards`, falling back to `GET /api/oauth/userinfo`). The selected channel UUID is stored in `active_channel_id` and sent in `X-Channel-ID` on every REST and GraphQL WebSocket request.
