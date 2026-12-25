use std::{cell::RefCell, collections::VecDeque, time::Duration};

use compost_ui::{Color, RuntimeSession, time::Instant};
use glyphon::{CacheKey, FontSystem, SwashCache, SwashContent};
use tiny_skia::{Point, Transform};

use crate::image::ImageData;

use super::MeasuredText;

mod field;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GlyphPlacement {
    pub origin: [f32; 2],
    pub axis_x: [f32; 2],
    pub axis_y: [f32; 2],
    pub adjustment: [f32; 2],
}

#[derive(Clone, Debug)]
pub(crate) struct DistanceGlyph {
    pub image: crate::pipelines::image::command::ImageCommand,
    pub placement: GlyphPlacement,
}

impl compost_ui::render::DrawCommand for DistanceGlyph {
    fn supports_partial_redraw(&self) -> bool {
        true
    }
    fn supports_rotation(&self) -> bool {
        true
    }
    fn supports_circular_clip(&self) -> bool {
        true
    }
    fn apply_opacity(&mut self, opacity: f32) {
        self.image.apply_opacity(opacity);
    }
}

#[derive(Clone)]
struct Field {
    mask: ImageData,
    left: i32,
    top: i32,
}

#[derive(Default)]
struct Fields {
    revision: u32,
    masks: VecDeque<(CacheKey, Field, Instant)>,
    bytes: usize,
}

impl Fields {
    fn evict_oldest(&mut self) {
        if let Some((_, entry, _)) = self.masks.pop_back() {
            self.bytes -= entry.mask.data.len();
        }
    }

    fn expire(&mut self, now: Instant) {
        while self
            .masks
            .back()
            .is_some_and(|(_, _, last)| now.duration_since(*last) >= Duration::from_secs(30))
        {
            self.evict_oldest();
        }
    }

    fn get(&mut self, fonts: &mut FontSystem, key: CacheKey, now: Instant) -> Option<Field> {
        if let Some(i) = self.masks.iter().position(|(k, _, _)| *k == key) {
            let mut item = self.masks.remove(i)?;
            item.2 = now;
            let result = item.1.clone();
            self.masks.push_front(item);
            return Some(result);
        }
        let raw = SwashCache::new().get_image_uncached(fonts, key)?;
        if raw.content != SwashContent::Mask
            || raw.placement.width == 0
            || raw.placement.height == 0
        {
            return None;
        }
        let width = usize::try_from(raw.placement.width).ok()?;
        let height = usize::try_from(raw.placement.height).ok()?;
        if width > 512 || height > 512 {
            return None;
        }
        let field = field::glyph_field(&raw.data, width, height);
        let width = width as u32 + 8;
        let height = height as u32 + 8;
        let bytes = field.len() * 4;
        let data = field
            .into_iter()
            .flat_map(|v| [v, v, v, 255])
            .collect::<Vec<_>>();
        let result = Field {
            mask: ImageData::from_rgba(data, width, height),
            left: raw.placement.left - 4,
            top: -raw.placement.top - 4,
        };
        while self.bytes + bytes > 4 * 1024 * 1024 || self.masks.len() >= 256 {
            self.evict_oldest();
        }
        self.bytes += bytes;
        self.masks.push_front((key, result.clone(), now));
        Some(result)
    }
}

fn adjustment(ink: Color) -> [f32; 2] {
    // The mask table crosses half coverage at a different distance for each ink luminance.
    const ENCODED: [f32; 8] = [
        0.16246692,
        0.11966420,
        0.06529217,
        0.00679822,
        -0.05480726,
        -0.12723012,
        -0.20432011,
        -0.28877045,
    ];
    const LINEAR: [f32; 8] = [
        -0.10478323,
        -0.09020332,
        -0.07588433,
        -0.06178612,
        -0.04441267,
        -0.03066444,
        -0.01360146,
        0.,
    ];
    let luma = 0.2126 * ink.r + 0.7152 * ink.g + 0.0722 * ink.b;
    let gray = Color::new(luma, luma, luma, 1.).to_srgba8()[0];
    let level = usize::from(gray >> 5);
    [ENCODED[level], LINEAR[level]]
}

