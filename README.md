# Twir Stream Deck (`twir-streamdeck`)

Official, deeply customizable cross-deck Stream Deck plugin for **Twir** written in Rust (edition 2024).

Works natively with **OpenDeck** (including **Fifine AmpliGame D6**), **Elgato Stream Deck**, and **StreamDock** via the OpenAction `.sdPlugin` protocol, and ships with an embedded **Rich Web Configurator** and **Virtual Web Deck** — zero Python or Node.js runtime required.

## Workspace Architecture

| Crate | Purpose |
|---|---|
| `crates/twir-deck-core` | Hardware-independent core: OAuth 2.1 + PKCE (`S256`) loopback client with single-flight refresh mutex & atomic token storage, typed Twir REST client (`twir.app/api` + configurable `api_base_url` + `X-Channel-ID`), `ButtonSlot` abstraction, `ActionEngine`, `SlotFrameCache`, `PressDetector`. |
| `crates/twir-deck-render` | Pure-Rust SVG → PNG / 180°-rotated JPEG button renderer (`resvg` + `tiny-skia` + `image`) with `IconLabel`, `Toggle`, `Counter`, `Progress`, and `CustomSvg` templates, `{{placeholder}}` interpolation, per-state theming (`idle`/`active`/`offline`/`loading`/`error`), and content-hash caching. |
| `crates/twir-deck-server` | Embedded local Axum HTTP server (`127.0.0.1`) serving the Rich Web Configurator SPA, live SVG→PNG preview endpoint, OAuth login flow, Twir resource discovery, and Virtual Web Deck. |
| `crates/twir-deck-openaction` | Native OpenAction `.sdPlugin` binary (`twir-streamdeck-plugin`) + static icon generator (`twir-render-icons`). All actions declare `SupportedInMultiActions: true`. |

## Quick Start

```bash
# Run unit tests & lints
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Build & install into OpenDeck (~/.config/opendeck/plugins/app.twir.streamdeck.sdPlugin)
./scripts/install-opendeck.sh

# Or launch standalone Web Configurator & Virtual Deck without OpenDeck
cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio
```

See [docs/DESIGN.md](docs/DESIGN.md) for the full architecture and contribution roadmap.
