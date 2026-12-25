use std::{
    cell::RefCell,
    collections::VecDeque,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    rc::Rc,
};

use compost_ui::{Color, Dp, RuntimeSession, RuntimeSessionId};
use glyphon::{
    CacheKey, Command, FontSystem, SwashCache, SwashContent, SwashImage, TextMaskTable,
    cosmic_text::{CacheKeyFlags, LayoutGlyph, Mask, Origin},
};
use smallvec::SmallVec;
use tiny_skia::{
    ColorU8, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    Stroke, Transform,
};

use crate::{
    pipelines::text::{
        command::TextConstraint,
        font_metrics::LineFaces,
        pipeline::{
            TextData, TextFormat, TextLineLimit, TextMeasureInfo, color_to_glyphon, font_revision,
            shaping_fonts, shared_leading,
        },
        spans::{self, TextSpan},
    },
    text_style::TextStyle,
};

/// Retains recently measured canvas paragraphs for reuse across paints.
pub struct TextMeasurer {
    cache: RefCell<MeasurementCache>,
    kept: usize,
}

impl Default for TextMeasurer {
    fn default() -> Self {
        Self::keeping(8)
    }
}

#[derive(Default)]
struct MeasurementCache {
    fonts: Option<(RuntimeSessionId, u32)>,
    /// Each under a hash of its text, the last used first.
    paragraphs: VecDeque<(u64, Rc<MeasuredText>)>,
}

impl TextMeasurer {
    /// Keeps the last `paragraphs` measured ones, rather than the 8 of [`default`](Self::default).
    pub fn keeping(paragraphs: usize) -> Self {
        Self {
            cache: RefCell::default(),
            kept: paragraphs.max(1),
        }
    }

    /// Shapes text at the active density and reuses measurements while its fonts are current.
    pub fn measure(&self, text: &str, size: Dp, weight: u16) -> Rc<MeasuredText> {
        self.measure_format(
            text,
            size,
            TextFormat::new(size, size, weight, Dp::ZERO, None),
            None,
            None,
            &[],
        )
    }

    /// Shapes text in a style at the active density, and reuses measurements while the fonts are
    /// current. A style without a line height uses its fonts' natural one.
    pub fn measure_style(&self, text: &str, style: TextStyle) -> Rc<MeasuredText> {
        self.measure_format(
            text,
            style.font_size,
            natural_format(style),
            style.line_height,
            None,
            &[],
        )
    }

    /// [`measure_style`](Self::measure_style) on one line, which ends in an ellipsis where it is wider than
    /// `max_width` pixels.
    pub fn measure_line(&self, text: &str, style: TextStyle, max_width: f32) -> Rc<MeasuredText> {
        self.measure_format(
            text,
            style.font_size,
            natural_format(style),
            style.line_height,
            Some(max_width),
            &[],
        )
    }

    /// Shapes one line whose `spans` have styles of their own, which ends in an ellipsis where it is wider than
    /// `max_width` pixels. Letters without a color of their own take the ink they are drawn in; backgrounds and
    /// underlines are not drawn.
    pub fn measure_spans(
        &self,
        text: &str,
        spans: &[TextSpan],
        style: TextStyle,
        max_width: Option<f32>,
    ) -> Rc<MeasuredText> {
        self.measure_format(
            text,
            style.font_size,
            natural_format(style),
            style.line_height,
            // Without a width the line has as much room as it wants.
            Some(max_width.unwrap_or(f32::INFINITY)),
            spans,
        )
    }

