//! Built-in crisp monochrome vector icons (24x24 viewBox) for Stream Deck buttons.

/// Returns inner SVG elements for the named icon (drawn in a 24x24 coordinate space).
/// `color` should already be a safe CSS color literal.
pub fn icon_svg_paths(name: &str, color: &str) -> String {
    match name.trim().to_ascii_lowercase().as_str() {
        "clock" | "brb" => format!(
            r#"<circle cx="12" cy="12" r="9" fill="none" stroke="{color}" stroke-width="2.2"/>
               <path d="M12 7v5l3.5 2.5" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#
        ),
        "play" => format!(
            r#"<polygon points="7,5 20,12 7,19" fill="{color}" stroke="{color}" stroke-width="1.5" stroke-linejoin="round"/>"#
        ),
        "pause" => format!(
            r#"<rect x="6" y="5" width="4.5" height="14" rx="1.4" fill="{color}"/>
               <rect x="13.5" y="5" width="4.5" height="14" rx="1.4" fill="{color}"/>"#
        ),
        "play_pause" | "music" => format!(
            r#"<polygon points="4,6 13,12 4,18" fill="{color}"/>
               <rect x="15.5" y="6" width="2.8" height="12" rx="1" fill="{color}"/>
               <rect x="19.5" y="6" width="2.8" height="12" rx="1" fill="{color}"/>"#
        ),
        "skip" | "next" => format!(
            r#"<polygon points="4,5 15,12 4,19" fill="{color}"/>
               <rect x="17" y="5" width="3" height="14" rx="1" fill="{color}"/>"#
        ),
        "volume_up" | "volume" => format!(
            r#"<polygon points="3,9 8,9 13,5 13,19 8,15 3,15" fill="{color}"/>
               <path d="M16.5 8.5a5 5 0 0 1 0 7" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round"/>
               <path d="M19.5 6a8.5 8.5 0 0 1 0 12" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round"/>"#
        ),
        "volume_down" => format!(
            r#"<polygon points="4,9 9,9 14,5 14,19 9,15 4,15" fill="{color}"/>
               <path d="M17.5 9a4.5 4.5 0 0 1 0 6" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round"/>"#
        ),
        "trash" | "clear" => format!(
            r#"<path d="M4 7h16M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2M6 7l1 13a1.5 1.5 0 0 0 1.5 1.4h7A1.5 1.5 0 0 0 17 20l1-13" fill="none" stroke="{color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>
               <path d="M10 11v6M14 11v6" stroke="{color}" stroke-width="2" stroke-linecap="round"/>"#
        ),
        "shield" | "safe" | "dudes" => format!(
            r#"<path d="M12 3l7.5 3v5.5c0 4.6-3.2 8.4-7.5 9.5-4.3-1.1-7.5-4.9-7.5-9.5V6L12 3z" fill="none" stroke="{color}" stroke-width="2.2" stroke-linejoin="round"/>
               <path d="M9 12l2.2 2.2L15.5 9.5" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#
        ),
        "toggle" | "power" => format!(
            r#"<path d="M12 3v8" stroke="{color}" stroke-width="2.4" stroke-linecap="round"/>
               <path d="M7.2 6.2a7.5 7.5 0 1 0 9.6 0" fill="none" stroke="{color}" stroke-width="2.4" stroke-linecap="round"/>"#
        ),
        "hash" | "counter" | "variable" => format!(
            r#"<path d="M9 4L7 20M17 4l-2 16M4 9h16M3 15h16" stroke="{color}" stroke-width="2.2" stroke-linecap="round"/>"#
        ),
        "code" | "api" | "terminal" => format!(
            r#"<path d="M8 7l-5 5 5 5M16 7l5 5-5 5M13.5 5l-3 14" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#
        ),
        "chart" | "stats" => format!(
            r#"<rect x="4" y="13" width="3.8" height="7" rx="1" fill="{color}"/>
               <rect x="10.1" y="8" width="3.8" height="12" rx="1" fill="{color}"/>
               <rect x="16.2" y="4" width="3.8" height="16" rx="1" fill="{color}"/>"#
        ),
        "bot" => format!(
            r#"<rect x="4" y="7" width="16" height="12" rx="3" fill="none" stroke="{color}" stroke-width="2.1"/>
               <path d="M12 3v4M9 13h.01M15 13h.01" stroke="{color}" stroke-width="2.5" stroke-linecap="round"/>
               <circle cx="9" cy="13" r="1.4" fill="{color}"/>
               <circle cx="15" cy="13" r="1.4" fill="{color}"/>"#
        ),
        "twir" => format!(
            r#"<path d="M4 6h16v3.5h-6V19h-4V9.5H4V6z" fill="{color}"/>
               <circle cx="18.5" cy="16.5" r="2.5" fill="{color}"/>"#
        ),
        // Default: bolt
        _ => format!(
            r#"<polygon points="13,2 5,13.5 11.5,13.5 10.5,22 19,10.5 12.5,10.5" fill="{color}"/>"#
        ),
    }
}

/// Returns the list of built-in icon identifiers exposed to the Web Configurator.
pub fn available_icons() -> &'static [&'static str] {
    &[
        "twir",
        "bolt",
        "clock",
        "play_pause",
        "play",
        "pause",
        "skip",
        "volume_up",
        "volume_down",
        "trash",
        "shield",
        "toggle",
        "hash",
        "code",
        "chart",
        "bot",
    ]
}
