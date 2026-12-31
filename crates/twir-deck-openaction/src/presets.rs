//! Default action UUIDs and visual presets for each Twir Stream Deck action.

use std::collections::BTreeMap;

use twir_deck_core::slot::{
    ActionConfig, AlertBoxMode, ButtonStateKind, ButtonVisualConfig, DashboardMetric, GiveawayMode,
    SlotConfig, SongRequestMode, StateStyle, StreamPlatform, TemplateKind, ToggleTargetKind,
    TtsControlMode, VariableMode,
};

pub const UUID_DASHBOARD_STATS: &str = "app.twir.streamdeck.dashboard-stats";
pub const UUID_BRB: &str = "app.twir.streamdeck.brb";
pub const UUID_SONG_REQUESTS: &str = "app.twir.streamdeck.song-requests";
pub const UUID_TTS: &str = "app.twir.streamdeck.tts";
pub const UUID_STREAM_INFO: &str = "app.twir.streamdeck.stream-info";
pub const UUID_DONATION_GOAL: &str = "app.twir.streamdeck.donation-goal";
pub const UUID_END_CREDITS: &str = "app.twir.streamdeck.end-credits";
pub const UUID_ALERT_BOX: &str = "app.twir.streamdeck.alert-box";
pub const UUID_GIVEAWAY: &str = "app.twir.streamdeck.giveaway";
pub const UUID_TOGGLE: &str = "app.twir.streamdeck.toggle";
pub const UUID_VARIABLE: &str = "app.twir.streamdeck.variable";
pub const UUID_DUDES_SAFE_MODE: &str = "app.twir.streamdeck.dudes-safe-mode";
pub const UUID_CUSTOM_API: &str = "app.twir.streamdeck.custom-api";

pub const ALL_ACTION_UUIDS: &[&str] = &[
    UUID_DASHBOARD_STATS,
    UUID_BRB,
    UUID_SONG_REQUESTS,
    UUID_TTS,
    UUID_STREAM_INFO,
    UUID_DONATION_GOAL,
    UUID_END_CREDITS,
    UUID_ALERT_BOX,
    UUID_GIVEAWAY,
    UUID_TOGGLE,
    UUID_VARIABLE,
    UUID_DUDES_SAFE_MODE,
    UUID_CUSTOM_API,
];

/// Returns a polished default `SlotConfig` for a newly placed OpenAction button.
pub fn default_config_for_uuid(uuid: &str) -> SlotConfig {
    match uuid {
        UUID_DASHBOARD_STATS => SlotConfig {
            action: ActionConfig::DashboardStats {
                metric: DashboardMetric::Viewers,
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Counter,
                icon: "chart".into(),
                label: "Viewers".into(),
                subtitle: "{{stats.uptime}}".into(),
                badge: "{{stats.live}}".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_BRB => {
            let mut states = BTreeMap::new();
            states.insert(
                ButtonStateKind::Active,
                StateStyle {
                    accent_color: Some("#F5B841".into()),
                    border_color: Some("#F5B841".into()),
                    bg_color: Some("#332612".into()),
                    label: Some("{{brb.remaining}}".into()),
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
        UUID_TTS => SlotConfig {
            action: ActionConfig::TtsControl {
                mode: TtsControlMode::ToggleEnabled,
                volume_step: 10,
                long_press_mode: Some(TtsControlMode::ToggleAutoRead),
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Toggle,
                icon: "mic".into(),
                label: "TTS".into(),
                subtitle: "{{tts.auto_read}}".into(),
                badge: "{{tts.volume}}%".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_STREAM_INFO => SlotConfig {
            action: ActionConfig::StreamInfoPreset {
                platform: StreamPlatform::Twitch,
                title: String::new(),
                category_id: String::new(),
                category_name: String::new(),
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::IconLabel,
                icon: "tag".into(),
                label: "Stream Preset".into(),
                subtitle: "{{stream.category}}".into(),
                badge: "{{stream.status}}".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_DONATION_GOAL => SlotConfig {
            action: ActionConfig::DonationGoal {
                step: "5".into(),
                long_press_subtracts: true,
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Progress,
                icon: "target".into(),
                label: "{{goal.title}}".into(),
                subtitle: "{{goal.percent}}".into(),
                badge: "{{goal.percent}}".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_END_CREDITS => {
            let mut states = BTreeMap::new();
            states.insert(
                ButtonStateKind::Active,
                StateStyle {
                    accent_color: Some("#2EE59D".into()),
                    border_color: Some("#2EE59D".into()),
                    subtitle: Some("ROLLING".into()),
                    ..Default::default()
                },
            );
            SlotConfig {
                action: ActionConfig::EndCredits,
                visual: ButtonVisualConfig {
                    template: TemplateKind::IconLabel,
                    icon: "film".into(),
                    label: "End Credits".into(),
                    subtitle: "{{credits.status}}".into(),
                    badge: "ROLL".into(),
                    font_family: None,
                    custom_svg: None,
                    states,
                },
            }
        }
        UUID_ALERT_BOX => SlotConfig {
            action: ActionConfig::AlertBox {
                alert_box_id: String::new(),
                alert_box_name: "Alerts".into(),
                mode: AlertBoxMode::ToggleEnabled,
                event_type: "FOLLOW".into(),
                long_press_preview: true,
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Toggle,
                icon: "bell".into(),
                label: "{{alertbox.name}}".into(),
                subtitle: "{{alertbox.status}}".into(),
                badge: "ALERTS".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
        },
        UUID_GIVEAWAY => SlotConfig {
            action: ActionConfig::Giveaway {
                giveaway_id: String::new(),
                giveaway_name: "Giveaway".into(),
                mode: GiveawayMode::ToggleStartStop,
                long_press_choose_winner: true,
            },
            visual: ButtonVisualConfig {
                template: TemplateKind::Counter,
                icon: "gift".into(),
                label: "{{giveaway.name}}".into(),
                subtitle: "{{giveaway.status}}".into(),
                badge: "GW".into(),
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
                target_kind: ToggleTargetKind::Command,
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
        _ => SlotConfig::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_uuid_produces_a_valid_preset() {
        assert_eq!(ALL_ACTION_UUIDS.len(), 13);
        for &uuid in ALL_ACTION_UUIDS {
            let preset = default_config_for_uuid(uuid);
            assert!(
                !preset.visual.icon.is_empty(),
                "preset for {uuid} must specify an icon"
            );
            assert!(
                !preset.visual.label.is_empty(),
                "preset for {uuid} must specify a label"
            );
        }
    }
}