    fn measure_format(
        &self,
        text: &str,
        size: Dp,
        format: TextFormat,
        line_height: Option<Dp>,
        max_width: Option<f32>,
        spans: &[TextSpan],
    ) -> Rc<MeasuredText> {
        let session = RuntimeSession::current().expect("canvas text requires an active UI session");
        let fonts = (session.identity(), font_revision());
        let mut cache = self.cache.borrow_mut();
        if cache.fonts != Some(fonts) {
            cache.paragraphs.clear();
            cache.fonts = Some(fonts);
        }
        let hash = {
            let mut hasher = DefaultHasher::new();
            text.hash(&mut hasher);
            hasher.finish()
        };
        let entry = if let Some(position) = cache.paragraphs.iter().position(|(of, entry)| {
            *of == hash
                && entry.max_width == max_width
                && entry.line_height == line_height
                && entry.data.matches_text(text, format)
                && **entry.data.spans() == *spans
        }) {
            cache
                .paragraphs
                .remove(position)
                .expect("matched paragraph")
                .1
        } else {
            if cache.paragraphs.len() == self.kept {
                cache.paragraphs.pop_back();
            }
            Rc::new(MeasuredText::with_format(
                text,
                size,
                format,
                line_height,
                max_width,
                spans,
            ))
        };
        cache.paragraphs.push_front((hash, Rc::clone(&entry)));
        entry
    }
}

fn natural_format(style: TextStyle) -> TextFormat {
    TextFormat::from(TextStyle {
        line_height: Some(style.font_size),
        ..style
    })
}

/// Text shaped using the session fonts and density.
#[derive(Clone)]
pub struct MeasuredText {
    pub(super) data: TextData,
    pub(super) paint_baselines: SmallVec<[f32; 2]>,
    metrics: TextMeasureInfo,
    line_height: Option<Dp>,
    max_width: Option<f32>,
}

impl MeasuredText {
    pub(super) fn shares_layout(&self, other: &Self) -> bool {
        self.data.shares_layout(&other.data) && self.paint_baselines == other.paint_baselines
    }

    pub(super) fn short_line(&self) -> bool {
        let lines = &self.data.selection_layout().lines;
        lines.len() == 1 && lines[0].text().len() <= 256
    }

    /// Shapes an unconstrained paragraph using its fonts' natural line heights.
    pub fn new(text: &str, size: Dp, weight: u16) -> Self {
        Self::with_format(
            text,
            size,
            TextFormat::new(size, size, weight, Dp::ZERO, None),
            None,
            None,
            &[],
        )
    }

    /// Shapes an unconstrained paragraph in a style, whose fonts' natural line heights stand in for a missing one.
    pub fn with_style(text: &str, style: TextStyle) -> Self {
        Self::with_format(
            text,
            style.font_size,
            natural_format(style),
            style.line_height,
            None,
            &[],
        )
    }

    fn with_format(
        text: &str,
        size: Dp,
        format: TextFormat,
        line_height: Option<Dp>,
        max_width: Option<f32>,
        spans: &[TextSpan],
    ) -> Self {
        spans::prepare(text, format.family(), spans);
        let data = TextData::shape_spans(
            text.into(),
            spans.into(),
            Color::WHITE,
            format,
            TextConstraint {
                max_width: max_width.filter(|width| width.is_finite()),
                max_height: None,
                single_line: max_width.is_some(),
            },
            TextLineLimit::default(),
        );
        let mut metrics = data.measure_info();
        let line_room = line_height.map(|line| line.to_pixels_f32());
        let buffer = data.selection_layout();
        let mut fonts = shaping_fonts();
        let mut faces = LineFaces::default();
        let mut default_extents = None;
        let mut paint_baselines = SmallVec::new();
        let mut height = 0.0;
        metrics.first_baseline = 0.0;
        metrics.last_baseline = 0.0;
        for line in buffer
            .lines
            .iter()
            .flat_map(|line| line.layout_opt().into_iter().flatten())
        {
            let mut ascent = 0.0_f32;
            let mut descent = 0.0_f32;
            let led = |above: f32, below: f32| {
                let leading = line_room.map_or(0.0, |line| shared_leading(line, above, below));
                (above + leading, below + leading)
            };
            faces.for_each(line, &mut fonts, |above, below| {
                let (above, below) = led(above, below);
                ascent = ascent.max(above);
                descent = descent.max(below);
            });
            if ascent + descent == 0.0 {
                let (above, below) = *default_extents.get_or_insert_with(|| {
                    data.natural_font_extents(&mut fonts)
                        .unwrap_or((size.to_pixels_f32(), 0.0))
                });
                (ascent, descent) = led(above, below);
            }
            let first = paint_baselines.is_empty();
            paint_baselines.push(height + ascent.round());
            height += (ascent + descent).round();
            metrics.last_baseline = if text.is_empty() {
                ascent
            } else {
                height - descent
            };
            if first {
                metrics.first_baseline = metrics.last_baseline;
            }
        }
        metrics.size[1] = height as u32;
        if !text.is_empty() {
            metrics.size[0] = metrics.size[0].max(1);
        }
        Self {
            data,
            paint_baselines,
            metrics,
            line_height,
            max_width,
        }
    }

