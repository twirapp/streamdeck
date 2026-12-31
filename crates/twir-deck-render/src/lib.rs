//! Pure-Rust SVG → PNG/JPEG button renderer (`resvg` + `tiny-skia` + `image`)
//! with fontdb initialization and content-hash frame caching.

pub mod icons;
pub mod templates;

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use image::{ImageFormat as ImgFormat, RgbaImage};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree, fontdb};
use thiserror::Error;
use twir_deck_core::slot::{ButtonFrame, ButtonRenderInput, ImageFormat};

const MAX_CACHE_ENTRIES: usize = 256;

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("SVG parsing error: {0}")]
    SvgParse(#[from] resvg::usvg::Error),

    #[error("invalid render target size: {0}")]
    InvalidSize(u32),

    #[error("PNG/JPEG encoding error: {0}")]
    ImageEncode(#[from] image::ImageError),
}

pub type Result<T> = std::result::Result<T, RenderError>;

/// Reusable, thread-safe SVG button renderer with loaded system fonts and frame cache.
#[derive(Clone)]
pub struct ButtonRenderer {
    fontdb: Arc<fontdb::Database>,
    cache: Arc<Mutex<HashMap<[u8; 32], ButtonFrame>>>,
}

impl Default for ButtonRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl ButtonRenderer {
    /// Initializes the renderer and loads available system fonts once.
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Self {
            fontdb: Arc::new(db),
            cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Renders a [`ButtonRenderInput`] into a cached [`ButtonFrame`].
    pub fn render(&self, input: &ButtonRenderInput) -> Result<ButtonFrame> {
        let hash = input.state_hash();
        if let Ok(guard) = self.cache.lock()
            && let Some(cached) = guard.get(&hash)
        {
            return Ok(cached.clone());
        }

        let svg = templates::build_svg(input);
        let size = input.capabilities.pixel_size.clamp(32, 512);
        let frame = self.render_svg_str(&svg, size, input.capabilities.image_format, hash)?;

        if let Ok(mut guard) = self.cache.lock() {
            if guard.len() >= MAX_CACHE_ENTRIES {
                guard.clear();
            }
            guard.insert(hash, frame.clone());
        }

        Ok(frame)
    }

    /// Renders raw SVG markup directly to a PNG or 180°-rotated JPEG [`ButtonFrame`].
    pub fn render_svg_str(
        &self,
        svg_markup: &str,
        size: u32,
        format: ImageFormat,
        hash: [u8; 32],
    ) -> Result<ButtonFrame> {
        if size == 0 {
            return Err(RenderError::InvalidSize(size));
        }

        let mut opts = Options {
            fontdb: Arc::clone(&self.fontdb),
            ..Options::default()
        };
        opts.font_family = "DejaVu Sans".into();

        let tree = Tree::from_str(svg_markup, &opts)?;
        let mut pixmap = Pixmap::new(size, size).ok_or(RenderError::InvalidSize(size))?;

        let svg_size = tree.size();
        let sx = size as f32 / svg_size.width().max(1.0);
        let sy = size as f32 / svg_size.height().max(1.0);
        let transform = Transform::from_scale(sx, sy);

        resvg::render(&tree, transform, &mut pixmap.as_mut());

        // tiny-skia stores premultiplied RGBA; un-premultiply before encoding.
        let mut rgba = pixmap.take();
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = px[3];
            if a > 0 && a < 255 {
                let af = f32::from(a) / 255.0;
                px[0] = (f32::from(px[0]) / af).min(255.0) as u8;
                px[1] = (f32::from(px[1]) / af).min(255.0) as u8;
                px[2] = (f32::from(px[2]) / af).min(255.0) as u8;
            }
        }

        let img = RgbaImage::from_raw(size, size, rgba).ok_or(RenderError::InvalidSize(size))?;

        let (bytes, mime) = match format {
            ImageFormat::Png => {
                let mut cursor = Cursor::new(Vec::new());
                img.write_to(&mut cursor, ImgFormat::Png)?;
                (cursor.into_inner(), "image/png")
            }
            ImageFormat::JpegRotated180 => {
                let rotated = image::imageops::rotate180(&img);
                let rgb = image::DynamicImage::ImageRgba8(rotated).into_rgb8();
                let mut cursor = Cursor::new(Vec::new());
                rgb.write_to(&mut cursor, ImgFormat::Jpeg)?;
                (cursor.into_inner(), "image/jpeg")
            }
        };

        let data_uri = format!("data:{mime};base64,{}", STANDARD.encode(&bytes));

        Ok(ButtonFrame {
            hash,
            format,
            width: size,
            height: size,
            bytes,
            data_uri,
        })
    }

    pub fn cache_len(&self) -> usize {
        self.cache.lock().map(|g| g.len()).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use twir_deck_core::slot::{
        ButtonStateKind, ButtonVisualConfig, SlotCapabilities, SlotRuntimeState, TemplateKind,
    };

    use super::*;

    fn sample_input(template: TemplateKind, state: ButtonStateKind) -> ButtonRenderInput {
        let mut vars = BTreeMap::new();
        vars.insert("stats.viewers".into(), "321".into());
        vars.insert("brb.status".into(), "5m".into());

        ButtonRenderInput {
            visual: ButtonVisualConfig {
                template,
                icon: "clock".into(),
                label: "BRB {{brb.status}}".into(),
                subtitle: "Viewers: {{stats.viewers}}".into(),
                badge: "LIVE".into(),
                font_family: None,
                custom_svg: None,
                states: BTreeMap::new(),
            },
            runtime: SlotRuntimeState {
                state,
                vars,
                progress: Some(0.65),
                primary_value: Some("321".into()),
                is_on: Some(state == ButtonStateKind::Active),
            },
            capabilities: SlotCapabilities {
                pixel_size: 144,
                supports_dial: false,
                image_format: ImageFormat::Png,
            },
        }
    }

    #[test]
    fn renders_all_templates_to_valid_png_and_caches_frames() {
        let renderer = ButtonRenderer::new();

        for template in [
            TemplateKind::IconLabel,
            TemplateKind::Toggle,
            TemplateKind::Counter,
            TemplateKind::Progress,
        ] {
            for state in [
                ButtonStateKind::Idle,
                ButtonStateKind::Active,
                ButtonStateKind::Offline,
            ] {
                let input = sample_input(template, state);
                let frame = renderer.render(&input).unwrap();
                assert_eq!(frame.width, 144);
                assert_eq!(frame.height, 144);
                // PNG magic bytes
                assert_eq!(&frame.bytes[..8], b"\x89PNG\r\n\x1a\n");
                assert!(frame.data_uri.starts_with("data:image/png;base64,"));
            }
        }

        let before = renderer.cache_len();
        let again = renderer
            .render(&sample_input(TemplateKind::Toggle, ButtonStateKind::Active))
            .unwrap();
        assert_eq!(renderer.cache_len(), before);
        assert_eq!(&again.bytes[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn renders_rotated_jpeg_for_direct_hid_compatibility() {
        let renderer = ButtonRenderer::new();
        let mut input = sample_input(TemplateKind::Counter, ButtonStateKind::Active);
        input.capabilities.pixel_size = 105;
        input.capabilities.image_format = ImageFormat::JpegRotated180;

        let frame = renderer.render(&input).unwrap();
        assert_eq!(frame.width, 105);
        assert_eq!(frame.height, 105);
        // JPEG SOI marker
        assert_eq!(&frame.bytes[..2], &[0xFF, 0xD8]);
        assert!(frame.data_uri.starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn interpolates_templates_and_escapes_xml() {
        let mut vars = BTreeMap::new();
        vars.insert("song.title".into(), "Rock & Roll <Live>".into());
        let interpolated = templates::interpolate("Now: {{song.title}} {{missing}}", &vars);
        assert_eq!(interpolated, "Now: Rock & Roll <Live> ");
        assert_eq!(
            templates::xml_escape(&interpolated),
            "Now: Rock &amp; Roll &lt;Live&gt; "
        );
    }

    #[test]
    fn all_builtin_icons_render_to_valid_png() {
        let renderer = ButtonRenderer::new();
        for &icon in icons::available_icons() {
            let mut input = sample_input(TemplateKind::IconLabel, ButtonStateKind::Idle);
            input.visual.icon = icon.to_owned();
            input.visual.label = icon.to_owned();
            let frame = renderer
                .render(&input)
                .unwrap_or_else(|err| panic!("icon '{icon}' failed to render: {err}"));
            assert_eq!(&frame.bytes[..8], b"\x89PNG\r\n\x1a\n", "icon '{icon}'");
        }
        assert!(!icons::available_icons().contains(&"bot"));
    }
}
