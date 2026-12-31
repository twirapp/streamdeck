//! Cross-deck `ButtonSlot` abstraction, action configurations, press detection,
//! and rendered frame deduplication cache.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Opaque cross-deck slot identifier (OpenAction `context`, Virtual Deck slot ID, or HID key).
pub type SlotId = String;

/// Pixel encoding expected by the target deck adapter.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum ImageFormat {
    /// Standard PNG (used by OpenAction / Elgato Stream Deck / Virtual Web Deck).
    #[default]
    Png,
    /// 180-degree rotated JPEG (for future Direct USB HID Fifine D6 adapter).
    JpegRotated180,
}

/// Hardware capabilities of a single slot.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct SlotCapabilities {
    pub pixel_size: u32,
    pub supports_dial: bool,
    pub image_format: ImageFormat,
}

impl Default for SlotCapabilities {
    fn default() -> Self {
        Self {
            pixel_size: 144,
            supports_dial: false,
            image_format: ImageFormat::Png,
        }
    }
}

/// Normalized input events delivered from any deck adapter into the core engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotEvent {
    KeyDown,
    KeyUp,
    ShortPress,
    LongPress,
    DialRotate { ticks: i16, pressed: bool },
    DialPress,
}

/// Visual state of a button slot.
#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum ButtonStateKind {
    #[default]
    Idle,
    Active,
    Offline,
    Loading,
    Error,
}

/// Built-in SVG visual templates.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum TemplateKind {
    #[default]
    IconLabel,
    Toggle,
    Counter,
    Progress,
    CustomSvg,
}

/// Per-state color and style overrides.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct StateStyle {
    #[serde(default)]
    pub bg_color: Option<String>,
    #[serde(default)]
    pub bg_gradient_end: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub border_color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
}

/// Deep visual customization config for any button slot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ButtonVisualConfig {
    #[serde(default)]
    pub template: TemplateKind,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub badge: String,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub custom_svg: Option<String>,
    #[serde(default)]
    pub states: BTreeMap<ButtonStateKind, StateStyle>,
}

impl Default for ButtonVisualConfig {
    fn default() -> Self {
        Self {
            template: TemplateKind::IconLabel,
            icon: "bolt".into(),
            label: "Twir".into(),
            subtitle: String::new(),
            badge: String::new(),
            font_family: None,
            custom_svg: None,
            states: BTreeMap::new(),
        }
    }
}

/// Song Requests sub-action mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum SongRequestMode {
    #[default]
    PlayPause,
    Skip,
    PlayNext,
    VolumeUp,
    VolumeDown,
    ClearQueue,
    CurrentTrack,
}

/// Resource type targeted by the universal Toggle action.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToggleTargetKind {
    #[default]
    Event,
    Command,
    Timer,
    Keyword,
}

/// Variable button operation mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum VariableMode {
    #[default]
    Increment,
    Decrement,
    SetValue,
    EvaluateScript,
}

/// KPI metric displayed by the Live Stats button.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DashboardMetric {
    #[default]
    Viewers,
    Uptime,
    Followers,
    Messages,
    Subs,
    Emotes,
}

/// TTS Overlay control mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TtsControlMode {
    #[default]
    ToggleEnabled,
    ToggleAutoRead,
    VolumeUp,
    VolumeDown,
}

/// Streaming platform targeted by `PATCH /v1/channels/stream-info`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StreamPlatform {
    #[default]
    Twitch,
    Kick,
    VkVideoLive,
}

impl StreamPlatform {
    pub const fn as_api_str(self) -> &'static str {
        match self {
            Self::Twitch => "twitch",
            Self::Kick => "kick",
            Self::VkVideoLive => "vk_video_live",
        }
    }
}

/// Alert Box action mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AlertBoxMode {
    #[default]
    ToggleEnabled,
    Preview,
}

/// Giveaway action mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum GiveawayMode {
    #[default]
    ToggleStartStop,
    ChooseWinner,
}