    /// Returns pixel dimensions and first and last baselines.
    pub fn metrics(&self) -> TextMeasureInfo {
        self.metrics
    }

    pub(super) fn draw(&self, surface: &mut Pixmap, transform: Transform, ink: Color) {
        let mut fonts = shaping_fonts();
        let session = RuntimeSession::current().expect("canvas text requires an active UI session");
        let coverage = session.resource::<TextMaskTable>();
        let mut cache = SwashCache::new();
        let paragraph_ink = color_to_glyphon(ink);
        let ink_of = |glyph: &LayoutGlyph| glyph.color_opt.unwrap_or(paragraph_ink);
        let transformed = transform.has_scale() || transform.has_skew();
        let buffer = self.data.selection_layout();
        for (run, baseline) in buffer.layout_runs().zip(&self.paint_baselines) {
            if !transformed {
                // Letters keep their sharpness anywhere: the baseline lies on a whole pixel, and each glyph is drawn
                // at the nearest quarter of one across.
                let origin = (transform.tx, (transform.ty + baseline).round());
                for glyph in run.glyphs {
                    let ink = ink_of(glyph);
                    let physical = glyph.physical(origin, 1.0);
                    let Some(image) = cache.get_image(&mut fonts, physical.cache_key) else {
                        continue;
                    };
                    let Some(bitmap) = glyph_bitmap(image, ink, coverage.for_color(ink)) else {
                        continue;
                    };
                    surface.draw_pixmap(
                        physical.x + image.placement.left,
                        physical.y - image.placement.top,
                        bitmap.as_ref(),
                        &PixmapPaint {
                            opacity: f32::from(ink.a()) / 255.0,
                            ..Default::default()
                        },
                        Transform::identity(),
                        None,
                    );
                }
                continue;
            }
            for glyph in run.glyphs {
                let ink = ink_of(glyph);
                let physical = glyph.physical((0.0, *baseline), 1.0);
                let key = physical.cache_key;
                let x = glyph.x + glyph.font_size * glyph.x_offset;
                let y = baseline + glyph.y - glyph.font_size * glyph.y_offset;
                if let Some(image) =
                    turned_glyph(&mut fonts, &mut cache, key, transform.pre_translate(x, y))
                    && let Some(bitmap) = glyph_bitmap(&image, ink, coverage.for_color(ink))
                {
                    surface.draw_pixmap(
                        image.placement.left,
                        -image.placement.top,
                        bitmap.as_ref(),
                        &PixmapPaint {
                            opacity: f32::from(ink.a()) / 255.0,
                            ..Default::default()
                        },
                        Transform::identity(),
                        None,
                    );
                    continue;
                }
                let Some(image) = cache.get_image(&mut fonts, key) else {
                    continue;
                };
                let Some(bitmap) = glyph_bitmap(image, ink, coverage.for_color(ink)) else {
                    continue;
                };
                let position = transform.pre_translate(
                    physical.x as f32 + image.placement.left as f32,
                    physical.y as f32 - image.placement.top as f32,
                );
                surface.draw_pixmap(
                    0,
                    0,
                    bitmap.as_ref(),
                    &PixmapPaint {
                        quality: FilterQuality::Bilinear,
                        opacity: f32::from(ink.a()) / 255.0,
                        ..Default::default()
                    },
                    position,
                    None,
                );
            }
        }
    }
}