pub(super) fn commands(
    text: &MeasuredText,
    transform: Transform,
    ink: Color,
    size: tiny_skia::IntSize,
) -> Option<Vec<DistanceGlyph>> {
    use crate::{
        image::FilterQuality, image_vector::TintMode, pipelines::image::command::ImageCommand,
        pipelines::text::pipeline::shaping_fonts,
    };
    let mut out = Vec::new();
    let scale_x = (transform.sx + transform.sy).hypot(transform.kx - transform.ky);
    let scale_y = (transform.sx - transform.sy).hypot(transform.kx + transform.ky);
    let max_scale = (scale_x + scale_y) * 0.5;
    let maximum_size = if cfg!(target_os = "android") {
        384.0
    } else if cfg!(target_os = "macos") {
        256.0
    } else {
        324.0
    };
    let buffer = text.data.selection_layout();
    if !buffer.layout_runs().all(|run| {
        run.glyphs.iter().all(|g| {
            g.color_opt.is_none() && (162.0..=maximum_size).contains(&(g.font_size * max_scale))
        })
    }) {
        return None;
    }
    let mut fonts = shaping_fonts();
    let session = RuntimeSession::current()?;
    let fields = session.resource::<RefCell<Fields>>();
    let mut fields = fields.borrow_mut();
    let revision = crate::pipelines::text::pipeline::font_revision();
    if fields.revision != revision {
        *fields = Fields {
            revision,
            ..Fields::default()
        };
    }
    let now = Instant::now();
    fields.expire(now);
    let adjustment = adjustment(ink);
    for (run, baseline) in buffer.layout_runs().zip(&text.paint_baselines) {
        for glyph in run.glyphs {
            let physical = glyph.physical((0., *baseline), 1.);
            let strike = if cfg!(target_os = "macos") && glyph.font_size * max_scale > 162.0 {
                256.0
            } else {
                162.0
            };
            let key = CacheKey::new(
                physical.cache_key.font_id,
                physical.cache_key.glyph_id,
                strike,
                (0., 0.),
                physical.cache_key.font_weight,
                physical.cache_key.flags,
            )
            .0;
            let Some(field) = fields.get(&mut fonts, key, now) else {
                if run
                    .text
                    .get(glyph.start..glyph.end)
                    .is_some_and(|s| s.chars().all(char::is_whitespace))
                {
                    continue;
                }
                return None;
            };
            let ratio = glyph.font_size / strike;
            let px = glyph.x + glyph.font_size * glyph.x_offset + ratio * field.left as f32;
            let py = physical.y as f32 + ratio * field.top as f32;
            let w = ratio * field.mask.width as f32;
            let h = ratio * field.mask.height as f32;
            let mut corners = [
                Point::from_xy(px, py),
                Point::from_xy(px + w, py),
                Point::from_xy(px, py + h),
                Point::from_xy(px + w, py + h),
            ];
            transform.map_points(&mut corners);
            if corners.iter().any(|p| {
                p.x < 0. || p.y < 0. || p.x > size.width() as f32 || p.y > size.height() as f32
            }) {
                return None;
            }
            let [origin, right, bottom, _] = corners;
            let placement = GlyphPlacement {
                origin: [origin.x, origin.y],
                axis_x: [right.x - origin.x, right.y - origin.y],
                axis_y: [bottom.x - origin.x, bottom.y - origin.y],
                adjustment,
            };
            out.push(DistanceGlyph {
                image: ImageCommand {
                    data: field.mask,
                    tint: Some((ink, TintMode::Solid)),
                    filter_quality: FilterQuality::Low,
                    opacity: 1.,
                },
                placement,
            });
        }
    }
    (!out.is_empty()).then_some(out)
}
