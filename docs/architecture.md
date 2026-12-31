**English** | [Русский](ru/architecture.md)

# Architecture

Twir Stream Deck compiles to a single native Rust binary with zero external runtimes (no Python or Node.js). Domain logic, OAuth, Twir REST & GraphQL WebSocket clients, and SVG button rendering are completely decoupled from OpenAction, so the same core powers **OpenDeck** (including Fifine AmpliGame D6), **Elgato Stream Deck**, **StreamDock**, the embedded **Virtual Web Deck**, and future Direct USB HID adapters.

## High-Level Overview

```text
┌───────────────────────────┐       OpenAction WS       ┌─────────────────────────────┐
│ OpenDeck / Elgato / D6    │ ◄───────────────────────► │ twir-deck-openaction        │
│ + Property Inspector (PI) │                           │ main.rs / actions / presets │
└─────────────┬─────────────┘                           └──────────────┬──────────────┘
              │ openUrl(127.0.0.1:38417/?slot=...)                     │
              ▼                                                        │ ServerNotification
┌───────────────────────────┐       HTTP JSON / SPA     ┌──────────────▼──────────────┐
│ Browser: Web Configurator │ ◄───────────────────────► │ twir-deck-server (Axum)     │
│ & Virtual Web Deck        │                           │ 127.0.0.1:38417             │
└───────────────────────────┘                           └──────────────┬──────────────┘
                                                                       │
                          ┌────────────────────────────────────────────┴───────────────┐
                          ▼                                                            ▼
           ┌──────────────────────────────┐                             ┌──────────────────────────────┐
           │ twir-deck-core               │                             │ twir-deck-render             │
           │ ActionEngine / TwirClient    │                             │ ButtonRenderer (resvg)       │
           │ RealtimeHandle (GraphQL WS)  │                             │ 5 SVG templates + 21 icons   │
           │ OAuthManager / ConfigStore   │                             │ PNG & 180°-rotated JPEG      │
           │ ButtonSlot / SlotFrameCache  │                             └──────────────────────────────┘
           └──────────────┬───────────────┘
                          │ HTTPS REST + WSS /api/query (graphql-transport-ws)
                          │ OAuth 2.1 Bearer + X-Channel-ID
                          ▼
           ┌──────────────────────────────┐
           │ Twir API (twir.app/api or    │
           │ self-hosted api_base_url)    │
           └──────────────────────────────┘
```

## Workspace Crates

| Crate                         | Responsibility                                                                                                  | Must Not Depend On                        |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------- | ----------------------------------------- |
| `crates/twir-deck-core`       | `AppConfig`/`ConfigStore`, `OAuthManager`, `TwirClient`, `RealtimeHandle`, `ButtonSlot`, `ActionEngine`, `SlotFrameCache`, `PressDetector` | OpenAction, Axum, SVG/PNG rendering, HID |
| `crates/twir-deck-render`     | `ButtonRenderer` (`resvg` + `tiny-skia` + `image`), 5 SVG templates, `{{placeholder}}` interpolator, 21 icons   | HTTP, Twir API, OpenAction, OAuth         |
| `crates/twir-deck-server`     | Embedded Axum server (`127.0.0.1`), Studio SPA (`static/index.html`), live preview, Virtual Web Deck            | OpenAction SDK, hardware adapters         |
| `crates/twir-deck-openaction` | Composition root (`main.rs`), 13 OpenAction actions (`actions.rs`), presets (`presets.rs`), `twir-render-icons` | OAuth/SVG internals                       |

Dependency graph is strictly unidirectional:

```text
twir-deck-openaction ─┬─► twir-deck-server ─┬─► twir-deck-render ─► twir-deck-core
                      │                     └─────────────────────► twir-deck-core
                      └───────────────────────────────────────────► twir-deck-core
```

## Event Lifecycle

### Key Press / Encoder Input

1. Host (OpenDeck / Elgato) sends `key_down` → `PressDetector::on_key_down` records `Instant::now()` for `instance_id`.
2. On `key_up`, `PressDetector::on_key_up` compares elapsed time against `long_press_ms` (default `550 ms`) and emits `SlotEvent::ShortPress` or `SlotEvent::LongPress`. Encoders dispatch `SlotEvent::DialRotate { ticks, pressed }` and `SlotEvent::DialPress` directly.
3. `PluginRuntime::execute_and_render` resolves `SlotConfig` (priority: persisted `config.json` → OpenAction settings → default preset from `presets.rs`).
4. `ActionEngine::handle_event` executes the Twir API call via `TwirClient`, updates `LiveStateCache`, and produces a `SlotRuntimeState` (`state`, `vars`, `progress`, `primary_value`, `is_on`).
   - `CoreError::NotAuthenticated` maps to `ButtonStateKind::Offline`.
   - Other failures map to `ButtonStateKind::Error` and call `instance.show_alert()`.
