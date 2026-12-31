//! SVG template builder with `{{placeholder}}` interpolation and state theming.

use std::collections::BTreeMap;

use twir_deck_core::slot::{ButtonRenderInput, ButtonStateKind, TemplateKind};

use crate::icons::icon_svg_paths;

/// Resolved palette for a single button render.
struct ResolvedPalette {
    bg_start: String,
    bg_end: String,
    accent: String,
    text: String,
    subtext: String,
    border: String,
    icon: String,
    label: String,
    subtitle: String,
    badge: String,
    font_family: String,
}

fn default_palette(
    state: ButtonStateKind,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    // (bg_start, bg_end, accent, text, subtext, border)
    match state {
        ButtonStateKind::Idle => (
            "#181B24", "#11131A", "#7C6CFF", "#F3F5FA", "#9AA3B8", "#2B3142",
        ),
        ButtonStateKind::Active => (
            "#221C44", "#14112B", "#2EE59D", "#FFFFFF", "#B7F7DC", "#2EE59D",
        ),
        ButtonStateKind::Offline => (
            "#17181C", "#121316", "#5E6472", "#888E9B", "#636875", "#272A33",
        ),
        ButtonStateKind::Loading => (
            "#1D2230", "#141824", "#F5B841", "#F5F7FC", "#D4B675", "#F5B841",
        ),
        ButtonStateKind::Error => (
            "#32151A", "#1F0D11", "#FF5C72", "#FFF0F2", "#FFA6B3", "#FF5C72",
        ),
    }
}

fn resolve_palette(input: &ButtonRenderInput) -> ResolvedPalette {
    let state = input.runtime.state;
    let (d_bg1, d_bg2, d_acc, d_txt, d_sub, d_brd) = default_palette(state);
    let ov = input.visual.states.get(&state);

    let pick = |opt: Option<&String>, fallback: &str| -> String {
        opt.map(String::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback)
            .to_owned()
    };

    let bg_start = sanitize_color(&pick(ov.and_then(|s| s.bg_color.as_ref()), d_bg1), d_bg1);
    let bg_end = sanitize_color(
        &pick(ov.and_then(|s| s.bg_gradient_end.as_ref()), d_bg2),
        d_bg2,
    );
    let accent = sanitize_color(
        &pick(ov.and_then(|s| s.accent_color.as_ref()), d_acc),
        d_acc,
    );
    let text = sanitize_color(&pick(ov.and_then(|s| s.text_color.as_ref()), d_txt), d_txt);
    let border = sanitize_color(
        &pick(ov.and_then(|s| s.border_color.as_ref()), d_brd),
        d_brd,
    );

    let icon = pick(
        ov.and_then(|s| s.icon.as_ref()),
        if input.visual.icon.trim().is_empty() {
            "twir"
        } else {
            &input.visual.icon
        },
    );
    let raw_label = pick(ov.and_then(|s| s.label.as_ref()), &input.visual.label);
    let raw_subtitle = pick(ov.and_then(|s| s.subtitle.as_ref()), &input.visual.subtitle);
    let raw_badge = input.visual.badge.clone();

    let label = interpolate(&raw_label, &input.runtime.vars);
    let subtitle = interpolate(&raw_subtitle, &input.runtime.vars);
    let badge = interpolate(&raw_badge, &input.runtime.vars);

    let font_family = input
        .visual
        .font_family
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("DejaVu Sans, Inter, Noto Sans, Liberation Sans, sans-serif")
        .to_owned();

    ResolvedPalette {
        bg_start,
        bg_end,
        accent,
        text,
        subtext: d_sub.to_owned(),
        border,
        icon,
        label,
        subtitle,
        badge,
        font_family,
    }
}