/// Strokes the letters of a paragraph whose top left corner is `reach` pixels into `surface`.
pub(super) fn stroke(data: &TextData, surface: &mut Pixmap, reach: f32, width: f32, ink: Color) {
    let mut fonts = shaping_fonts();
    let mut cache = SwashCache::new();
    let ink = color_to_glyphon(ink);
    let mut paint = Paint::default();
    paint.set_color_rgba8(ink.r(), ink.g(), ink.b(), ink.a());
    let line = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    for run in data.selection_layout().layout_runs() {
        for glyph in run.glyphs {
            let physical = glyph.physical((0.0, run.line_y.round()), 1.0);
            let x = glyph.x + glyph.font_size * glyph.x_offset;
            if let Some(path) = glyph_outline(&mut fonts, &mut cache, physical.cache_key) {
                let at = Transform::from_translate(reach + x, reach + physical.y as f32);
                surface.stroke_path(&path, &paint, &line, at, None);
            }
        }
    }
}

/// A glyph as `transform` turns and scales it, on a quarter of a pixel, and on a whole one across a level or upright
/// baseline.
fn turned_glyph(
    fonts: &mut FontSystem,
    cache: &mut SwashCache,
    key: CacheKey,
    transform: Transform,
) -> Option<SwashImage> {
    let outline = unhinted_outline(fonts, cache, key)?;
    let quarter = |at: f32| (at * 4.0 + 0.5).floor() / 4.0;
    let level = transform.kx == 0.0 && transform.ky == 0.0;
    let upright = transform.sx == 0.0 && transform.sy == 0.0;
    let x = if upright {
        transform.tx.round()
    } else {
        quarter(transform.tx)
    };
    let y = if level {
        transform.ty.round()
    } else {
        quarter(transform.ty)
    };
    // The outline's y goes up, and so does the mask's.
    let turned = glyphon::cosmic_text::Transform::new(
        transform.sx,
        -transform.ky,
        -transform.kx,
        transform.sy,
        x,
        -y,
    );
    let mut image = SwashImage::new();
    (image.data, image.placement) = Mask::new(outline)
        .origin(Origin::BottomLeft)
        .transform(Some(turned))
        // Its top counts from the baseline only once its height is known.
        .inspect(|_, _, _| {})
        .render();
    Some(image)
}

fn glyph_outline(fonts: &mut FontSystem, cache: &mut SwashCache, key: CacheKey) -> Option<Path> {
    let mut path = PathBuilder::new();
    for &command in unhinted_outline(fonts, cache, key)? {
        match command {
            Command::MoveTo(p) => path.move_to(p.x, -p.y),
            Command::LineTo(p) => path.line_to(p.x, -p.y),
            Command::QuadTo(a, b) => path.quad_to(a.x, -a.y, b.x, -b.y),
            Command::CurveTo(a, b, c) => path.cubic_to(a.x, -a.y, b.x, -b.y, c.x, -c.y),
            Command::Close => path.close(),
        }
    }
    path.finish()
}

/// Nothing for a glyph with colours of its own.
fn unhinted_outline<'a>(
    fonts: &mut FontSystem,
    cache: &'a mut SwashCache,
    mut key: CacheKey,
) -> Option<&'a [Command]> {
    let font = fonts.get_font(key.font_id, key.font_weight)?;
    let face = font.as_swash();
    if face.color_palettes().next().is_some() || face.color_strikes().next().is_some() {
        return None;
    }
    key.flags.insert(CacheKeyFlags::DISABLE_HINTING);
    cache.get_outline_commands(fonts, key)
}

fn glyph_bitmap(image: &SwashImage, ink: glyphon::Color, coverage: &[u8; 256]) -> Option<Pixmap> {
    let mut bitmap = Pixmap::new(image.placement.width, image.placement.height)?;
    match image.content {
        SwashContent::Mask => {
            for (pixel, &alpha) in bitmap.pixels_mut().iter_mut().zip(&image.data) {
                *pixel =
                    ColorU8::from_rgba(ink.r(), ink.g(), ink.b(), coverage[usize::from(alpha)])
                        .premultiply();
            }
        }
        SwashContent::Color => {
            for (pixel, rgba) in bitmap
                .pixels_mut()
                .iter_mut()
                .zip(image.data.chunks_exact(4))
            {
                *pixel = ColorU8::from_rgba(rgba[0], rgba[1], rgba[2], rgba[3]).premultiply();
            }
        }
        SwashContent::SubpixelMask => return None,
    }
    Some(bitmap)
}
