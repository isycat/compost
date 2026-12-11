mod coverage;

use std::collections::VecDeque;

use compost_windows_glyf::WindowsHinting;
use skrifa::{
    instance::{LocationRef, Size},
    outline::{
        DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target,
    },
    FontRef, GlyphId, MetadataProvider,
};
use swash::{scale::image::Image, zeno::Placement};
use tiny_skia::{FillRule, Mask, PathBuilder, Transform};

use crate::{windows_smoothing::Smoothing, CacheKey, CacheKeyFlags, Font};

#[derive(Default)]
pub(crate) struct Masks {
    faces: VecDeque<(swash::CacheKey, Option<Smoothing>)>,
    sizes: VecDeque<(swash::CacheKey, u32, Hinter)>,
}

enum Hinter {
    TrueType(WindowsHinting),
    Other(HintingInstance),
}

impl Masks {
    pub(crate) fn image(&mut self, font: &Font, index: u32, key: CacheKey) -> Option<Image> {
        let size = f32::from_bits(key.font_size_bits);
        if !size.is_finite()
            || size <= 0.0
            || key
                .flags
                .intersects(CacheKeyFlags::FAKE_ITALIC | CacheKeyFlags::PIXEL_FONT)
        {
            return None;
        }
        let face = font.as_swash().key;
        let font = FontRef::from_index(font.data(), index).ok()?;
        let profile = if let Some((_, profile)) = self.faces.iter().find(|(id, _)| *id == face) {
            profile
        } else {
            if self.faces.len() == 16 {
                self.faces.pop_front();
            }
            self.faces.push_back((face, Smoothing::new(&font)));
            &self.faces.back()?.1
        };
        let profile = profile.as_ref()?;
        let symmetric = profile.symmetric(size);
        let id = GlyphId::new(u32::from(key.glyph_id));
        let mut pen = Pen(PathBuilder::new());
        if key.flags.contains(CacheKeyFlags::DISABLE_HINTING) || !profile.grid_fit(size) {
            font.outline_glyphs()
                .get(id)?
                .draw(
                    DrawSettings::unhinted(Size::new(size), LocationRef::default()),
                    &mut pen,
                )
                .ok()?;
        } else {
            let hint = if let Some((_, _, hint)) = self
                .sizes
                .iter_mut()
                .find(|(id, bits, _)| *id == face && *bits == key.font_size_bits)
            {
                hint
            } else {
                let hint = if let Some(hint) = WindowsHinting::new(&font, size, symmetric) {
                    Hinter::TrueType(hint)
                } else {
                    Hinter::Other(
                        HintingInstance::new(
                            &font.outline_glyphs(),
                            Size::new(size),
                            LocationRef::default(),
                            HintingOptions {
                                engine: Engine::Interpreter,
                                target: Target::Smooth {
                                    mode: SmoothMode::Normal,
                                    symmetric_rendering: symmetric,
                                    preserve_linear_metrics: true,
                                },
                            },
                        )
                        .ok()?,
                    )
                };
                if self.sizes.len() == 16 {
                    self.sizes.pop_front();
                }
                self.sizes.push_back((face, key.font_size_bits, hint));
                &mut self.sizes.back_mut()?.2
            };
            match hint {
                Hinter::TrueType(hint) => hint.draw(&font, id, &mut pen)?,
                Hinter::Other(hint) => {
                    font.outline_glyphs().get(id)?.draw(&*hint, &mut pen).ok()?;
                }
            }
        }
        let Some(path) = pen.0.finish() else {
            return Some(Image::new());
        };
        let bounds = path.bounds();
        let x = key.x_bin.as_float();
        let y = key.y_bin.as_float();
        let left = (bounds.left() + x).floor() as i32;
        let top = (bounds.top() + y).floor() as i32;
        let width = ((bounds.right() + x).ceil() as i32).checked_sub(left)? as u32;
        let height = ((bounds.bottom() + y).ceil() as i32).checked_sub(top)? as u32;
        if width == 0 || height == 0 {
            return Some(Image::new());
        }
        if width > 512 || height > 512 || width * height > 32768 {
            return None;
        }
        let (sx, sy) = if symmetric { (4, 4) } else { (8, 1) };
        let mut image = Image::new();
        image.placement = Placement {
            left,
            top: top.checked_neg()?,
            width,
            height,
        };
        let offset = tiny_skia::Point::from_xy(x - left as f32, y - top as f32);
        if let Some(data) = coverage::raster(
            &path,
            width as usize,
            height as usize,
            offset,
            sx as usize,
            sy as usize,
        ) {
            image.data = data;
            return Some(image);
        }
        let mut mask = Mask::new(width * sx, height * sy)?;
        mask.fill_path(
            &path,
            FillRule::Winding,
            false,
            Transform::from_row(
                sx as f32,
                0.0,
                0.0,
                sy as f32,
                (x - left as f32) * sx as f32,
                (y - top as f32) * sy as f32,
            ),
        );
        image.data = if symmetric {
            resolve::<4, 4>(&mask)
        } else {
            resolve::<8, 1>(&mask)
        };
        Some(image)
    }
}

