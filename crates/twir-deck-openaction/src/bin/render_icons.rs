//! Utility binary that renders crisp static PNG icons for the `.sdPlugin` bundle
//! using `twir-deck-render` (no external design tools or Python/Node needed).

use std::collections::BTreeMap;
use std::path::PathBuf;

use twir_deck_core::slot::{
    ButtonRenderInput, ButtonStateKind, ButtonVisualConfig, ImageFormat, SlotCapabilities,
    SlotRuntimeState, StateStyle, TemplateKind,
};
use twir_deck_render::ButtonRenderer;

fn main() -> anyhow::Result<()> {
    let out_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("plugin/icons"));

    std::fs::create_dir_all(&out_dir)?;
    let renderer = ButtonRenderer::new();

    let specs: &[(&str, &str, &str, &str)] = &[
        ("plugin", "twir", "Twir", "#7C6CFF"),
        ("stats", "chart", "Stats", "#2EE59D"),
        ("brb", "clock", "BRB", "#F5B841"),
        ("songs", "play_pause", "Songs", "#2EE59D"),
        ("tts", "mic", "TTS", "#5AC8FA"),
        ("stream-info", "tag", "Info", "#7C6CFF"),
        ("donation-goal", "target", "Goal", "#2EE59D"),
        ("end-credits", "film", "Credits", "#C084FC"),
        ("alert-box", "bell", "Alerts", "#F5B841"),
        ("giveaway", "gift", "Giveaway", "#FF5C72"),
        ("toggle", "toggle", "Toggle", "#7C6CFF"),
        ("variable", "hash", "Var", "#5AC8FA"),
        ("dudes", "shield", "Safe", "#FF5C72"),
        ("custom", "code", "API", "#C084FC"),
    ];

    for &(file_stem, icon, label, accent) in specs {
        let mut states = BTreeMap::new();
        states.insert(
            ButtonStateKind::Idle,
            StateStyle {
                accent_color: Some(accent.into()),
                border_color: Some(accent.into()),
                ..Default::default()
            },
        );
        let input = ButtonRenderInput {
            visual: ButtonVisualConfig {
                template: TemplateKind::IconLabel,
                icon: icon.into(),
                label: label.into(),
                subtitle: String::new(),
                badge: String::new(),
                font_family: None,
                custom_svg: None,
                states,
            },
            runtime: SlotRuntimeState {
                state: ButtonStateKind::Idle,
                ..Default::default()
            },
            capabilities: SlotCapabilities {
                pixel_size: 144,
                supports_dial: false,
                image_format: ImageFormat::Png,
            },
        };
        let frame = renderer.render(&input)?;
        std::fs::write(out_dir.join(format!("{file_stem}.png")), &frame.bytes)?;
    }

    println!(
        "Rendered {} plugin icons into {}",
        specs.len(),
        out_dir.display()
    );
    Ok(())
}
