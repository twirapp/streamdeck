**English** | [Русский](ru/getting-started.md)

# Getting Started

This guide walks you through installing **Twir Stream Deck**, signing in to your Twir account, and setting up your first buttons — no terminal or coding experience required.

> Already installed and want ready-made button setups? Jump to the **[Examples & Recipes Cookbook](examples.md)**.

---

## Option A: Install from GitHub Releases (Recommended)

Go to the **[Latest Release](https://github.com/twirapp/streamdeck/releases/latest)** page and download the file that matches your Stream Deck app:

- **Elgato Stream Deck (Windows / macOS):** download `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin`
- **OpenDeck (Linux / Windows / macOS):** download `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`

Both bundles are **universal** — they already include the native plugin executables for Windows, macOS (Apple Silicon & Intel), and Linux (`x86_64`). You do **not** need Rust, Python, or Node.js.

### Installing in Elgato Stream Deck (Windows & macOS)

1. Make sure **Elgato Stream Deck 6.0 or newer** is installed and running.
2. Double-click the downloaded `app.twir.streamdeck-vX.Y.Z.streamDeckPlugin` file.
3. Click **Install** when Elgato Stream Deck asks for confirmation.
4. Look in the right-hand actions list for the **Twir** category — all 13 actions are ready to drag onto your keys.

> **Manual install path (optional):** If double-clicking doesn't open Stream Deck, unzip the `.sdPlugin.zip` archive and move the `app.twir.streamdeck.sdPlugin` folder to:
> - **Windows:** `%APPDATA%\Elgato\StreamDeck\Plugins\`
> - **macOS:** `~/Library/Application Support/com.elgato.StreamDeck/Plugins/`
>
> Then fully quit and reopen Elgato Stream Deck.

### Installing in OpenDeck (Linux, Windows & macOS)

[OpenDeck](https://github.com/nekename/OpenDeck) lets you use Elgato Stream Deck, **Fifine AmpliGame D6**, Loupedeck, Ajazz, Mirabox, and StreamDock controllers across Linux, Windows, and macOS.

1. Open **OpenDeck** and go to **Plugins** → **Install from File**, then select `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip`.
   - *Manual alternative:* unzip `app.twir.streamdeck-vX.Y.Z.sdPlugin.zip` and copy the `app.twir.streamdeck.sdPlugin` folder into your OpenDeck plugins folder:
     - **Linux:** `~/.config/opendeck/plugins/`
     - **macOS:** `~/Library/Application Support/opendeck/plugins/`
     - **Windows:** `%APPDATA%\opendeck\plugins\`
2. Restart OpenDeck (or click **Reload Plugins**).
3. Expand the **Twir** category in the right sidebar and drag any action onto a key.

---

## Hardware Setup: Fifine AmpliGame D6 on Linux

The **Fifine AmpliGame D6** (including Rev. 2, USB ID `3142:0060`) works seamlessly with OpenDeck using the `opendeck-ampgd6` device plugin.

1. **Install the D6 device plugin in OpenDeck:**
   Install `st.lynx.plugins.opendeck-ampgd6.sdPlugin` from OpenDeck's plugin store or Releases.
2. **Verify your computer sees the deck:**
   ```bash
   lsusb | grep -i 3142:0060
   ```
3. **Add a udev rule** so OpenDeck can access the HID device without `root` privileges. Create `/etc/udev/rules.d/40-opendeck-ampgd6.rules`:
   ```bash
   sudo tee /etc/udev/rules.d/40-opendeck-ampgd6.rules >/dev/null <<'EOF'
   SUBSYSTEM=="hidraw", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", GROUP="plugdev", TAG+="uaccess"
   SUBSYSTEM=="usb", ATTRS{idVendor}=="3142", ATTRS{idProduct}=="0060", MODE="0660", GROUP="plugdev", TAG+="uaccess"
   EOF
   ```
4. **Reload udev rules** (and make sure your user is in `plugdev` if your distro uses it):
   ```bash
   sudo udevadm control --reload-rules && sudo udevadm trigger
   ```
   Unplug and plug your Fifine D6 back in, then restart OpenDeck.

---

## First-Time Sign-In & Web Configurator Studio

Once you drag any Twir action onto a key, its keycap will show **SIGN IN** until you link your Twir account.

1. Click the Twir button on your deck canvas in **OpenDeck** or **Elgato Stream Deck**.
2. In the Property Inspector panel, click **Open Twir Studio Configurator**.
   - Your browser opens the local Studio at **`http://127.0.0.1:38417`** (hosted locally on your machine — nothing leaves your PC except requests to Twir).
3. In the **Twir Connection** panel on the left:
   - Keep **API Base URL** as `https://twir.app` (unless you run a self-hosted Twir server).
   - Leave **OAuth Client ID** blank — the plugin automatically registers itself via OAuth 2.1.
   - Click **Sign in with Twir**.
4. Approve the permissions in the Twir browser tab that opens.
   - Within a couple of seconds, the top-right status pill turns green: **Connected as YourName**.
   - The second pill switches to **Realtime WS** (live push updates) or **REST Polling (fallback)** on older Twir servers.
5. *(Optional — Moderators / Multi-Channel)* Pick the channel you want to control under **Active Channel (X-Channel-ID)** and click **Save**.
6. Select any slot under **Deck Slots**, tweak its settings/colors/template with the live 144×144 keycap preview, and click **Save & Push to Deck**.

> **Tip:** Want quick text changes without opening the browser? Type directly into **Quick Button Label** in the Property Inspector panel.

---

## Standalone Studio Mode (`--studio`) — Test Without Hardware

Want to design your buttons or click them from a **Virtual Web Deck** in your browser without running OpenDeck or Elgato Stream Deck? Launch the plugin binary directly with `--studio`:

- **Linux:**
  ```bash
  ~/.config/opendeck/plugins/app.twir.streamdeck.sdPlugin/bin/twir-streamdeck-plugin-linux-x86_64 --studio
  ```
- **macOS:**
  ```bash
  "$HOME/Library/Application Support/opendeck/plugins/app.twir.streamdeck.sdPlugin/bin/twir-streamdeck-plugin-macos" --studio
  ```
- **Windows (PowerShell):**
  ```powershell
  & "$env:APPDATA\Elgato\StreamDeck\Plugins\app.twir.streamdeck.sdPlugin\bin\twir-streamdeck-plugin-windows-x86_64.exe" --studio
  ```

Open **`http://127.0.0.1:38417`** in your browser, click **+ Virtual Slot** to create buttons, and use **Virtual Web Deck** at the bottom of the page:
- **Left-click** a virtual keycap → triggers a **Short Press**.
- **Right-click** a virtual keycap → triggers a **Long Press**.

---

## Troubleshooting FAQ

### The browser didn't open when I clicked "Open Twir Studio Configurator"
Open **[http://127.0.0.1:38417](http://127.0.0.1:38417)** manually in any browser. If port `38417` was already taken by another app, the plugin automatically picks a free local port — check your host app's plugin log (or `stderr` output) for the line `Twir Stream Deck Studio server listening`.

### My buttons say `SIGN IN` or `OFFLINE`
1. Open Studio (`http://127.0.0.1:38417`) and check the top-right status pill.
2. If it says **Not signed in**, click **Sign in with Twir** and complete the browser prompt.
3. If you copied `tokens.json` from another computer and see `invalid_grant`, click **Sign out** (or delete `tokens.json`) and sign in fresh — Twir refresh tokens are single-use for security.

### Some buttons (`TTS Control`, `Donation Goal`, `End Credits`, `Alert Box`, `Stream Info`) show `OFFLINE`
Those endpoints and OAuth GraphQL WebSocket subscriptions require a Twir server that includes MR `!577`. On older self-hosted Twir instances, the plugin automatically falls back to **REST Polling** so supported actions (`Live Stats`, `BRB`, `Song Requests`, `Giveaway`, `Resource Toggle`, `Variable`, `Dudes Safe Mode`, `Custom API`) continue working smoothly.

### Linux: Fifine D6 isn't detected in OpenDeck
1. Confirm the device appears in `lsusb | grep -i 3142:0060`.
2. Double-check `/etc/udev/rules.d/40-opendeck-ampgd6.rules` and run `sudo udevadm control --reload-rules && sudo udevadm trigger`.
3. Unplug and reconnect the USB cable (avoid unpowered USB hubs if keys flicker).
4. Make sure the `opendeck-ampgd6` device plugin is installed in OpenDeck.

### macOS Gatekeeper blocks the binary ("cannot be opened because the developer cannot be verified")
Unsigned community binaries on macOS may trigger Gatekeeper on first run. Remove the quarantine attribute on the plugin folder once in Terminal:

```bash
# For Elgato Stream Deck:
xattr -dr com.apple.quarantine "$HOME/Library/Application Support/com.elgato.StreamDeck/Plugins/app.twir.streamdeck.sdPlugin"

# For OpenDeck:
xattr -dr com.apple.quarantine "$HOME/Library/Application Support/opendeck/plugins/app.twir.streamdeck.sdPlugin"
```

Then restart Elgato Stream Deck or OpenDeck.

### Windows SmartScreen shows "Windows protected your PC"
When running a new release for the first time, Windows SmartScreen may prompt because the binary isn't EV code-signed yet. Click **More info** → **Run anyway** (or right-click `twir-streamdeck-plugin-windows-x86_64.exe` → **Properties** → check **Unblock** → **OK**). You can always verify downloads against the `SHA256SUMS.txt` file attached to every GitHub Release.

### Buttons show empty boxes instead of text (Linux)
Install a standard system font with Latin/Cyrillic support (such as `DejaVu Sans`, `Noto Sans`, or `Inter`) via your package manager, or set `visual.font_family` in `config.json`.

### Need detailed logs for a bug report?
Start the plugin or OpenDeck with `RUST_LOG=debug`. Logs are written to `stderr` and never contain OAuth tokens.

---

## Option B: Building from Source (Developers)

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (edition 2024; latest stable toolchain recommended)
- System fonts (`DejaVu Sans`, `Inter`, or `Noto Sans` — loaded automatically via `fontdb`)

### Build, Test & Install Locally

```bash
git clone https://github.com/twirapp/streamdeck.git twir-streamdeck
cd twir-streamdeck

# Run all hermetic unit and HTTP tests
cargo test --workspace

# Build release binaries, regenerate static icons, and install into OpenDeck
./scripts/install-opendeck.sh
```

`install-opendeck.sh` detects Linux (`x86_64`) or macOS, builds `twir-streamdeck-plugin` and `twir-render-icons`, regenerates `plugin/icons/*.png`, and installs `app.twir.streamdeck.sdPlugin` into OpenDeck's plugins directory (override with `OPENDECK_PLUGINS_DIR=...` or `BUILD_PROFILE=debug`).

### Useful Developer Commands

| Command                                                                        | Purpose                                                            |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------ |
| `cargo test --workspace`                                                       | Run all unit and integration tests across all 4 crates             |
| `cargo clippy --workspace --all-targets -- -D warnings`                        | Strict lint check across all targets                               |
| `cargo fmt --all --check`                                                      | Verify `rustfmt` formatting                                        |
| `./scripts/install-opendeck.sh`                                                | Release build + static icon render + install into OpenDeck         |
| `BUILD_PROFILE=debug ./scripts/install-opendeck.sh`                            | Fast debug build and reinstall during local iteration              |
| `cargo run -p twir-deck-openaction --bin twir-render-icons -- plugin/icons`    | Regenerate static PNG icons in `plugin/icons/`                     |
| `cargo run -p twir-deck-openaction --bin twir-streamdeck-plugin -- --studio`   | Launch standalone Web Configurator & Virtual Deck without OpenDeck |
