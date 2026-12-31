**English** | [Русский](ru/actions.md)

# Actions & Visual Templates

All 13 actions are declared in [`plugin/manifest.json`](../plugin/manifest.json) under plugin UUID `app.twir.streamdeck` with two important flags:

- `"DisableAutomaticStates": true` — `twir-deck-render` renders the entire keycap image (native host titles are cleared so they never overlap the SVG typography).
- `"SupportedInMultiActions": true` — every action can be combined inside Elgato Stream Deck or OpenDeck Multi-Action sequences (for example, switching an OBS scene and starting your Twir BRB timer on a single button press).

> Looking for beginner copy-paste recipes? See the **[Examples & Recipes Cookbook](examples.md)**.

## Action Reference

| Action                                     | UUID                                   | Controllers      | Short Press                                               | Long Press (`long_press_ms`)                      | Encoder Rotate / Press                 |
| ------------------------------------------ | -------------------------------------- | ---------------- | --------------------------------------------------------- | ------------------------------------------------- | -------------------------------------- |
| **Live Stats KPI**                         | `app.twir.streamdeck.dashboard-stats`  | Keypad           | Force stats refresh                                       | Same                                              | —                                      |
| **BRB Timer**                              | `app.twir.streamdeck.brb`              | Keypad           | Toggle BRB Start / Stop (live `MM:SS` countdown)          | Force `brb_stop` (if `long_press_stops`)          | —                                      |
| **Song Requests**                          | `app.twir.streamdeck.song-requests`    | Keypad, Encoder  | Run selected `mode`                                       | `long_press_mode` (preset default: `skip`)        | Volume `±volume_step` / Play-Pause     |
| **TTS Control**                            | `app.twir.streamdeck.tts`              | Keypad, Encoder  | `toggle_enabled` / `toggle_auto_read` / `volume_up/down`  | `long_press_mode` (preset default: `toggle_auto_read`) | TTS volume `±volume_step` / Toggle |
| **Stream Info Preset**                     | `app.twir.streamdeck.stream-info`      | Keypad           | Apply title and/or category (`PATCH stream-info`)         | Same                                              | —                                      |
| **Donation Goal**                          | `app.twir.streamdeck.donation-goal`    | Keypad, Encoder  | Add `+step` to active goal                                | Subtract `-step` (if `long_press_subtracts`)      | `±step` per tick / Add `+step`         |
| **End Credits Roll**                       | `app.twir.streamdeck.end-credits`      | Keypad           | Trigger End Credits playback (`end-credits/roll`)         | Same                                              | —                                      |
| **Alert Box**                              | `app.twir.streamdeck.alert-box`        | Keypad           | Mute/unmute Alert Box or send live preview                | Live test preview (if `long_press_preview`)       | —                                      |
| **Giveaway**                               | `app.twir.streamdeck.giveaway`         | Keypad           | Start/stop giveaway (or pick winner)                      | Pick winner (`choose-winners`)                    | —                                      |
| **Event / Command / Timer / Keyword Toggle** | `app.twir.streamdeck.toggle`         | Keypad           | Toggle selected Event, Command, Timer, or Keyword         | Same                                              | —                                      |
| **Variable Counter / Script**              | `app.twir.streamdeck.variable`         | Keypad, Encoder  | `increment` / `decrement` / `set_value` / `evaluate_script` | Reset to `0` (if `long_press_reset: true`)      | `±step` per tick / Run `mode`          |
| **Dudes Safe Mode**                        | `app.twir.streamdeck.dudes-safe-mode`  | Keypad           | Toggle Safe Mode (ON / OFF)                               | Same                                              | —                                      |
| **Custom Twir REST Action**                | `app.twir.streamdeck.custom-api`       | Keypad           | Send custom authenticated Twir REST API request           | Same                                              | —                                      |

### `ActionConfig` Details (`crates/twir-deck-core/src/slot.rs`)