fn resolve<const X: usize, const Y: usize>(mask: &Mask) -> Vec<u8> {
    let stride = mask.width() as usize;
    let mut pixels = Vec::with_capacity(mask.data().len() / (X * Y));
    for band in mask.data().chunks_exact(stride * Y) {
        for x in (0..stride).step_by(X) {
            let mut sum = 0u32;
            for y in 0..Y {
                let i = y * stride + x;
                sum += band[i..i + X].iter().map(|&v| u32::from(v)).sum::<u32>();
            }
            pixels.push(((sum + (X * Y / 2) as u32) / (X * Y) as u32) as u8);
        }
    }
    pixels
}

struct Pen(PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }
    fn quad_to(&mut self, x: f32, y: f32, end_x: f32, end_y: f32) {
        self.0.quad_to(x, -y, end_x, -end_y);
    }
    fn curve_to(&mut self, x: f32, y: f32, x2: f32, y2: f32, end_x: f32, end_y: f32) {
        self.0.cubic_to(x, -y, x2, -y2, end_x, -end_y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontSystem, SwashCache};

    #[cfg(windows)]
    #[test]
    fn size_range_deltas_preserve_windows_glyph_placement_at_each_horizontal_phase() {
        let directory = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let mut db = fontdb::Database::new();
        db.load_font_file(directory.join("Fonts/segoeui.ttf"))
            .unwrap();
        let id = db.faces().next().unwrap().id;
        let mut system = FontSystem::new_with_locale_and_db("en".to_owned(), db);
        let font = system.get_font(id, fontdb::Weight::NORMAL).unwrap();
        let info = system.db().face(id).unwrap();
        let native = crate::directwrite::Face::new(info, font.data()).unwrap();
        let mut portable = Masks::default();
        let ink = |image: Image| {
            let bounds = image.placement;
            image
                .data
                .into_iter()
                .enumerate()
                .filter_map(|(i, value)| {
                    let i = i as i32;
                    let width = bounds.width as i32;
                    (value != 0).then(|| (bounds.left + i % width, i / width - bounds.top, value))
                })
                .collect::<Vec<_>>()
        };
        for size in [21.0, 24.0] {
            for phase in [0.0, 0.25, 0.5, 0.75] {
                let (key, _, _) = CacheKey::new(
                    id,
                    font.as_swash().charmap().map(','),
                    size,
                    (phase, 0.0),
                    fontdb::Weight::NORMAL,
                    CacheKeyFlags::empty(),
                );
                let expected = ink(native.image(key).unwrap());
                assert!(!expected.is_empty());
                assert_eq!(
                    ink(portable.image(&font, info.index, key).unwrap()),
                    expected
                );
            }
        }
    }

    #[test]
    fn a_quarter_pixel_shift_moves_coverage_across_a_hinted_stem() {
        let mut db = fontdb::Database::new();
        db.load_font_data(include_bytes!("../fonts/FiraMono-Medium.ttf").to_vec());
        let id = db.faces().next().unwrap().id;
        let mut system =
            FontSystem::new_with_locale_and_db("en".to_owned(), db).with_windows_grayscale();
        let font = system.get_font(id, fontdb::Weight::MEDIUM).unwrap();
        let glyph = font.as_swash().charmap().map('I');
        let mut cache = SwashCache::new();
        for (phase, expected) in [(0.0, [64, 255, 255, 128]), (0.25, [0, 255, 255, 191])] {
            let (key, _, _) = CacheKey::new(
                id,
                glyph,
                24.0,
                (phase, 0.0),
                fontdb::Weight::MEDIUM,
                CacheKeyFlags::empty(),
            );
            let image = cache.get_image(&mut system, key).as_ref().unwrap();
            let p = image.placement;
            let row = ((p.top - 9) as u32 * p.width) as usize;
            let start = row + (5 - p.left) as usize;
            assert_eq!(image.data[start..start + 4], expected);
        }
    }
}
