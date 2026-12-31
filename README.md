English | [Русский (Быстрый старт)](docs/ru/getting-started.md)

# Twir Stream Deck

Control your **[Twir](https://twir.app)** overlays, alerts, TTS, Song Requests, giveaways, stream presets, counters, and live channel stats right from your Stream Deck — with real-time keycap updates, a built-in visual **Web Configurator Studio**, and zero extra runtimes (no Python or Node.js required).

## Supported Hardware & Software

Works out of the box with both **Elgato Stream Deck** and **[OpenDeck](https://github.com/nekename/OpenDeck)** on **Windows**, **macOS (Apple Silicon & Intel)**, and **Linux**:

- **Elgato Stream Deck** (Mini, MK.2, XL, Neo, Stream Deck+, Pedal)
- **Fifine AmpliGame D6** (via OpenDeck)
- **Loupedeck** & **Razer Stream Controller** (via OpenDeck)
- **Ajazz / Mirabox / StreamDock** and any OpenDeck-compatible controller
- **Virtual Web Deck** in your browser (test and trigger buttons even without physical hardware)

## Quick 3-Step Install (No Coding Needed)

1. **Download the latest release** from [GitHub Releases](https://github.com/twirapp/streamdeck/releases/latest):
   - **Elgato Stream Deck (Windows / macOS):** download `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin` and **double-click** it to install.
   - **OpenDeck (Linux / Windows / macOS):** download `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`, open OpenDeck → **Plugins** → **Install from File** (or extract `app.twir.streamdeck.sdPlugin/` into your OpenDeck `plugins` folder) and restart OpenDeck.
2. **Drag any Twir button onto your deck** from the **Twir** category in Stream Deck or OpenDeck.
3. **Click _Open Twir Studio Configurator_** in the right-hand panel, hit **Sign in with Twir**, and customize your buttons with live previews in your browser (`http://127.0.0.1:38417`).

> Need step-by-step instructions (including **Fifine AmpliGame D6** setup on Linux, macOS Gatekeeper / Windows SmartScreen, and troubleshooting)? Read the **[Getting Started Guide](docs/getting-started.md)**.
> Want ready-to-use layouts and copy-paste button settings? Jump straight to the **[Examples & Recipes Cookbook](docs/examples.md)**.

## 13 Built-In Actions

All actions support **Multi-Actions** (combine Twir actions with OBS scene switches on a single button) and render crisp live icons, counters, countdowns, and progress bars directly onto your keys.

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

## Highlights

- **Real-Time Sync (`graphql-transport-ws`):** Instant live button updates over Twir's GraphQL WebSocket with automatic REST polling fallback for older Twir instances.
- **Visual Customization:** 5 built-in SVG templates (`icon_label`, `toggle`, `counter`, `progress`, `custom_svg`), 21 crisp vector icons, `{{placeholder}}` live variables, and per-state colors (`idle`, `active`, `offline`, `loading`, `error`).
- **Secure OAuth 2.1 + PKCE (`S256`):** One-click browser sign-in with automatic client registration, safe refresh-token rotation, and private local storage (`0600`).
- **Multi-Channel & Self-Hosted Ready:** Manage your own channel or channels you moderate (`X-Channel-ID`), or point the plugin at a self-hosted Twir server.

## Documentation

| Guide                                                          | Contents                                                                                      |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| [Getting Started](docs/getting-started.md)                     | Release install (Elgato & OpenDeck), Fifine D6 setup, OAuth login, `--studio`, troubleshooting |
| [Examples & Recipes Cookbook](docs/examples.md)                | 6-key & 15-key deck layouts plus copy-paste settings for every streamer action                |
| [Actions & Visual Templates](docs/actions.md)                  | Complete reference for all 13 actions, 5 SVG templates, 21 icons, states, and `{{vars}}`      |
| [Configuration & OAuth](docs/configuration.md)                 | `config.json`, `tokens.json`, environment variables, OAuth 2.1 + PKCE, and self-hosted Twir   |
| [Architecture](docs/architecture.md)                           | Workspace crates, event flow, cross-deck `ButtonSlot`, GraphQL WS realtime, and SVG renderer  |
| [API & Protocols](docs/api.md)                                 | Local Studio HTTP API, Property Inspector commands, Twir REST endpoints, and GraphQL WS       |
| [Roadmap & Backlog](docs/backlog.md)                           | Completed milestones and upcoming enhancements                                                |
| [Русский быстрый старт](docs/ru/getting-started.md)            | Краткая инструкция по установке и запуску на русском языке                                    |

## Building from Source (Developers)

Most users should download a pre-built release above. To build locally instead, install [Rust](https://www.rust-lang.org/tools/install) (edition 2024, latest stable):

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

See [docs/getting-started.md](docs/getting-started.md#option-b-building-from-source-developers) and [AGENTS.md](AGENTS.md) for developer commands, crate boundaries, and contribution guidelines.
