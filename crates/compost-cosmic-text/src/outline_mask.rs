//! Glyph masks from outlines as they are, not fitted to the pixel grid: how Linux desktops draw text with subpixel
//! positions, and how every system draws a font that brings no instructions for fitting it.

use skrifa::{
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
    raw::TableProvider,
    FontRef, GlyphId, MetadataProvider,
};
use swash::{
    scale::image::Image,
    zeno::{Command, Fill, Format, Mask, Origin, Vector},
};

use crate::{shape::drawn_size, CacheKey, CacheKeyFlags, Font};

/// Nothing for what has no plain outline, such as a colour glyph.
pub(crate) fn image(font: &Font, index: u32, key: CacheKey) -> Option<Image> {
    let size = drawn_size(f32::from_bits(key.font_size_bits));
    if !size.is_finite()
        || size <= 0.0
        || key
            .flags
            .intersects(CacheKeyFlags::FAKE_ITALIC | CacheKeyFlags::PIXEL_FONT)
    {
        return None;
    }
    let coords = LocationRef::new(font.coords());
    let font = FontRef::from_index(font.data(), index).ok()?;
    if !cfg!(target_os = "linux") && instructs(&font) {
        return None;
    }
    let id = GlyphId::new(u32::from(key.glyph_id));
    if font.color_glyphs().get(id).is_some() || !font.bitmap_strikes().is_empty() {
        return None;
    }
    let mut pen = Pen(Vec::new());
    font.outline_glyphs()
        .get(id)?
        .draw(DrawSettings::unhinted(Size::new(size), coords), &mut pen)
        .ok()?;
    let mut image = Image::new();
    if pen.0.is_empty() {
        return Some(image);
    }
    let offset = Vector::new(key.x_bin.as_float(), key.y_bin.as_float());
    let (data, placement) = Mask::new(pen.0.as_slice())
        .origin(Origin::BottomLeft)
        .format(Format::Alpha)
        .style(Fill::NonZero)
        .offset(offset)
        .render_offset(offset)
        // Its top counts from the baseline only once its height is known.
        .inspect(|_, _, _| {})
        .render();
    image.data = data;
    image.placement = placement;
    Some(image)
}

fn instructs(font: &FontRef<'_>) -> bool {
    font.cff().is_ok()
        || font.cff2().is_ok()
        || font.maxp().is_ok_and(|table| {
            table
                .max_size_of_instructions()
                .is_some_and(|size| size > 0)
        })
}

struct Pen(Vec<Command>);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Command::MoveTo(Vector::new(x, y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Command::LineTo(Vector::new(x, y)));
    }
    fn quad_to(&mut self, x: f32, y: f32, end_x: f32, end_y: f32) {
        self.0.push(Command::QuadTo(
            Vector::new(x, y),
            Vector::new(end_x, end_y),
        ));
    }
    fn curve_to(&mut self, x: f32, y: f32, x2: f32, y2: f32, end_x: f32, end_y: f32) {
        self.0.push(Command::CurveTo(
            Vector::new(x, y),
            Vector::new(x2, y2),
            Vector::new(end_x, end_y),
        ));
    }
    fn close(&mut self) {
        self.0.push(Command::Close);
    }
}
