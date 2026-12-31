**English** | [Русский](ru/backlog.md)

# Roadmap & Technical Backlog

Completed milestones and planned follow-up improvements for **Twir Stream Deck**.

## Shipped

### `v0.2.0` — Real-Time GraphQL Subscriptions & Expanded Action Suite
- **Real-time GraphQL WebSocket (`graphql-transport-ws`):** Connected `/api/query` with OAuth `Bearer` + `X-Channel-ID`, dynamic topic multiplexing, `ping`/`pong`, single-flight token rotation, and automatic REST polling fallback when WebSocket transport is temporarily unavailable or blocked by a network/proxy.
- **Live BRB Countdown:** Integrated `GET /v1/channels/overlays/brb/state`, `overlaysBeRightBackStart` / `overlaysBeRightBackStop`, and a zero-network 1-second local `MM:SS` ticker.
- **Expanded 13-Action Suite:** Added `TTS Control`, `Stream Info Preset`, `Donation Goal`, `End Credits Roll`, `Alert Box`, `Giveaway`, `Keyword` support in `Resource Toggle`, and `Uptime` in `Live Stats`.
- **Cross-Platform CI & Release Packaging:** Added GitHub Actions CI (`ci.yml`) and cross-platform Release packaging (`release.yml`) building native Linux (`x86_64`), Windows (`x86_64`), and universal macOS (`arm64` + `x86_64`) `.sdPlugin.zip` and `.streamDeckPlugin` bundles with `SHA256SUMS.txt`.

## Phase 1: Twir API Extensions

- **TTS Skip REST Endpoint:** Once `POST /v1/channels/overlays/tts/skip` lands in Twir, add a `Skip` mode directly to `TtsControl`.
- **Category Search Autocomplete in Studio:** Add live game/category lookup for `Stream Info Preset` once an OAuth REST search endpoint is exposed.
- **Now Playing Album Art:** Optional cached fetch of `imageUrl` from `nowPlayingCurrentTrack` as a button background on `Song Requests`.

## Phase 2: UX, Customization & Hardening

- **OS Keyring Token Storage:** Optional `TokenStorage` backend using Secret Service (Linux) / Keychain (macOS) / Credential Manager (Windows) with fallback to `AtomicFileTokenStorage` (`0600`).
- **Profile Export / Import:** Export and import button layouts (`slots` + themes) as JSON files right inside Web Configurator Studio so streamers can share presets.
- **Studio UI Localization (EN / RU):** Language switcher inside Web Configurator Studio and Property Inspector.
- **Extended Press Detector:** Optional `DoublePress` trigger for actions that opt in without adding latency to default short presses.
- **`CustomSvg` Hardening:** Enforce a size cap on user-supplied SVG markup and reject external `<image href="http...">` references before rasterizing in `resvg`.

## Phase 3: Distribution & Additional Adapters

- **Linux ARM64 (`aarch64-unknown-linux-gnu`) Release Binary:** Add ARM64 Linux builds to the release matrix for Raspberry Pi / ARM Linux streamers.
- **Marketplace Publishing:** Submit to the **OpenAction Marketplace** (one-click install inside OpenDeck) and prepare for the **Elgato Marketplace** (including macOS notarization and Windows code signing).
- **Direct USB HID Adapter (`twir-deck-hid`, optional):** Native driver for Fifine AmpliGame D6 (`3142:0060`) and compatible Mirabox decks using the existing `ImageFormat::JpegRotated180` render target for users running without OpenDeck.