- **`dashboard_stats`** — `metric`: `viewers` | `uptime` | `followers` | `messages` | `subs` | `emotes`. Receives live updates via GraphQL subscription `dashboardStats` (falling back to `GET /v1/dashboard/stats`). Numbers `>= 10,000` are formatted compactly (`12.4K`, `1.2M`).
- **`brb`** — `minutes` (default `5`), `text` (preset default `"AFK FOR"`), `long_press_stops` (`true`). Hydrates via `GET /v1/channels/overlays/brb/state`, receives instant `overlaysBeRightBackStart` / `overlaysBeRightBackStop` pushes, and ticks the `MM:SS` countdown (or `+MM:SS` overtime) once per second locally with zero network I/O.
- **`song_requests`** — `mode`: `play_pause` | `skip` | `play_next` | `volume_up` | `volume_down` | `clear_queue` | `current_track`; `volume_step` (`10`); `long_press_mode` (`Option<SongRequestMode>`). Live updates arrive via `songRequestPlaybackState`, `songRequestQueueUpdated`, and `nowPlayingCurrentTrack`.
- **`tts_control`** — `mode`: `toggle_enabled` | `toggle_auto_read` | `volume_up` | `volume_down`; `volume_step` (`10`); `long_press_mode` (preset default `toggle_auto_read`). Backed by `GET`/`PATCH /v1/channels/overlays/tts` + `overlaysTTS` subscription.
- **`stream_info_preset`** — `platform`: `twitch` | `kick` | `vk_video_live`; `title`; `category_id`; `category_name`. Applies the preset via `PATCH /v1/channels/stream-info` and highlights `Active` whenever `dashboardStats` reports the same title/category.
- **`donation_goal`** — `step` (decimal amount string, default `"5"`), `long_press_subtracts` (`true`). Renders a live `TemplateKind::Progress` bar updated over `overlaysDonationGoal`.
- **`end_credits`** — no parameters; reads enabled status (`GET /v1/channels/overlays/end-credits`) and rolls credits (`POST /v1/channels/overlays/end-credits/roll`).
- **`alert_box`** — `alert_box_id`, `alert_box_name`, `mode`: `toggle_enabled` | `preview`, `event_type` (default `"FOLLOW"`), `long_press_preview` (`true`). Toggles via `PATCH /v1/alert-boxes/{id}` and triggers live test previews via `POST /v1/alert-boxes/{id}/preview` with `deliver_to_overlay: true`.
- **`giveaway`** — `giveaway_id` (blank = latest channel giveaway), `giveaway_name`, `mode`: `toggle_start_stop` | `choose_winner`, `long_press_choose_winner` (`true`). Displays a live participant counter from `GET /v1/giveaways/{id}/participants` and `giveawaysParticipants`.
- **`toggle_resource`** — `target_kind`: `event` | `command` | `timer` | `keyword`; `target_id` (UUID populated by Studio dropdowns); `target_name`. Uses safe read-modify-write for commands, timers, and keywords so all other Twir fields stay intact.
- **`variable`** — `mode`: `increment` | `decrement` | `set_value` | `evaluate_script`; `variable_id`; `variable_name`; `step` (`1`); `set_value`; `script` (JS code for `POST /v1/variables/evaluate`); `long_press_reset` (`bool`, preset default `true`).
- **`dudes_safe_mode`** — no parameters; reads `GET /v1/channels/overlays/dudes/policy` and toggles `safe_mode`.
- **`custom_api`** — `method` (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`), `path` (e.g. `/v1/events`), `body_json` (optional JSON body), `value_json_path` — extracts a scalar value from the JSON response using either JSON Pointer (`/data/viewers`) or dot notation (`$.data.items.0.title`).

## Visual Templates (`TemplateKind`)

Selected via `visual.template` (`crates/twir-deck-render/src/templates.rs`):

| Template     | Purpose                                                                                 |
| ------------ | --------------------------------------------------------------------------------------- |
| `icon_label` | Icon + label + optional subtitle + corner badge (general-purpose layout)                |
| `toggle`     | ON/OFF toggle pill with accent highlight, icon, label, and live status                  |
| `counter`    | Large numeric/short text readout (`primary_value`) + label, subtitle, and icon          |
| `progress`   | Horizontal progress bar (`runtime.progress` in `0.0..=1.0`) for goals, volume, timers   |
| `custom_svg` | Fully custom SVG markup (`visual.custom_svg`) with `{{placeholder}}` interpolation      |

## Button States & Default Palettes (`ButtonStateKind`)

Every button renders in one of 5 states. Any state can override `bg_color`, `bg_gradient_end`, `accent_color`, `text_color`, `border_color`, `icon`, `label`, and `subtitle` under `visual.states.<state>`:

| State     | When Active                                      | Background Gradient     | Accent / Border        |
| --------- | ------------------------------------------------ | ----------------------- | ---------------------- |
| `idle`    | Normal inactive state                            | `#181B24` → `#11131A`   | `#7C6CFF` / `#2B3142`  |
| `active`  | Enabled / playing / live stream / BRB running    | `#221C44` → `#14112B`   | `#2EE59D`              |
| `offline` | Not signed in or endpoint returned `404`         | `#17181C` → `#121316`   | `#5E6472` / `#272A33`  |
| `loading` | Operation in progress                            | `#1D2230` → `#141824`   | `#F5B841`              |
| `error`   | API or configuration error                       | `#32151A` → `#1F0D11`   | `#FF5C72`              |

## Placeholders (`{{placeholder}}`)

Interpolated inside `label`, `subtitle`, `badge`, and `custom_svg`. Unknown placeholders resolve to an empty string so raw `{{...}}` syntax never clutters small keycaps, and all values are XML-escaped (`xml_escape`).

| Placeholder                 | Action               | Example Values                 |
| --------------------------- | -------------------- | ------------------------------ |
| `{{brb.status}}`            | BRB Timer            | `OFF`, `04:30`, `+00:12`       |
| `{{brb.remaining}}`         | BRB Timer            | `04:30`, `5m`                  |
| `{{brb.minutes}}`           | BRB Timer            | `5`                            |
| `{{song.title}}`            | Song Requests        | `Lofi Beats`, `No track`       |
| `{{song.artist}}`           | Song Requests        | `FM-84`                        |
| `{{song.volume}}`           | Song Requests        | `65`                           |
| `{{song.status}}`           | Song Requests        | `PLAY`, `PAUSE`, `NOW`, `IDLE` |
| `{{song.queue}}`            | Song Requests        | `3`                            |
| `{{tts.status}}`            | TTS Control          | `ON`, `OFF`                    |
| `{{tts.auto_read}}`         | TTS Control          | `AUTO ON`, `AUTO OFF`          |
| `{{tts.volume}}`            | TTS Control          | `75`                           |
| `{{tts.voice}}`             | TTS Control          | `en-US`                        |
| `{{stream.title}}`          | Stream Info Preset   | Current stream title           |
| `{{stream.category}}`       | Stream Info Preset   | `Just Chatting`                |
| `{{stream.status}}`         | Stream Info Preset   | `ACTIVE`, `APPLY`, `APPLIED`   |
| `{{goal.title}}`            | Donation Goal        | `New Mic`                      |
| `{{goal.current}}`          | Donation Goal        | `65`                           |
| `{{goal.target}}`           | Donation Goal        | `100`                          |
| `{{goal.currency}}`         | Donation Goal        | `USD`                          |
| `{{goal.percent}}`          | Donation Goal        | `65%`                          |
| `{{credits.status}}`        | End Credits          | `READY`, `ROLLING`, `DISABLED` |
| `{{credits.title}}`         | End Credits          | Credits overlay title          |
| `{{alertbox.name}}`         | Alert Box            | `Main Alerts`                  |
| `{{alertbox.status}}`       | Alert Box            | `LIVE`, `MUTED`, `SENT FOLLOW` |
| `{{giveaway.name}}`         | Giveaway             | `!join`                        |
| `{{giveaway.status}}`       | Giveaway             | `ACTIVE`, `STOPPED`, `WINNER`  |
| `{{giveaway.participants}}` | Giveaway             | `42`                           |
| `{{giveaway.winner}}`       | Giveaway             | `Alice`                        |
| `{{dudes.safe_mode}}`       | Dudes Safe Mode      | `SAFE ON`, `OFF`               |
| `{{target.name}}`           | Resource Toggle      | Event/Command/Timer/Keyword name |
| `{{target.state}}`          | Resource Toggle      | `ON`, `OFF`, `SETUP`, `404`    |
| `{{var.name}}`              | Variable             | `deaths`                       |
| `{{var.value}}`             | Variable             | `42`                           |
| `{{custom.value}}`          | Custom API           | Extracted JSON value or `OK`   |
| `{{stats.viewers}}`         | Live Stats           | `142`                          |
| `{{stats.uptime}}`          | Live Stats           | `1h35m`, `OFF`                 |
| `{{stats.live}}`            | Live Stats           | `LIVE`, `OFFLINE`              |
| `{{stats.followers}}`       | Live Stats           | `3500`                         |
| `{{stats.messages}}`        | Live Stats           | `912`                          |
| `{{stats.subs}}`            | Live Stats           | `48`                           |
| `{{stats.emotes}}`          | Live Stats           | `230`                          |
| `{{stats.title}}`           | Live Stats           | Stream title                   |
| `{{stats.category}}`        | Live Stats           | Stream category / game         |
| `{{status}}`                | Any (offline)        | `SIGN IN`                      |
| `{{error}}`                 | Any (error)          | Last error message             |

## Built-In Vector Icons

Defined in `crates/twir-deck-render/src/icons.rs` (21 crisp `24×24` monochrome icons tinted with the state's accent color; aliases shown in parentheses):

`twir`, `bolt`, `clock` (`brb`), `play_pause` (`music`), `play`, `pause`, `skip` (`next`), `volume_up` (`volume`), `volume_down`, `mic` (`tts`), `tag` (`stream_info`, `broadcast`), `target` (`goal`), `film` (`credits`), `bell` (`alert`), `gift` (`giveaway`), `trash` (`clear`), `shield` (`safe`, `dudes`), `toggle` (`power`), `hash` (`counter`, `variable`), `code` (`api`, `terminal`), `chart` (`stats`).

### Notes on `custom_svg`

When `visual.template = "custom_svg"`, the renderer takes `visual.custom_svg`, interpolates XML-escaped `{{placeholder}}` values, and rasterizes the SVG via `resvg`. Use `viewBox="0 0 144 144"` and local system fonts (no external `@import` URLs). For `ImageFormat::JpegRotated180` (used by future Direct USB HID adapters), the rendered image is automatically rotated 180°.
