use std::{cell::RefCell, collections::VecDeque, io};

use compost_components::image::ImageData;
use compost_ui::{LoadState, Resource, RuntimeSession, asset::Bytes};

use super::images::PokeSpriteBitmap;

#[derive(Default)]
struct SpriteCache(RefCell<VecDeque<(PokeSpriteBitmap, SpritePixels)>>);

enum SpritePixels {
    Cdn(Resource<ImageData>),
    Champion(Option<ImageData>),
}

pub(super) fn load(bitmap: PokeSpriteBitmap) -> Option<(ImageData, bool)> {
    let cache = RuntimeSession::current()?.resource::<SpriteCache>();
    let mut entries = cache.0.borrow_mut();
    let (bytes, cdn) = match bitmap {
        PokeSpriteBitmap::Cdn(bytes) => (bytes, true),
        PokeSpriteBitmap::Champion(bytes) => (bytes, false),
    };
    let resource = match entries
        .iter()
        .position(|(stored, _)| match (*stored, bitmap) {
            (PokeSpriteBitmap::Cdn(left), PokeSpriteBitmap::Cdn(right))
            | (PokeSpriteBitmap::Champion(left), PokeSpriteBitmap::Champion(right)) => {
                std::ptr::eq(left, right)
            }
            _ => false,
        }) {
        Some(index) => entries.remove(index)?.1,
        None => {
            if cdn {
                SpritePixels::Cdn(Resource::load(bytes, decode_sprite))
            } else {
                SpritePixels::Champion(decode(bytes, false).ok())
            }
        }
    };
    let loaded = match &resource {
        SpritePixels::Cdn(resource) => match resource.get() {
            LoadState::Ready(image) => Some((image, true)),
            LoadState::Loading | LoadState::Failed(_) => None,
        },
        SpritePixels::Champion(image) => image.clone().map(|image| (image, false)),
    };
    entries.push_back((bitmap, resource));
    if entries.len() > 256 {
        entries.pop_front();
    }
    loaded
}

fn decode_sprite(bytes: Bytes) -> io::Result<ImageData> {
    decode(&bytes, true)
}

fn decode(bytes: &[u8], strip: bool) -> io::Result<ImageData> {
    let mut image = image::load_from_memory(bytes)
        .map_err(io::Error::other)?
        .into_rgba8();
    let (width, height) = image.dimensions();
    if strip {
        strip_outline(image.as_mut(), width as usize, height as usize);
    }
    Ok(ImageData::from_rgba(image.into_raw(), width, height))
}

fn strip_outline(rgba: &mut [u8], width: usize, height: usize) {
    let pixels = rgba.as_chunks_mut::<4>().0;
    let lightness = |pixel: &[u8; 4]| pixel[0].min(pixel[1]).min(pixel[2]);
    let mut translucent = 0;
    let mut white = 0;
    for pixel in &*pixels {
        if (1..255).contains(&pixel[3]) {
            translucent += 1;
            white += usize::from(lightness(pixel) >= 250);
        }
    }
    if translucent < 50 || (white as f64) < translucent as f64 * 0.9 {
        return;
    }
    let touches = |index: usize, removed: &[bool]| {
        let x = index % width;
        (x > 0 && removed[index - 1])
            || (x + 1 < width && removed[index + 1])
            || (index >= width && removed[index - width])
            || (index + width < pixels.len() && removed[index + width])
    };
    let mut removed: Vec<_> = pixels
        .iter()
        .map(|px| px[3] == 0 || (px[3] < 255 && lightness(px) >= 250))
        .collect();
    let mut layer = Vec::new();
    for _ in 0..4 {
        layer.clear();
        layer.extend(
            (0..pixels.len())
                .filter(|&i| !removed[i] && lightness(&pixels[i]) >= 235 && touches(i, &removed)),
        );
        if layer.is_empty() {
            break;
        }
        for &i in &layer {
            removed[i] = true;
        }
    }
    let edge: Vec<_> = (0..pixels.len())
        .map(|i| !removed[i] && touches(i, &removed))
        .collect();
    for i in 0..pixels.len() {
        if removed[i] {
            pixels[i] = [0; 4];
        } else if edge[i] {
            let (x, y) = (i % width, i / width);
            let mut art = [0f32; 3];
            let mut count = 0;
            for yy in y.saturating_sub(2)..=(y + 2).min(height - 1) {
                for xx in x.saturating_sub(2)..=(x + 2).min(width - 1) {
                    let neighbor = yy * width + xx;
                    if !removed[neighbor] && !edge[neighbor] {
                        for (sum, byte) in art.iter_mut().zip(pixels[neighbor]) {
                            *sum += f32::from(byte);
                        }
                        count += 1;
                    }
                }
            }
            if count > 0 {
                let art = art.map(|sum| sum / count as f32);
                let darkest = if art[0] <= art[1] && art[0] <= art[2] {
                    0
                } else if art[1] <= art[2] {
                    1
                } else {
                    2
                };
                let contrast = 255.0 - art[darkest];
                let coverage = (255.0 - f32::from(pixels[i][darkest])) / contrast;
                if contrast >= 40.0 && coverage < 1.0 {
                    let alpha = f32::from(pixels[i][3]) * coverage.max(0.0);
                    let rounded_alpha = alpha.round() as u8;
                    // Store the nearest straight-alpha representation of the recovered premultiplied edge.
                    let [r, g, b] = art.map(|channel| {
                        let premul = (channel * alpha / 255.0).round();
                        if rounded_alpha == 0 {
                            0
                        } else {
                            (premul * 255.0 / f32::from(rounded_alpha)).round() as u8
                        }
                    });
                    pixels[i] = [r, g, b, rounded_alpha];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::strip_outline;

    #[test]
    fn white_cutout_rim_is_removed_while_the_colored_body_and_soft_edge_remain() {
        let mut pixels = Vec::new();
        for y in 0..40 {
            for x in 0..40 {
                let distance = (x as f32 - 19.5).hypot(y as f32 - 19.5);
                pixels.extend_from_slice(if distance < 11.0 {
                    &[20, 60, 40, 255]
                } else if distance < 12.0 {
                    &[138, 158, 148, 255]
                } else if distance < 14.0 {
                    &[255; 4]
                } else if distance < 15.0 {
                    &[255, 255, 255, 128]
                } else {
                    &[255, 255, 255, 0]
                });
            }
        }
        strip_outline(&mut pixels, 40, 40);
        let row = &pixels.as_chunks::<4>().0[20 * 40..21 * 40];
        assert_eq!(row[20], [20, 60, 40, 255]);
        assert_eq!(row[33], [0; 4]);
        assert_eq!(row[34], [0; 4]);
        assert!((60..200).contains(&row[31][3]));
        assert!(row[31][..3].iter().all(|&channel| channel < 70));
    }
}
