**English** | [Русский](ru/examples.md)

# Examples & Recipes Cookbook

Ready-to-use Stream Deck layouts and copy-paste button recipes for **Twir Stream Deck Studio** (`http://127.0.0.1:38417`). Every field name, template, icon, and `{{placeholder}}` below matches the exact controls inside Studio.

> **First time here?** Follow the [Getting Started Guide](getting-started.md) to install the plugin and sign in with Twir, then come back here to build your deck in minutes.

---

## Recommended Deck Layouts

### 6-Key Minimalist Layout (Stream Deck Mini / Compact Page)

Ideal when you only have 6 keys and want the highest-impact live controls at your fingertips:

```text
+-----------------+-----------------+-----------------+
|  1. Viewers     |  2. BRB (5m)    |  3. TTS Mute    |
|  [Counter]      |  [Icon+Label]   |  [Toggle Pill]  |
|  Live KPI       |  Tap/Hold Stop  |  Hold: AutoRead |
+-----------------+-----------------+-----------------+
|  4. Songs       |  5. Alerts      |  6. End Credits |
|  [Icon+Label]   |  [Toggle Pill]  |  [Icon+Label]   |
|  Play / Hold:>> |  Mute / Hold:Tst|  Roll Overlay   |
+-----------------+-----------------+-----------------+
```

### 15-Key Streamer Layout (Fifine AmpliGame D6 / Stream Deck MK.2)

A complete broadcast cockpit covering live stats, overlays, music, alerts, engagement, and panic buttons:

```text
+---------------+---------------+---------------+---------------+---------------+
|  1. Viewers   |  2. Uptime    |  3. Just Chat |  4. Gaming    |  5. BRB (5m)  |
|  [Counter]    |  [Counter]    |  [StreamInfo] |  [StreamInfo] |  [Icon+Label] |
+---------------+---------------+---------------+---------------+---------------+
|  6. Songs     |  7. Vol +10   |  8. Vol -10   |  9. TTS Mute  | 10. Alerts    |
|  Play/Hold:>> |  [Progress]   |  [Progress]   |  [Toggle]     | Mute/Hold:Tst |
+---------------+---------------+---------------+---------------+---------------+
| 11. Deaths +1 | 12. Goal +$5  | 13. Giveaway  | 14. DudesSafe | 15. Credits   |
| Hold: Reset 0 | [ProgressBar] | Hold: Winner  | Panic Shield  | Roll Overlay  |
+---------------+---------------+---------------+---------------+---------------+
```

> **Pro tip (Multi-Actions):** Every Twir action sets `SupportedInMultiActions: true`. In OpenDeck or Elgato Stream Deck, you can build a single **Multi-Action** button that switches OBS to your "Be Right Back" scene **and** starts the Twir **BRB Timer** at the exact same time!

---

## Step-by-Step Button Recipes

To apply any recipe below:
1. Drag the matching action from the **Twir** category onto your deck.
2. Click **Open Twir Studio Configurator** in the Property Inspector.
3. Copy the settings into the **Button Configurator** and click **Save & Push to Deck**.

---

### 1. Live Viewers & Uptime Monitor

**Goal:** Glance at your live viewer count and stream uptime (or dedicate a second key to followers, chat messages, subs, or emotes) with real-time WebSocket updates.

- **Action Type:** `Live Stats KPI` (`dashboard_stats`)
- **Action Settings:**
  - **Metric:** `viewers` *(or duplicate this button with `uptime`, `followers`, `messages`, `subs`, or `emotes`)*
- **Visual Settings:**
  - **Visual Template:** `Big Counter` (`counter`)
  - **Icon:** `chart`
  - **Label:** `Viewers`
  - **Subtitle:** `{{stats.uptime}}`
  - **Corner Badge:** `{{stats.live}}`
- **Colors (optional):**
  - `idle`: Accent `#7C6CFF`, Background `#181B24`
  - `active` *(automatically used while live)*: Accent `#2EE59D`, Background `#142620`
- **What happens:**
  - **Passive:** Updates automatically in real time (numbers ≥ 10,000 format cleanly as `12.4K`, `1.2M`).
  - **Short press / Long press:** Forces an immediate stats refresh from Twir.

---

### 2. 5-Minute BRB Button with Live `MM:SS` Countdown

**Goal:** Start your Twir "Be Right Back" overlay in one tap and watch the exact `MM:SS` countdown tick directly on the keycap — turning warm amber while active and counting `+MM:SS` if you run late.

- **Action Type:** `BRB Timer (Start / Stop)` (`brb`)
- **Action Settings:**
  - **Minutes:** `5`
  - **Overlay Text:** `AFK FOR`