5. `ButtonRenderer::render` builds `ButtonRenderInput` (`visual` + `runtime` + `capabilities`), hashes it with SHA-256 (`state_hash()`), and returns a `ButtonFrame` (cached up to 256 frames).
6. `SlotFrameCache::should_push` deduplicates outgoing frames per slot. When a frame changes, native title text is cleared (`set_title("")`) and `set_image(data_uri)` is pushed to the deck.

### Real-Time GraphQL WebSocket, Local BRB Tick & REST Fallback

- **Dynamic Topic Multiplexing (`RealtimeHandle`):** As buttons appear/disappear (`will_appear` / `will_disappear` / `SlotUpdated`), `PluginRuntime::sync_realtime_topics` computes the union of required `RealtimeTopic`s and sends `subscribe` / `complete` frames on the live socket without unnecessary reconnects.
- **Initial Hydration:** Upon `RealtimeEvent::Connected`, visible live-subscribed buttons perform one REST hydration pass (including `GET /v1/channels/overlays/brb/state` for exact `ends_at`), then rely on WebSocket pushes.
- **Zero-Network Local BRB Countdown:** While a BRB timer is active in `LiveStateCache`, a lightweight 1-second loop in `main.rs` recalculates `ends_at - Utc::now()` locally (`sync_instance_from_live`) and pushes a frame only when the `MM:SS` text changes.
- **Smart Background REST Polling:** Runs every `poll_interval_ms` (default `3500 ms`). Buttons whose topics are actively covered by healthy GraphQL WS subscriptions skip redundant REST calls (while still recalculating local timers such as stream uptime). If WebSocket real-time transport is temporarily unavailable or blocked by a network/proxy (`FallbackPolling`), polling seamlessly handles all slots.
- **Live Studio Edits:** `twir-deck-server` broadcasts `ServerNotification`:
  - `SlotUpdated { slot_id, config }` → updates realtime topics, calls `instance.set_settings`, and forces an immediate keycap redraw.
  - `AuthChanged` / `ConfigChanged` → clears `LiveStateCache`, reconnects `RealtimeHandle`, and refreshes all visible keys.

## Cross-Deck `ButtonSlot` Contract

Hardware adapters interact strictly through domain types in `crates/twir-deck-core/src/slot.rs`:

- `SlotId = String` — opaque slot identifier (OpenAction `instance_id`, Virtual Deck slot ID, or HID key index).
- `SlotCapabilities { pixel_size, supports_dial, image_format }` — button resolution (e.g. `144` for OpenAction/Elgato, `105` for Direct HID Fifine D6), encoder support, and frame format (`ImageFormat::Png` or `ImageFormat::JpegRotated180`).
- `SlotEvent` — normalized input events (`KeyDown`, `KeyUp`, `ShortPress`, `LongPress`, `DialRotate`, `DialPress`).
- `ButtonFrame` — rendered frame containing raw `bytes` (for Direct HID) and `data_uri` (`data:image/png;base64,...` for OpenAction/Web).

Adding a new hardware backend (such as a future `crates/twir-deck-hid` crate) only requires subscribing to `ConfigStore` / `ServerNotification` / `RealtimeHandle`, forwarding input events into `ActionEngine::handle_event`, and pushing `ButtonFrame.bytes` to the device.

## Rendering & Caching

`ButtonRenderer` (`crates/twir-deck-render/src/lib.rs`) loads system fonts once at startup via `fontdb::Database` and maintains a thread-safe 256-entry frame cache (`HashMap<[u8; 32], ButtonFrame>`):

1. `templates::build_svg` resolves the state palette + `visual.states[state]` overrides, sanitizes CSS colors (`sanitize_color`), interpolates `{{key}}` placeholders, and XML-escapes dynamic text (`xml_escape`).
2. `resvg::usvg::Tree::from_str` + `resvg::render` rasterize into a `tiny_skia::Pixmap` (`32..=512` px).
3. Premultiplied RGBA pixels are un-premultiplied before encoding as PNG or 180°-rotated RGB JPEG (`image::imageops::rotate180`).

## Security & Error Handling

- `unsafe_code = "forbid"` workspace-wide in root `Cargo.toml`.
- `CoreError` (`thiserror` in `twir-deck-core`) distinguishes `NotAuthenticated`, `OAuth { code, description }`, `Api { status, message }`, `Config`, `Http`, `Io`, `Json`, and `InvalidUrl`.
- `twir-deck-server` maps `CoreError` to HTTP status codes (`401`, `400`, upstream API status, or `500`) with `{ "error": "..." }` JSON bodies.
- OAuth secrets in `tokens.json` are never exposed in `AuthStatus`, local HTTP responses, Property Inspector messages, or logs.
- `tracing_subscriber` writes strictly to `stderr` (`RUST_LOG`, default `info`).