/// Replaces `{{key}}` placeholders with values from `vars`. Unknown placeholders
/// resolve to an empty string so raw `{{...}}` syntax does not clutter small keycaps.
pub fn interpolate(template: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find("}}") {
            let key = after_open[..end].trim();
            if let Some(val) = vars.get(key) {
                out.push_str(val);
            }
            rest = &after_open[end + 2..];
        } else {
            out.push_str("{{");
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

/// Escapes XML special characters for safe SVG text nodes and attributes.
pub fn xml_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn sanitize_color(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('#')
        && matches!(trimmed.len(), 4 | 7 | 9)
        && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return trimmed.to_owned();
    }
    if trimmed.chars().all(|c| c.is_ascii_alphabetic())
        && !trimmed.is_empty()
        && trimmed.len() <= 24
    {
        return trimmed.to_owned();
    }
    fallback.to_owned()
}

fn clip_label(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        text.to_owned()
    } else {
        let mut s: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

/// Builds the complete 144x144 logical SVG markup for a button render input.
pub fn build_svg(input: &ButtonRenderInput) -> String {
    if input.visual.template == TemplateKind::CustomSvg
        && let Some(custom) = input
            .visual
            .custom_svg
            .as_deref()
            .filter(|s| !s.trim().is_empty())
    {
        // Interpolate XML-escaped values into user-supplied SVG.
        let escaped_vars: BTreeMap<String, String> = input
            .runtime
            .vars
            .iter()
            .map(|(k, v)| (k.clone(), xml_escape(v)))
            .collect();
        return interpolate(custom, &escaped_vars);
    }

    let p = resolve_palette(input);
    let font = xml_escape(&p.font_family);
    let label = xml_escape(&clip_label(&p.label, 14));
    let subtitle = xml_escape(&clip_label(&p.subtitle, 16));
    let badge = xml_escape(&clip_label(&p.badge, 8));
    let icon_paths = icon_svg_paths(&p.icon, &p.accent);

    let badge_svg = if badge.is_empty() {
        String::new()
    } else {
        format!(
            r#"<rect x="86" y="10" width="48" height="20" rx="10" fill="{acc}" fill-opacity="0.22" stroke="{acc}" stroke-width="1.2"/>
               <text x="110" y="24" text-anchor="middle" font-family="{font}" font-size="11" font-weight="700" fill="{txt}">{badge}</text>"#,
            acc = p.accent,
            txt = p.text,
        )
    };

    let offline_banner = if input.runtime.state == ButtonStateKind::Offline {
        r##"<circle cx="20" cy="20" r="5" fill="#636875"/>"##.to_owned()
    } else if input.runtime.state == ButtonStateKind::Error {
        r##"<circle cx="20" cy="20" r="5" fill="#FF5C72"/>"##.to_owned()
    } else {
        String::new()
    };

    let body = match input.visual.template {
        TemplateKind::IconLabel | TemplateKind::CustomSvg => {
            let icon_y = if subtitle.is_empty() { 26 } else { 20 };
            let label_y = if subtitle.is_empty() { 114 } else { 104 };
            let sub_svg = if subtitle.is_empty() {
                String::new()
            } else {
                format!(
                    r#"<text x="72" y="126" text-anchor="middle" font-family="{font}" font-size="14" font-weight="600" fill="{sub}">{subtitle}</text>"#,
                    sub = p.subtext,
                )
            };
            format!(
                r#"<g transform="translate(46,{icon_y}) scale(2.16)">{icon_paths}</g>
                   <text x="72" y="{label_y}" text-anchor="middle" font-family="{font}" font-size="18" font-weight="700" fill="{txt}">{label}</text>
                   {sub_svg}"#,
                txt = p.text,
            )
        }

        TemplateKind::Toggle => {
            let is_on = input
                .runtime
                .is_on
                .unwrap_or(input.runtime.state == ButtonStateKind::Active);
            let pill_text = if input.runtime.state == ButtonStateKind::Offline {
                "OFFLINE"
            } else if is_on {
                "ON"
            } else {
                "OFF"
            };
            let knob_cx = if is_on { 90 } else { 54 };
            let track_fill = if is_on { &p.accent } else { "#2D3344" };
            let status_txt = if subtitle.is_empty() {
                pill_text.to_owned()
            } else {
                subtitle
            };
            format!(
                r#"<g transform="translate(52,18) scale(1.66)">{icon_paths}</g>
                   <rect x="38" y="64" width="68" height="28" rx="14" fill="{track_fill}" fill-opacity="0.32" stroke="{track_fill}" stroke-width="2"/>
                   <circle cx="{knob_cx}" cy="78" r="10" fill="{txt}"/>
                   <text x="72" y="112" text-anchor="middle" font-family="{font}" font-size="16" font-weight="700" fill="{txt}">{label}</text>
                   <text x="72" y="130" text-anchor="middle" font-family="{font}" font-size="12" font-weight="700" fill="{acc}">{status_txt}</text>"#,
                txt = p.text,
                acc = p.accent,
            )
        }

        TemplateKind::Counter => {
            let raw_val = input
                .runtime
                .primary_value
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("0");
            let val = xml_escape(&clip_label(raw_val, 8));
            let val_size = if raw_val.chars().count() <= 4 {
                44
            } else if raw_val.chars().count() <= 6 {
                34
            } else {
                26
            };
            format!(
                r#"<g transform="translate(14,14) scale(1.05)">{icon_paths}</g>
                   <text x="72" y="84" text-anchor="middle" font-family="{font}" font-size="{val_size}" font-weight="800" fill="{txt}">{val}</text>
                   <text x="72" y="114" text-anchor="middle" font-family="{font}" font-size="15" font-weight="700" fill="{sub}">{label}</text>
                   <text x="72" y="131" text-anchor="middle" font-family="{font}" font-size="12" font-weight="600" fill="{acc}">{subtitle}</text>"#,
                txt = p.text,
                sub = p.subtext,
                acc = p.accent,
            )
        }

        TemplateKind::Progress => {
            let pct = input.runtime.progress.unwrap_or(0.0).clamp(0.0, 1.0);
            let bar_w = (108.0 * pct).round().max(6.0);
            let val = input
                .runtime
                .primary_value
                .clone()
                .unwrap_or_else(|| format!("{}%", (pct * 100.0).round() as u32));
            let val = xml_escape(&clip_label(&val, 10));
            format!(
                r##"<g transform="translate(54,16) scale(1.5)">{icon_paths}</g>
                   <text x="72" y="76" text-anchor="middle" font-family="{font}" font-size="22" font-weight="800" fill="{txt}">{val}</text>
                   <rect x="18" y="88" width="108" height="14" rx="7" fill="#2A3040"/>
                   <rect x="18" y="88" width="{bar_w}" height="14" rx="7" fill="{acc}"/>
                   <text x="72" y="124" text-anchor="middle" font-family="{font}" font-size="15" font-weight="700" fill="{sub}">{label}</text>"##,
                txt = p.text,
                acc = p.accent,
                sub = p.subtext,
            )
        }
    };

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{bg1}"/>
      <stop offset="100%" stop-color="{bg2}"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="140" height="140" rx="22" fill="url(#bg)" stroke="{brd}" stroke-width="3"/>
  {offline_banner}
  {badge_svg}
  {body}
</svg>"##,
        bg1 = p.bg_start,
        bg2 = p.bg_end,
        brd = p.border,
    )
}