- **Visual Settings:**
  - **Visual Template:** `Icon + Label` (`icon_label`) *(or `Progress Bar` if you want a draining timer bar!)*
  - **Icon:** `clock`
  - **Label:** `BRB {{brb.status}}`
  - **Subtitle:** `Hold: Stop`
  - **Corner Badge:** `{{brb.minutes}}m`
- **Colors (Active state tab):**
  - `active`: Accent `#F5B841`, Background `#332612` *(built into the default preset, which also switches the active label to `{{brb.remaining}}`)*
- **What happens:**
  - **Short press:** Starts the 5-minute BRB overlay if idle, or stops it if already running.
  - **Long press:** Force-stops the BRB overlay (great when you return early).
  - **Live tick:** Counts down every second locally (`04:59`, `04:58`, …) with zero extra network requests.

---

### 3. Instant TTS Mute & Chat Auto-Read Panic Button

**Goal:** Silence Text-to-Speech instantly if chat sends something chaotic, and toggle automatic reading of all chat messages with a long press — or turn a dial for smooth volume control.

- **Action Type:** `TTS Control` (`tts_control`)
- **Action Settings:**
  - **Short Press Mode:** `toggle_enabled`
  - **Volume Step:** `10`
  - *(Default preset sets Long Press to `toggle_auto_read`)*
- **Visual Settings:**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `mic`
  - **Label:** `TTS`
  - **Subtitle:** `{{tts.auto_read}}`
  - **Corner Badge:** `{{tts.volume}}%`
- **Colors (optional):**
  - `idle` *(TTS muted)*: Accent `#FF5C72`, Background `#2A151A`
  - `active` *(TTS enabled)*: Accent `#2EE59D`, Background `#142822`
- **What happens:**
  - **Short press:** Toggles TTS **ON / OFF** immediately.
  - **Long press:** Toggles **Auto-Read Chat Messages** (`AUTO ON` / `AUTO OFF`).
  - **Dial / Encoder (Stream Deck+ / Loupedeck):** Rotate to raise/lower TTS volume by `±10%`; press dial to toggle TTS ON/OFF.

---

### 4. One-Click "Just Chatting" & "Gaming" Stream Presets

**Goal:** Switch your stream title and game/category in a single tap — and see which preset is currently live because the active preset lights up green automatically.

Create **two buttons** side by side:

#### Button A — Just Chatting
- **Action Type:** `Stream Info Preset` (`stream_info_preset`)
- **Action Settings:**
  - **Platform:** `Twitch` *(also supports `Kick` and `VK Video Live`)*
  - **Category ID:** `509658` *(Twitch's official ID for Just Chatting)*
  - **Stream Title:** `Cozy Catch-Up & Q&A | !socials`
  - **Category Display Name:** `Just Chatting`
- **Visual Settings:**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `tag`
  - **Label:** `Just Chat`
  - **Subtitle:** `{{stream.category}}`
  - **Corner Badge:** `{{stream.status}}`

#### Button B — Gaming Preset
- **Action Type:** `Stream Info Preset` (`stream_info_preset`)
- **Action Settings:**
  - **Platform:** `Twitch`
  - **Category ID:** `32982` *(example: Grand Theft Auto V — replace with your game's category ID, or leave blank to change title only)*
  - **Stream Title:** `Ranked Grind! | !commands`
  - **Category Display Name:** `GTA V`
- **Visual Settings:**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `bolt`
  - **Label:** `Gaming`
  - **Subtitle:** `{{stream.category}}`
  - **Corner Badge:** `{{stream.status}}`

- **What happens:**
  - **Short press:** Calls Twir to update your stream title and/or category (`PATCH /v1/channels/stream-info`).
  - **Live indicator:** Turns `Active` (green border + `ACTIVE` badge) whenever your channel's current title and category match the preset.

---

### 5. Death / Win Counter with Long-Press Reset

**Goal:** Track boss deaths, wins, or stream memes with a giant readable number on your keycap and reset it to `0` at the start of a new game.

- **Prerequisite:** Create a numeric custom variable (e.g. `deaths` with initial value `0`) in your Twir dashboard under **Variables**.
- **Action Type:** `Variable Counter / Script` (`variable`)
- **Action Settings:**
  - **Mode:** `increment`
  - **Variable:** Pick `deaths` from the auto-populated dropdown
  - **Step:** `1`
- **Visual Settings:**
  - **Visual Template:** `Big Counter` (`counter`)
  - **Icon:** `hash`
  - **Label:** `{{var.name}}` *(or type `Deaths`)*
  - **Subtitle:** `Hold: Reset`
  - **Corner Badge:** `+1`
- **Colors (optional):**
  - `active`: Accent `#FF5C72`, Background `#2C161D`
- **What happens:**
  - **Short press:** Adds `+1` to the Twir variable and immediately updates your chat command/overlay and keycap number.
  - **Long press:** Resets the variable back to `0` (enabled by default in the preset).
  - **Dial / Encoder:** Rotate clockwise/counter-clockwise to increment/decrement by `±step`.

---

### 6. Song Requests: Now Playing + Skip + Volume

**Goal:** Control viewer Song Requests without alt-tabbing — see the current track, pause/resume, skip bad tracks with a long press, and optionally pair with dedicated Volume buttons or an encoder dial.

- **Action Type:** `Song Requests` (`song_requests`)
- **Action Settings:**
  - **Mode:** `play_pause` *(the default preset also binds Long Press to `skip`)*
  - **Volume Step:** `10`
- **Visual Settings:**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `play_pause`
  - **Label:** `Songs`
  - **Subtitle:** `{{song.title}}`
  - **Corner Badge:** `{{song.volume}}%`
- **Optional companion keys:**
  - **Skip / Queue key:** Mode `skip`, Icon `skip`, Label `Skip`, Subtitle `Queue: {{song.queue}}`
  - **Volume Up / Down keys:** Mode `volume_up` or `volume_down`, Visual Template `Progress Bar` (`progress`), Icon `volume_up` / `volume_down`, Label `SR Vol`
  - **Clear Queue panic key:** Mode `clear_queue`, Icon `trash`, Label `Clear SR`, Accent `#FF5C72`
- **What happens:**
  - **Short press:** Plays or pauses Song Requests.
  - **Long press:** Skips the current track immediately.
  - **Dial / Encoder:** Rotate to change volume by `±10%`; press dial to Play/Pause.

---

### 7. Donation Goal Progress Bar

**Goal:** Watch your active Twir Donation Goal fill up live on your Stream Deck, and manually add offline/cash contributions (`+5`) or correct mistakes (`-5`) right from the button.

- **Action Type:** `Donation Goal` (`donation_goal`)
- **Action Settings:**
  - **Step Amount:** `5` *(supports decimals too, e.g. `2.50`)*
  - **Long Press Subtracts:** `Yes (-step)`
- **Visual Settings:**
  - **Visual Template:** `Progress Bar` (`progress`)
  - **Icon:** `target`
  - **Label:** `{{goal.title}}`
  - **Subtitle:** `{{goal.percent}}`
  - **Corner Badge:** `{{goal.percent}}`
- **Colors (optional):**
  - `idle`: Accent `#7C6CFF`, Background `#181B24`
  - `active` *(automatically triggers at 100% funded!)*: Accent `#2EE59D`, Background `#122B22`
- **What happens:**
  - **Passive:** Displays `current/target` above a live progress bar, updated instantly via WebSocket.
  - **Short press:** Adds `+5` to the active donation goal.
  - **Long press:** Subtracts `-5` from the active donation goal.
  - **Dial / Encoder:** Rotate to add/subtract `±step` per tick; press dial to add `+step`.

---

### 8. Giveaway Start / Stop & Pick Winner

**Goal:** Launch a chat giveaway, watch participants join in real time on the big counter, stop entries, and draw a winner with a single long press.

- **Action Type:** `Giveaway` (`giveaway`)
- **Action Settings:**
  - **Giveaway:** Leave on `Latest channel giveaway` (or select a specific giveaway from the dropdown)
  - **Mode:** `Start / Stop (Hold: Pick Winner)` (`toggle_start_stop`)
- **Visual Settings:**
  - **Visual Template:** `Big Counter` (`counter`)
  - **Icon:** `gift`
  - **Label:** `{{giveaway.name}}`
  - **Subtitle:** `{{giveaway.status}}`
  - **Corner Badge:** `GW`
- **Colors (optional):**
  - `active` *(giveaway open)*: Accent `#2EE59D`, Background `#172B24`
- **What happens:**
  - **Passive:** Displays the live participant count (`{{giveaway.participants}}`) as viewers enter in chat.
  - **Short press:** Starts the giveaway if stopped, or stops entries if currently active.
  - **Long press:** Draws a winner (`choose-winners`) and displays the winner's name right on the keycap (`{{giveaway.winner}}`).

---

### 9. End Credits Roll & Alert Box Mute / Test

#### 9A. End Credits Roll
**Goal:** Trigger your Twir End Credits overlay smoothly while saying goodbye to chat.

- **Action Type:** `End Credits Roll` (`end_credits`)
- **Action Settings:** *(no extra settings needed)*
- **Visual Settings:**
  - **Visual Template:** `Icon + Label` (`icon_label`)
  - **Icon:** `film`
  - **Label:** `End Credits`
  - **Subtitle:** `{{credits.status}}`
  - **Corner Badge:** `ROLL`
- **What happens:**
  - **Short press / Long press:** Triggers `POST /v1/channels/overlays/end-credits/roll` and highlights the button with `ROLLING`. *(Shows `DISABLED` if End Credits are turned off in Twir.)*

#### 9B. Alert Box Mute / Live Test
**Goal:** Mute all on-screen alerts during a serious moment or cutscene, and fire a live test alert to verify OBS audio/video before going live.

- **Action Type:** `Alert Box` (`alert_box`)
- **Action Settings:**
  - **Alert Box:** Pick your main alert box (e.g. `Main Alerts`) from the dropdown
  - **Mode:** `Toggle Enabled / Muted` (`toggle_enabled`)
  - **Preview Event Type:** `FOLLOW` *(or `DONATE`, `RAIDED`, `SUBSCRIBE`)*
- **Visual Settings:**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `bell`
  - **Label:** `{{alertbox.name}}`
  - **Subtitle:** `{{alertbox.status}}`
  - **Corner Badge:** `ALERTS`
- **What happens:**
  - **Short press:** Toggles the Alert Box between `LIVE` and `MUTED`.
  - **Long press:** Sends a live test preview (`FOLLOW` or your chosen event type) straight to your OBS overlay!

---

### 10. Quick Toggle for Commands, Timers, Keywords & Events

**Goal:** Enable or disable any Twir Command (e.g. `!sr`), scheduled Timer (e.g. promo message), Keyword, or Event workflow with live ON/OFF feedback.

- **Action Type:** `Event / Command / Timer / Keyword Toggle` (`toggle_resource`)
- **Action Settings:**
  - **Resource Kind:** `command` *(or `event`, `timer`, `keyword`)*
  - **Target ID:** Select the item from the auto-populated dropdown (e.g. `!sr` or `Discord Promo Timer`)
- **Visual Settings:**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `toggle`
  - **Label:** `{{target.name}}`
  - **Subtitle:** `{{target.state}}`
  - **Corner Badge:** `TWIR`
- **What happens:**
  - **Short press / Long press:** Toggles the chosen resource ON or OFF safely (preserving all existing Twir settings on that resource) and updates the toggle switch pill.

---

### 11. Dudes Overlay Emergency Safe Mode

**Goal:** Instantly switch Twir Dudes custom viewer sprites into Safe Mode if someone submits an unexpected sprite on stream.

- **Action Type:** `Dudes Safe Mode` (`dudes_safe_mode`)
- **Action Settings:** *(no extra settings needed)*
- **Visual Settings:**
  - **Visual Template:** `Toggle Pill` (`toggle`)
  - **Icon:** `shield`
  - **Label:** `Safe Mode`
  - **Subtitle:** `{{dudes.safe_mode}}`
  - **Corner Badge:** `DUDES`
- **Colors (Active state tab):**
  - `active` *(built into default preset)*: Accent `#FF5C72`, Background `#3D161E` — lights up red so you never forget Safe Mode is active!
- **What happens:**
  - **Short press / Long press:** Toggles Dudes Safe Mode between `SAFE ON` and `OFF`.

---

### 12. Power-User Custom Twir API Button (`value_json_path`)

**Goal:** Call any Twir REST API endpoint that doesn't have a dedicated button yet and display a live value from its JSON response right on the keycap.

#### Example: Fetch Current Viewer Count (or any REST field)
- **Action Type:** `Custom Twir REST API` (`custom_api`)
- **Action Settings:**
  - **Method:** `GET`
  - **Twir API Path:** `/v1/dashboard/stats`
  - **Extract Value JSON Path:** `$.stream_viewers` *(also supports JSON Pointer syntax like `/stream_viewers` or nested paths like `$.0.name`)*
  - **JSON Body:** *(leave empty for `GET`)*
- **Visual Settings:**
  - **Visual Template:** `Big Counter` (`counter`) *(or `Icon + Label`)*
  - **Icon:** `code`
  - **Label:** `API Check`
  - **Subtitle:** `{{custom.value}}`
  - **Corner Badge:** `REST`
- **What happens:**
  - **Short press / Long press:** Executes the authenticated Twir REST request (with automatic `Authorization: Bearer` and `X-Channel-ID`), extracts the scalar value from the JSON response using your path (falling back to `OK` if blank), and displays it in `{{custom.value}}` and `primary_value`.

> **Tip for `POST` / `PATCH` / `PUT`:** Put valid JSON in **JSON Body** (for example `{"enabled": true}`). Every request uses your signed-in OAuth session and active channel automatically.

---

## Going Further

- Want to customize all 5 visual templates, state colors, or write your own `custom_svg`? See **[Actions & Visual Templates](actions.md)**.
- Want to adjust the long-press duration (`long_press_ms`, default `550 ms`) or connect a self-hosted Twir server? See **[Configuration & OAuth](configuration.md)**.
