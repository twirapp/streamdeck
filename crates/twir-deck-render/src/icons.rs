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
        "mic" | "tts" => format!(
            r#"<rect x="9" y="3" width="6" height="11" rx="3" fill="{color}"/>
               <path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3M8.5 21h7" fill="none" stroke="{color}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#
        ),
        "tag" | "stream_info" | "broadcast" => format!(
            r#"<path d="M4 12.5V5a1 1 0 0 1 1-1h7.5l7.5 7.5a1.5 1.5 0 0 1 0 2.1l-6.4 6.4a1.5 1.5 0 0 1-2.1 0L4 12.5z" fill="none" stroke="{color}" stroke-width="2.1" stroke-linejoin="round"/>
               <circle cx="8.5" cy="8.5" r="1.6" fill="{color}"/>"#
        ),
        "target" | "goal" => format!(
            r#"<circle cx="12" cy="12" r="9" fill="none" stroke="{color}" stroke-width="2.1"/>
               <circle cx="12" cy="12" r="5" fill="none" stroke="{color}" stroke-width="2.1"/>
               <circle cx="12" cy="12" r="2" fill="{color}"/>"#
        ),
        "film" | "credits" => format!(
            r#"<rect x="3" y="5" width="18" height="14" rx="2.2" fill="none" stroke="{color}" stroke-width="2.1"/>
               <path d="M7.5 5v14M16.5 5v14M3 9.5h4.5M3 14.5h4.5M16.5 9.5H21M16.5 14.5H21" stroke="{color}" stroke-width="1.9" stroke-linecap="round"/>"#
        ),
        "bell" | "alert" => format!(
            r#"<path d="M18 15.5V11a6 6 0 1 0-12 0v4.5L4 18h16l-2-2.5z" fill="none" stroke="{color}" stroke-width="2.1" stroke-linejoin="round"/>
               <path d="M10 20a2 2 0 0 0 4 0" fill="none" stroke="{color}" stroke-width="2.1" stroke-linecap="round"/>"#
        ),
        "gift" | "giveaway" => format!(
            r#"<rect x="4" y="9" width="16" height="11" rx="2" fill="none" stroke="{color}" stroke-width="2.1"/>
               <path d="M3 9h18M12 9v11" stroke="{color}" stroke-width="2.1" stroke-linecap="round"/>
               <path d="M12 9H8.5a2.2 2.2 0 1 1 0-4.4C10.8 4.6 12 9 12 9zm0 0h3.5a2.2 2.2 0 1 0 0-4.4C13.2 4.6 12 9 12 9z" fill="none" stroke="{color}" stroke-width="1.9" stroke-linejoin="round"/>"#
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
        "mic",
        "tag",
        "target",
        "film",
        "bell",
        "gift",
        "trash",
        "shield",
        "toggle",
        "hash",
        "code",
        "chart",
    ]
}
