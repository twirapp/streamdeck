**English** | [Русский](README.ru.md)

# Twir Stream Deck

Control your **[Twir](https://twir.app)** overlays, alerts, TTS, Song Requests, giveaways, stream presets, counters, and live channel stats right from your Stream Deck — with live keycap updates, a built-in **Web Configurator Studio**, and zero extra runtimes (no Python or Node.js required).

## Quick Start (3 Steps — No Coding Needed)

1. **Download & install the latest release** from **[GitHub Releases](https://github.com/twirapp/streamdeck/releases/latest)**:
   - **Elgato Stream Deck (Windows / macOS):** download `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin` and **double-click** it to install.
   - **OpenDeck (Linux / Windows / macOS — Fifine AmpliGame D6, Loupedeck, StreamDock, Elgato):** download `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`, open OpenDeck → **Plugins** → **Install from File** (or extract `app.twir.streamdeck.sdPlugin/` into your `plugins` folder) and restart OpenDeck.
2. **Drag a Twir button & sign in:**
   - Drag any action from the **Twir** category onto your deck.
   - Click **Open Twir Studio Configurator** in the right-hand panel, then hit **Sign in with Twir** in your browser (`http://127.0.0.1:38417`).
3. **Add your first buttons:**
   - Customize labels, colors, icons, and templates with live keycap previews — or copy-paste ready-made layouts and button recipes in seconds.

**Start here:**
- **[Getting Started Guide](docs/getting-started.md)** — full install walkthrough, **Fifine AmpliGame D6** Linux setup (`udev`), macOS Gatekeeper / Windows SmartScreen, `--studio` Virtual Web Deck, and FAQ
- **[Examples & Recipes Cookbook](docs/examples.md)** — ready-to-use 6-key & 15-key layouts plus 12 copy-paste Studio recipes (Viewers, 5-min BRB countdown, TTS mute, Stream Presets, Death Counter, Song Requests, Donation Goal, Giveaways, Alerts, and more)

---

## Works With

- **Elgato Stream Deck** (Mini, MK.2, XL, Neo, Stream Deck+, Pedal) on Windows & macOS
- **Fifine AmpliGame D6**, **Loupedeck**, **Razer Stream Controller**, **Ajazz / Mirabox / StreamDock** via [OpenDeck](https://github.com/nekename/OpenDeck) on Linux, Windows & macOS
- **Virtual Web Deck** in your browser (design and trigger buttons even without physical hardware)

## What You Can Control

- **13 built-in Twir actions** — live KPIs, BRB `MM:SS` countdown, Song Requests, TTS mute/volume, one-click Stream Info presets, Donation Goal progress bar, End Credits roll, Alert Box mute/test, Giveaways, Command/Timer/Keyword/Event toggles, Variable counters/scripts, Dudes Safe Mode, and Custom REST API calls (all **Multi-Action** compatible).
- **Real-time sync & crisp visuals** — instant GraphQL WebSocket updates (with automatic REST polling fallback), 5 SVG templates, 21 vector icons, live `{{placeholders}}`, and per-state colors.
- **Secure & flexible** — one-click OAuth 2.1 + PKCE sign-in, private local storage (`0600`), moderator multi-channel switching (`X-Channel-ID`), and self-hosted Twir support.

<details>
<summary><strong>All 13 Built-In Actions (Full Reference Table)</strong></summary>

| Action                                     | What it does                                                                              | Dial / Encoder |
| ------------------------------------------ | ----------------------------------------------------------------------------------------- | -------------- |
| **Live Stats KPI**                         | Live viewers, stream uptime, followers, chat messages, subs, or emotes                    | —              |
| **BRB Timer**                              | Start/stop your Be Right Back overlay with a live `MM:SS` countdown on the button         | —              |
| **Song Requests**                          | Play/Pause, Skip, Play Next, Volume ±, Clear Queue, and Now Playing track display         | Volume + Play  |
| **TTS Control**                            | Mute/unmute TTS, toggle chat auto-read, and adjust TTS volume                             | Volume + Mute  |
| **Stream Info Preset**                     | Switch stream title & category/game in one press (lights up green when active)            | —              |
| **Donation Goal**                          | Live progress bar; tap to add `+step`, hold to subtract `-step`, or turn a dial           | Adjust ±step   |
| **End Credits Roll**                       | Trigger your Twir End Credits overlay at the end of stream                                | —              |
| **Alert Box**                              | Mute/unmute an Alert Box or fire a live test alert preview to your overlay                | —              |
| **Giveaway**                               | Start/stop a giveaway with a live participant counter; hold to pick a winner              | —              |
| **Event / Command / Timer / Keyword Toggle** | Enable or disable any Twir Event, Command, Timer, or Keyword with live ON/OFF sync      | —              |
| **Variable Counter / Script**              | Increment/decrement counters (deaths, wins), set values, or evaluate JS scripts           | Adjust ±step   |
| **Dudes Safe Mode**                        | One-press emergency Safe Mode toggle for Twir Dudes custom sprites                        | —              |
| **Custom Twir REST Action**                | Call any Twir REST API endpoint and extract a value onto the button via JSON path         | —              |

</details>

---

## More Documentation & Developers

| Guide                                                      | Contents                                                                                      |
| ---------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| [Getting Started](docs/getting-started.md)                 | Release install (Elgato & OpenDeck), Fifine D6 setup, OAuth login, `--studio`, troubleshooting |
| [Examples & Recipes Cookbook](docs/examples.md)            | 6-key & 15-key deck layouts plus 12 copy-paste Studio recipes                                 |
| [Actions & Visual Templates](docs/actions.md)              | Complete reference for all 13 actions, 5 SVG templates, 21 icons, states, and `{{vars}}`      |
| [Configuration & OAuth](docs/configuration.md)             | `config.json`, `tokens.json`, environment variables, OAuth 2.1 + PKCE, and self-hosted Twir   |
| [Architecture](docs/architecture.md)                       | Workspace crates, event flow, cross-deck `ButtonSlot`, GraphQL WS realtime, and SVG renderer  |
| [API & Protocols](docs/api.md)                             | Local Studio HTTP API, Property Inspector commands, Twir REST endpoints, and GraphQL WS       |
| [Roadmap & Backlog](docs/backlog.md)                       | Completed milestones and planned enhancements                                                 |
| [Документация на русском](README.ru.md)                    | Полная русская версия README и всех руководств (`docs/ru/`)                                   |

<details>
<summary><strong>Building from Source & Developer Info</strong></summary>

Most users should download a pre-built release above. To build locally instead, install [Rust](https://www.rust-lang.org/tools/install) (edition 2024, latest stable):

- **Stack:** Rust Cargo workspace (`twir-deck-core`, `twir-deck-render`, `twir-deck-server`, `twir-deck-openaction`), `openaction`, `axum`, `reqwest` (`rustls`), `tokio-tungstenite`, `resvg` + `tiny-skia`. Zero external runtimes.

```bash
git clone https://github.com/twirapp/streamdeck.git twir-streamdeck
cd twir-streamdeck
cargo test --workspace
./scripts/install-opendeck.sh
```

To test the Web Configurator Studio and Virtual Web Deck without physical hardware:

```bash
cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio
```

See [docs/getting-started.md](docs/getting-started.md#option-b-building-from-source-developers), [docs/architecture.md](docs/architecture.md), and [AGENTS.md](AGENTS.md) for developer commands, crate boundaries, and contribution guidelines.

</details>