/// Typed action configuration attached to a `ButtonSlot`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ActionConfig {
    Brb {
        #[serde(default = "default_brb_minutes")]
        minutes: i32,
        #[serde(default)]
        text: String,
        #[serde(default = "default_true")]
        long_press_stops: bool,
    },
    SongRequests {
        #[serde(default)]
        mode: SongRequestMode,
        #[serde(default = "default_volume_step")]
        volume_step: i64,
        #[serde(default)]
        long_press_mode: Option<SongRequestMode>,
    },
    TtsControl {
        #[serde(default)]
        mode: TtsControlMode,
        #[serde(default = "default_tts_volume_step")]
        volume_step: i32,
        #[serde(default)]
        long_press_mode: Option<TtsControlMode>,
    },
    StreamInfoPreset {
        #[serde(default)]
        platform: StreamPlatform,
        #[serde(default)]
        title: String,
        #[serde(default)]
        category_id: String,
        #[serde(default)]
        category_name: String,
    },
    DonationGoal {
        #[serde(default = "default_goal_step")]
        step: String,
        #[serde(default = "default_true")]
        long_press_subtracts: bool,
    },
    EndCredits,
    AlertBox {
        #[serde(default)]
        alert_box_id: String,
        #[serde(default)]
        alert_box_name: String,
        #[serde(default)]
        mode: AlertBoxMode,
        #[serde(default = "default_alert_event_type")]
        event_type: String,
        #[serde(default = "default_true")]
        long_press_preview: bool,
    },
    Giveaway {
        #[serde(default)]
        giveaway_id: String,
        #[serde(default)]
        giveaway_name: String,
        #[serde(default)]
        mode: GiveawayMode,
        #[serde(default = "default_true")]
        long_press_choose_winner: bool,
    },
    DudesSafeMode,
    ToggleResource {
        #[serde(default)]
        target_kind: ToggleTargetKind,
        #[serde(default)]
        target_id: String,
        #[serde(default)]
        target_name: String,
    },
    Variable {
        #[serde(default)]
        mode: VariableMode,
        #[serde(default)]
        variable_id: String,
        #[serde(default)]
        variable_name: String,
        #[serde(default = "default_delta")]
        step: i64,
        #[serde(default)]
        set_value: String,
        #[serde(default)]
        script: String,
        #[serde(default)]
        long_press_reset: bool,
    },
    CustomApi {
        #[serde(default = "default_http_method")]
        method: String,
        #[serde(default = "default_custom_path")]
        path: String,
        #[serde(default)]
        body_json: String,
        #[serde(default)]
        value_json_path: String,
    },
    DashboardStats {
        #[serde(default)]
        metric: DashboardMetric,
    },
}

fn default_brb_minutes() -> i32 {
    5
}
fn default_true() -> bool {
    true
}
fn default_volume_step() -> i64 {
    10
}
fn default_tts_volume_step() -> i32 {
    10
}
fn default_delta() -> i64 {
    1
}
fn default_goal_step() -> String {
    "5".into()
}
fn default_alert_event_type() -> String {
    "FOLLOW".into()
}
fn default_http_method() -> String {
    "GET".into()
}
fn default_custom_path() -> String {
    "/v1/events".into()
}

impl Default for ActionConfig {
    fn default() -> Self {
        Self::Brb {
            minutes: default_brb_minutes(),
            text: String::new(),
            long_press_stops: true,
        }
    }
}

/// Complete configuration for one `ButtonSlot`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct SlotConfig {
    #[serde(default)]
    pub action: ActionConfig,
    #[serde(default)]
    pub visual: ButtonVisualConfig,
}

