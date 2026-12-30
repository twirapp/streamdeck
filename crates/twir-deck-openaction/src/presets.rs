//! Default action UUIDs and visual presets for each Twir Stream Deck action.

use std::collections::BTreeMap;

use twir_deck_core::slot::{
    ActionConfig, ButtonStateKind, ButtonVisualConfig, DashboardMetric, SlotConfig,
    SongRequestMode, StateStyle, TemplateKind, ToggleTargetKind, VariableMode,
};

pub const UUID_BRB: &str = "app.twir.streamdeck.brb";
pub const UUID_SONG_REQUESTS: &str = "app.twir.streamdeck.song-requests";
pub const UUID_DUDES_SAFE_MODE: &str = "app.twir.streamdeck.dudes-safe-mode";
pub const UUID_TOGGLE: &str = "app.twir.streamdeck.toggle";
pub const UUID_VARIABLE: &str = "app.twir.streamdeck.variable";
pub const UUID_CUSTOM_API: &str = "app.twir.streamdeck.custom-api";
pub const UUID_DASHBOARD_STATS: &str = "app.twir.streamdeck.dashboard-stats";
pub const UUID_BOT_TOGGLE: &str = "app.twir.streamdeck.bot-toggle";

pub const ALL_ACTION_UUIDS: &[&str] = &[
    UUID_BRB,
    UUID_SONG_REQUESTS,
    UUID_DUDES_SAFE_MODE,
    UUID_TOGGLE,
    UUID_VARIABLE,
    UUID_CUSTOM_API,
    UUID_DASHBOARD_STATS,
    UUID_BOT_TOGGLE,
];

/// Returns a polished default `SlotConfig` for a newly placed OpenAction button.
pub fn default_config_for_uuid(uuid: &str) -> SlotConfig {
    match uuid {
        UUID_BRB => {
            let mut states = BTreeMap::new();
            states.insert(
                ButtonStateKind::Active,
                StateStyle {
                    accent_color: Some("#F5B841".into()),
                    border_color: Some("#F5B841".into()),
                    bg_color: Some("#332612".into()),
                    label: Some("BRB ON".into()),
                    subtitle: Some("Tap/Hold: Stop".into()),
                    ..Default::default()
                },
            );
            SlotConfig {
                action: ActionConfig::Brb {
                    minutes: 5,
                    text: "AFK FOR".into(),
                    long_press_stops: true,
                },
                visual: ButtonVisualConfig {
                    template: TemplateKind::IconLabel,
                    icon: "clock".into(),
                    label: "BRB {{brb.status}}".into(),
                    subtitle: "Hold: Stop".into(),
                    badge: "{{brb.minutes}}m".into(),
                    font_family: None,
                    custom_svg: None,
                    states,
                },
            }
        }
        UUID_SONG_REQUESTS => SlotConfig {
            action: ActionConfig::SongRequests {
                mode: SongRequestMode::PlayPause,
                volume_step: 10,
                long_press_mode: Some(SongRequestMode::Skip),
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::IconLabel,
                icon: "play_pause".into(),
                label: "Songs".into(),
                subtitle: "{{song.title}}".into(),
                badge: "{{song.volume}}%".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_DUDES_SAFE_MODE => {
            let mut states = BTreeMap::new();
            states.insert(
                ButtonStateKind::Active,
                StateStyle {
                    bg_color: Some("#3D161E".into()),
                    accent_color: Some("#FF5C72".into()),
                    border_color: Some("#FF5C72".into()),
                    ..Default::default()
                },
            );
            SlotConfig {
                action: ActionConfig::DudesSafeMode,
                visual: ButtonVisualConfig {
                    template: TemplateKind::Toggle,
                    icon: "shield".into(),
                    label: "Safe Mode".into(),
                    subtitle: "{{dudes.safe_mode}}".into(),
                    badge: "DUDES".into(),
                    font_family: None,
                    custom_svg: None,
                    states,
                },
            }
        }
        UUID_TOGGLE => SlotConfig {
            action: ActionConfig::ToggleResource {
                target_kind: ToggleTargetKind::Event,
                target_id: String::new(),
                target_name: String::new(),
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Toggle,
                icon: "toggle".into(),
                label: "{{target.name}}".into(),
                subtitle: "{{target.state}}".into(),
                badge: "TWIR".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_VARIABLE => SlotConfig {
            action: ActionConfig::Variable {
                mode: VariableMode::Increment,
                variable_id: String::new(),
                variable_name: "Counter".into(),
                step: 1,
                set_value: "0".into(),
                script: String::new(),
                long_press_reset: true,
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Counter,
                icon: "hash".into(),
                label: "{{var.name}}".into(),
                subtitle: "Hold: Reset".into(),
                badge: "+1".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_CUSTOM_API => SlotConfig {
            action: ActionConfig::CustomApi {
                method: "GET".into(),
                path: "/v1/events".into(),
                body_json: String::new(),
                value_json_path: String::new(),
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::IconLabel,
                icon: "code".into(),
                label: "Custom API".into(),
                subtitle: "{{custom.value}}".into(),
                badge: "REST".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_DASHBOARD_STATS => SlotConfig {
            action: ActionConfig::DashboardStats {
                metric: DashboardMetric::Viewers,
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Counter,
                icon: "chart".into(),
                label: "Viewers".into(),
                subtitle: "{{stats.category}}".into(),
                badge: "LIVE".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_BOT_TOGGLE => SlotConfig {
            action: ActionConfig::BotToggle {
                platform: "TWITCH".into(),
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Toggle,
                icon: "bot".into(),
                label: "Twir Bot".into(),
                subtitle: "{{bot.state}}".into(),
                badge: "BOT".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        _ => SlotConfig::default(),
    }
}
