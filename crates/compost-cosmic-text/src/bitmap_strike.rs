// SPDX-License-Identifier: MIT OR Apache-2.0

//! Pictures a font holds at one size, as those of emoji, drawn at another.

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
#[cfg(all(feature = "no_std", not(feature = "std")))]
use core_maths::CoreFloat;
use swash::{
    scale::{image::Content, image::Image, ScaleContext, Source, StrikeWith},
    zeno::Placement,
    FontRef,
};

/// The colour picture of `glyph` at `size`. Its edges keep their place between pixels: rounded sizes would make it up to
/// a pixel too small.
pub(crate) fn image(
    font: FontRef<'_>,
    context: &mut ScaleContext,
    glyph: u16,
    size: f32,
) -> Option<Image> {
    let strikes = font.color_strikes();
    let held = f32::from(strikes.find_by_nearest_ppem(size as u16, glyph)?.ppem());
    let mut scaler = context.builder(font).size(held).build();
    let whole = scaler.scale_color_bitmap(glyph, StrikeWith::BestFit)?;
    let Placement {
        left,
        top,
        width,
        height,
    } = whole.placement;
    let picture = Picture {
        width: width as usize,
        height: height as usize,
        pixels: whole
            .data
            .chunks_exact(4)
            .map(|pixel| {
                let alpha = f32::from(pixel[3]) / 255.0;
                let [red, green, blue] = [0, 1, 2].map(|at| f32::from(pixel[at]) * alpha);
                [red, green, blue, f32::from(pixel[3])]
            })
            .collect(),
    };
    (width > 0 && height > 0).then(|| picture.drawn(left as f32, top as f32, size / held))
}

/// Premultiplied pixels, by rows.
struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
}

impl Picture {
    /// At half its size, or as it is where a side is one pixel.
    fn halved(self) -> Self {
        let (width, height) = (self.width / 2, self.height / 2);
        if width == 0 || height == 0 {
            return self;
        }
        let mean = |at: usize| {
            let (x, y) = (at % width * 2, at / width * 2);
            let four = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            let four = four.map(|(x, y)| self.pixels[y * self.width + x]);
            core::array::from_fn(|part| four.iter().map(|pixel| pixel[part]).sum::<f32>() / 4.0)
        };
        Self {
            width,
            height,
            pixels: (0..width * height).map(mean).collect(),
        }
    }

    /// Between the pixels round it, `x` and `y` being in pixels.
    fn sample(&self, x: f32, y: f32) -> [f32; 4] {
        let (x, y) = (x - 0.5, y - 0.5);
        let at = |x: f32, y: f32| {
            let x = x.clamp(0.0, (self.width - 1) as f32) as usize;
            let y = y.clamp(0.0, (self.height - 1) as f32) as usize;
            self.pixels[y * self.width + x]
        };
        let (left, top) = (x.floor(), y.floor());
        let (across, down) = (x - left, y - top);
        let four = [
            (at(left, top), (1.0 - across) * (1.0 - down)),
            (at(left + 1.0, top), across * (1.0 - down)),
            (at(left, top + 1.0), (1.0 - across) * down),
            (at(left + 1.0, top + 1.0), across * down),
        ];
        core::array::from_fn(|part| four.iter().map(|(pixel, share)| pixel[part] * share).sum())
    }

    /// `scale` times its size, `left` of its origin and `top` over it before that.
    fn drawn(self, left: f32, top: f32, scale: f32) -> Image {
        let (full_width, full_height) = (self.width as f32, self.height as f32);
        let [from_x, from_y] = [left * scale, -top * scale];
        let [to_x, to_y] = [from_x + full_width * scale, from_y + full_height * scale];
        let (x, y) = (from_x.floor(), from_y.floor());
        let placement = Placement {
            left: x as i32,
            top: -(y as i32),
            width: (to_x.ceil() - x) as u32,
            height: (to_y.ceil() - y) as u32,
        };

        let mut near = self;
        for _ in 0..(1.0 / scale).log2().max(0.0) as u32 {
            near = near.halved();
        }
        let [across, down] = [
            near.width as f32 / (full_width * scale),
            near.height as f32 / (full_height * scale),
        ];
        let mut data = Vec::with_capacity((placement.width * placement.height * 4) as usize);
        for row in 0..placement.height {
            for column in 0..placement.width {
                let (at_x, at_y) = (x + column as f32 + 0.5, y + row as f32 + 0.5);
                let within = (from_x..to_x).contains(&at_x) && (from_y..to_y).contains(&at_y);
                let pixel = if within {
                    near.sample((at_x - from_x) * across, (at_y - from_y) * down)
                } else {
                    [0.0; 4]
                };
                let alpha = (pixel[3] / 255.0).max(f32::MIN_POSITIVE);
                data.extend([0, 1, 2].map(|part| (pixel[part] / alpha).round() as u8));
                data.push(pixel[3].round() as u8);
            }
        }
        Image {
            source: Source::ColorBitmap(StrikeWith::BestFit),
            content: Content::Color,
            placement,
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_made_smaller_keeps_its_height_and_place() {
        // An emoji 136 by 128 with its top 101 over the line, at 17 of 109.
        let picture = Picture {
            width: 136,
            height: 128,
            pixels: vec![[255.0, 204.0, 0.0, 255.0]; 136 * 128],
        };
        let image = picture.drawn(0.0, 101.0, 17.0 / 109.0);
        let Placement {
            left,
            top,
            width,
            height,
        } = image.placement;
        assert_eq!((left, top, width, height), (0, 16, 22, 21));
        let rows: Vec<_> = image.data.chunks_exact(22 * 4).map(|row| row[3]).collect();
        assert_eq!(rows.iter().filter(|alpha| **alpha == 255).count(), 20);
        assert_eq!(image.data[..4], [255, 204, 0, 255]);
    }
}
