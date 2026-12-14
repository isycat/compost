use std::{
    hash::{Hash, Hasher},
    sync::{Arc, OnceLock},
};

use compost_ui::render::DrawCommand;

/// Image pixel data for rendering.
///
/// Prefer [`ImageData::from_rgba`] to construct image content. Images compare
/// by size and pixels; clones share storage.
#[derive(Debug, Clone)]
pub struct ImageData {
    /// Premultiplied sRGB RGBA pixels.
    pub data: Arc<Vec<u8>>,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    pub(super) content_hash: u64,
}

impl ImageData {
    /// Builds image data from straight-alpha sRGB RGBA pixels.
    pub fn from_rgba(data: impl Into<Arc<Vec<u8>>>, width: u32, height: u32) -> Self {
        let mut data: Arc<Vec<u8>> = data.into();
        if data.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 255) {
            premultiply(
                Arc::make_mut(&mut data).as_mut_slice(),
                AlphaSource::Straight,
            );
        }
        Self::from_premultiplied(data, width, height)
    }

    pub(crate) fn from_webp(mut pixels: Vec<u8>, width: u32, height: u32) -> Self {
        premultiply(&mut pixels, AlphaSource::WebP);
        Self::from_premultiplied(Arc::new(pixels), width, height)
    }

    pub(crate) fn from_canvas(bitmap: tiny_skia::Pixmap) -> Self {
        let (width, height) = (bitmap.width(), bitmap.height());
        let mut bytes = bitmap.take();
        premultiply(&mut bytes, AlphaSource::Canvas);
        Self::from_premultiplied(Arc::new(bytes), width, height)
    }

    fn from_premultiplied(data: Arc<Vec<u8>>, width: u32, height: u32) -> Self {
        let content_hash = content_hash(data.as_ref());
        Self {
            data,
            width,
            height,
            content_hash,
        }
    }
}

#[derive(Clone, Copy)]
enum AlphaSource {
    Straight,
    Canvas,
    WebP,
}

fn premultiply(pixels: &mut [u8], source: AlphaSource) {
    static STRAIGHT: [OnceLock<[u8; 256]>; 256] = [const { OnceLock::new() }; 256];
    static PREMULTIPLIED: [OnceLock<[u8; 256]>; 256] = [const { OnceLock::new() }; 256];
    static WEBP: [OnceLock<[u8; 256]>; 256] = [const { OnceLock::new() }; 256];
    let rows = match source {
        AlphaSource::Straight => &STRAIGHT,
        AlphaSource::Canvas => &PREMULTIPLIED,
        AlphaSource::WebP => &WEBP,
    };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let a = pixel[3];
        match a {
            255 => continue,
            0 => {
                pixel[..3].fill(0);
                continue;
            }
            _ => {}
        }
        let row = rows[usize::from(a)].get_or_init(|| {
            std::array::from_fn(|i| {
                let srgb = match source {
                    AlphaSource::Straight => i as f32 / 255.0,
                    AlphaSource::Canvas => {
                        f32::from(
                            tiny_skia::PremultipliedColorU8::from_rgba((i as u8).min(a), 0, 0, a)
                                .unwrap()
                                .demultiply()
                                .red(),
                        ) / 255.0
                    }
                    AlphaSource::WebP => {
                        // The WebP decoder truncates each eight-bit sRGB channel when applying alpha.
                        let premultiplied = i as u16 * u16::from(a) / 255;
                        f32::from(premultiplied) / f32::from(a)
                    }
                };
                let linear = if srgb <= 0.04045 {
                    srgb / 12.92
                } else {
                    ((srgb + 0.055) / 1.055).powf(2.4)
                } * (f32::from(a) / 255.0);
                let encoded = if linear <= 0.0031308 {
                    linear * 12.92
                } else {
                    1.055 * linear.powf(1.0 / 2.4) - 0.055
                };
                (encoded * 255.0).round() as u8
            })
        });
        for channel in &mut pixel[..3] {
            *channel = row[usize::from(*channel)];
        }
    }
}

fn content_hash(bytes: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

impl Hash for ImageData {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.content_hash.hash(state);
        self.width.hash(state);
        self.height.hash(state);
    }
}

impl PartialEq for ImageData {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.content_hash == other.content_hash
            && (Arc::ptr_eq(&self.data, &other.data) || self.data == other.data)
    }
}

impl Eq for ImageData {}

/// Command for rendering an image in a UI component.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageCommand {
    /// Image buffer used by the draw pass.
    pub data: ImageData,
    /// Opacity multiplier applied to the sampled image.
    pub opacity: f32,
    /// Raster sampling quality.
    pub filter_quality: crate::image::FilterQuality,
    /// Optional color filter applied after sampling.
    pub tint: Option<(compost_ui::Color, crate::image_vector::TintMode)>,
}

impl DrawCommand for ImageCommand {
    fn supports_circular_clip(&self) -> bool {
        true
    }

    fn supports_rotation(&self) -> bool {
        true
    }

    fn supports_partial_redraw(&self) -> bool {
        true
    }

    fn apply_opacity(&mut self, opacity: f32) {
        self.opacity = (self.opacity * opacity).clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::ImageData;

    #[test]
    fn independently_allocated_images_compare_pixels_even_when_hashes_collide() {
        let first = ImageData::from_rgba(vec![255, 0, 0, 255], 1, 1);
        let equal = ImageData::from_rgba(vec![255, 0, 0, 255], 1, 1);
        assert_eq!(first, equal);
        let mut collision = ImageData::from_rgba(vec![0, 0, 255, 255], 1, 1);
        collision.content_hash = first.content_hash;
        assert_ne!(first, collision);
    }

    #[test]
    fn construction_premultiplies_in_linear_light_and_keeps_opaque_buffers() {
        let opaque = Arc::new(vec![128, 64, 192, 255]);
        assert_eq!(
            *ImageData::from_rgba(Arc::clone(&opaque), 1, 1).data,
            [128, 64, 192, 255]
        );
        let translucent = ImageData::from_rgba(vec![255, 0, 0, 128, 255, 128, 64, 0], 2, 1);
        assert_eq!(*translucent.data, [188, 0, 0, 128, 0, 0, 0, 0]);
    }

    #[test]
    fn shared_pixels_with_different_dimensions_are_distinct_images() {
        let pixels = Arc::new(vec![255, 0, 0, 255, 0, 0, 255, 255]);
        let horizontal = ImageData::from_rgba(Arc::clone(&pixels), 2, 1);
        let vertical = ImageData::from_rgba(pixels, 1, 2);
        assert_ne!(horizontal, vertical);
    }
}
