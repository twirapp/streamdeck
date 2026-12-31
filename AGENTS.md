# PROJECT KNOWLEDGE BASE

**Stack:** Rust (edition 2024), Cargo workspace (`twir-deck-core`, `twir-deck-render`, `twir-deck-server`, `twir-deck-openaction`), `openaction` 2.8, `axum` 0.8, `reqwest` (`rustls-tls`), `tokio-tungstenite` (`rustls-tls-webpki-roots`), `resvg` + `tiny-skia` + `image`.
Zero external runtimes (no Python or Node.js bundled in `.sdPlugin`).

## REPOSITORY MAP

| Area                            | Location                                                                                  |
| ------------------------------- | ----------------------------------------------------------------------------------------- |
| Config, paths & Twir endpoints  | `crates/twir-deck-core/src/config.rs` (`AppConfig`, `ConfigStore`, `TwirEndpoints`)       |
| OAuth 2.1 + PKCE + rotation     | `crates/twir-deck-core/src/oauth.rs` (`OAuthManager`, `TokenStorage`)                     |
| Twir REST client                | `crates/twir-deck-core/src/api.rs` (`TwirClient`, `extract_json_path`)                    |
| Realtime GraphQL WS             | `crates/twir-deck-core/src/realtime.rs` (`RealtimeHandle`, `RealtimeTopic`, `RealtimeEvent`) |
| Slot model, cache & press logic | `crates/twir-deck-core/src/slot.rs` (`SlotConfig`, `SlotFrameCache`, `PressDetector`)     |
| Action executor & live cache    | `crates/twir-deck-core/src/executor.rs` (`ActionEngine`)                                  |
| SVG renderer, templates, icons  | `crates/twir-deck-render/src/{lib.rs,templates.rs,icons.rs}`                              |
| Embedded HTTP API & Studio SPA  | `crates/twir-deck-server/src/lib.rs`, `crates/twir-deck-server/static/index.html`         |
| OpenAction binary & actions     | `crates/twir-deck-openaction/src/{main.rs,actions.rs,presets.rs}`                         |
| Static icon generator           | `crates/twir-deck-openaction/src/bin/render_icons.rs`                                     |
| `.sdPlugin` manifest & PI       | `plugin/manifest.json`, `plugin/propertyInspector/index.html`, `plugin/icons/`            |
| Local OpenDeck install script   | `scripts/install-opendeck.sh`                                                             |
| CI & cross-platform releases    | `.github/workflows/ci.yml`, `.github/workflows/release.yml`                               |
| Documentation                   | `README.md`, `README.ru.md`, `docs/{getting-started,examples,actions,configuration,architecture,api,backlog,DESIGN}.md`, `docs/ru/{getting-started,examples,actions,configuration,architecture,api,backlog}.md` |

## ARCHITECTURAL CONTRACT

Invariants (details in [docs/architecture.md](docs/architecture.md)):

1. **Crate dependency direction:**
   - `twir-deck-core` — pure domain; **must not** know about OpenAction, HTTP server, SVG rendering, or specific hardware.
   - `twir-deck-render` → `twir-deck-core` (slot types only).
   - `twir-deck-server` → `twir-deck-core` + `twir-deck-render`.
   - `twir-deck-openaction` → `twir-deck-core` + `twir-deck-render` + `twir-deck-server` (composition root).
2. **Code safety:** `unsafe_code = "forbid"` at workspace level (`Cargo.toml`); no `unwrap()` / `expect()` in production paths (return `CoreError` / `RenderError` / `anyhow::Result`).
3. **OAuth refresh-token rotation:** Twir revokes the entire token family if a rotated `refresh_token` is reused. Every refresh (REST or WS) must flow through the single-flight `refresh_lock` in `OAuthManager`, re-checking the current token inside the lock and persisting to disk atomically **before** releasing the lock.
4. **Atomic private persistence:** `config.json` and `tokens.json` are written only via `atomic_write_private` (temp file → `0600` on Unix → `sync_all` → `rename`). Secret tokens are never exposed in `AuthStatus`, `/api/status`, logs, or Property Inspector. Legacy/removed slot action types in `config.json` are skipped leniently (`deserialize_slots_lenient`).
5. **Single source of truth for actions & presets:** Every OpenAction action stays synchronized across:
   - `ActionConfig` (`crates/twir-deck-core/src/slot.rs`) + `ActionEngine` (`executor.rs`) + `RealtimeTopic` (`realtime.rs`, if subscribed);
   - `presets.rs` (`UUID_*`, `ALL_ACTION_UUIDS`, `default_config_for_uuid`);
   - `actions.rs` (`define_twir_action!`) + `main.rs` (`openaction::register_action`);
   - `bin/render_icons.rs` + `plugin/manifest.json` (`SupportedInMultiActions: true`, `DisableAutomaticStates: true`, distinct cross-platform `CodePath*` entries kept in sync with `scripts/install-opendeck.sh` and `.github/workflows/release.yml`);
   - `twir-deck-server` (`static/index.html`, `/api/resources/{kind}`, preview demo vars);
   - `docs/actions.md`, `docs/examples.md`, `docs/api.md` and their Russian mirrors in `docs/ru/`.
6. **Frame deduplication & XML safety:** Outgoing button frames are deduplicated via `SlotFrameCache` using SHA-256 of `ButtonRenderInput`; user text and colors in SVG templates always pass through `xml_escape` and `sanitize_color`.
7. **Logs on `stderr` only:** `tracing_subscriber` writes strictly to `stderr` so `stdout` stays clean (an initial startup line is permitted in `--studio` mode).

## VERIFICATION MATRIX

| Invariant                                                        | Verification Command                                                                |
| ---------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| No `unsafe`, zero clippy warnings, valid formatting              | `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`  |
| Single-flight OAuth refresh (no race / family revocation)        | `cargo test -p twir-deck-core oauth::tests`                                         |
| GraphQL WS auth, ping/pong, reconnect, and polling fallback      | `cargo test -p twir-deck-core realtime::tests`                                      |
| `TwirClient`, `ActionEngine`, `SlotFrameCache`, press detection  | `cargo test -p twir-deck-core`                                                      |
| Valid PNG, 180° JPEG, frame cache, icons, XML escaping           | `cargo test -p twir-deck-render`                                                    |
| Embedded HTTP API (`/api/status`, `/api/preview`, CRUD)          | `cargo test -p twir-deck-server`                                                    |
| Local `.sdPlugin` build & static icon generation                 | `./scripts/install-opendeck.sh`                                                     |

## COMMANDS

```bash
cargo test --workspace                                                     # All unit & HTTP tests
cargo clippy --workspace --all-targets -- -D warnings                      # Strict workspace lint
cargo fmt --all --check                                                    # Format check
./scripts/install-opendeck.sh                                              # Release build + icons + OpenDeck install
BUILD_PROFILE=debug ./scripts/install-opendeck.sh                          # Fast debug reinstall
cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio # Standalone Studio without hardware
```

## GIT

- Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`, `ci:`), **no** `Co-authored-by`.
- Never commit `target/`, `tokens.json`, local `config.json`, or built `.sdPlugin` / `.streamDeckPlugin` archives.
- Canonical repository: `github.com/twirapp/streamdeck` (`origin`). Push release tags (`vX.Y.Z`) only when explicitly requested.