/// Dynamic runtime values injected into a slot's SVG template.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SlotRuntimeState {
    pub state: ButtonStateKind,
    /// Template substitution context (`{{key}}` -> value).
    pub vars: BTreeMap<String, String>,
    /// Optional 0.0..=1.0 progress value for `TemplateKind::Progress`.
    pub progress: Option<f32>,
    /// Optional numeric/primary display value for `TemplateKind::Counter`.
    pub primary_value: Option<String>,
    /// Optional boolean active indicator for `TemplateKind::Toggle`.
    pub is_on: Option<bool>,
}

/// Self-contained render input for `twir-deck-render`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ButtonRenderInput {
    pub visual: ButtonVisualConfig,
    pub runtime: SlotRuntimeState,
    pub capabilities: SlotCapabilities,
}

impl ButtonRenderInput {
    /// Deterministic SHA-256 hash of all visual, runtime, and size inputs.
    pub fn state_hash(&self) -> [u8; 32] {
        let serialized = serde_json::to_vec(self).unwrap_or_default();
        Sha256::digest(&serialized).into()
    }
}

/// Opaque rendered image frame produced by `twir-deck-render`.
#[derive(Debug, Clone)]
pub struct ButtonFrame {
    pub hash: [u8; 32],
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
    /// Ready-to-send `data:image/png;base64,...` URI for OpenAction `setImage`.
    pub data_uri: String,
}

/// Deduplicates outgoing frames per slot so identical renders are never pushed twice.
#[derive(Default)]
pub struct SlotFrameCache {
    last_hash: HashMap<SlotId, [u8; 32]>,
}

impl SlotFrameCache {
    /// Records `hash` for `slot_id` and returns `true` iff the frame changed and should be pushed.
    pub fn should_push(&mut self, slot_id: &str, hash: [u8; 32]) -> bool {
        if self.last_hash.get(slot_id) == Some(&hash) {
            return false;
        }
        self.last_hash.insert(slot_id.to_owned(), hash);
        true
    }

    pub fn invalidate(&mut self, slot_id: &str) {
        self.last_hash.remove(slot_id);
    }

    pub fn clear(&mut self) {
        self.last_hash.clear();
    }
}

/// Distinguishes short press vs long press across any deck adapter using `KeyDown`/`KeyUp` timing.
pub struct PressDetector {
    threshold: Duration,
    pressed_at: HashMap<SlotId, Instant>,
}

impl PressDetector {
    pub fn new(threshold: Duration) -> Self {
        Self {
            threshold,
            pressed_at: HashMap::new(),
        }
    }

    pub fn on_key_down(&mut self, slot_id: &str, now: Instant) {
        self.pressed_at.insert(slot_id.to_owned(), now);
    }

    pub fn on_key_up(&mut self, slot_id: &str, now: Instant) -> SlotEvent {
        match self.pressed_at.remove(slot_id) {
            Some(down_at) if now.saturating_duration_since(down_at) >= self.threshold => {
                SlotEvent::LongPress
            }
            _ => SlotEvent::ShortPress,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_frame_cache_deduplicates_identical_hashes() {
        let mut cache = SlotFrameCache::default();
        let h1 = [1u8; 32];
        let h2 = [2u8; 32];

        assert!(cache.should_push("ctx-1", h1));
        assert!(!cache.should_push("ctx-1", h1));
        assert!(cache.should_push("ctx-1", h2));
        assert!(cache.should_push("ctx-2", h1));

        cache.invalidate("ctx-1");
        assert!(cache.should_push("ctx-1", h2));
    }

    #[test]
    fn press_detector_distinguishes_short_and_long_presses() {
        let mut detector = PressDetector::new(Duration::from_millis(500));
        let t0 = Instant::now();

        detector.on_key_down("btn-1", t0);
        assert_eq!(
            detector.on_key_up("btn-1", t0 + Duration::from_millis(200)),
            SlotEvent::ShortPress
        );

        detector.on_key_down("btn-1", t0);
        assert_eq!(
            detector.on_key_up("btn-1", t0 + Duration::from_millis(500)),
            SlotEvent::LongPress
        );
    }
}
