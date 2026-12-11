use cosmic_text::{SwashContent, SwashImage};

/// Width of the first two box filters in physical pixels.
pub(crate) fn window(sigma: f32) -> usize {
    (sigma.clamp(0.0, 64.0) * (3.0 * (2.0 * std::f32::consts::PI).sqrt() / 4.0)).round() as usize
}

fn filter_rows(source: &[u8], width: usize, height: usize, window: usize) -> Vec<u8> {
    let last = window | 1;
    let output_width = width + 2 * (window - 1) + last - 1;
    let divisor = (window * window * last) as u64;
    let weight = ((1u64 << 32) + divisor / 2) / divisor;
    let mut result = vec![0; output_width * height];
    let mut first = vec![0u32; output_width];
    let mut second = vec![0u32; output_width];
    for (row, input) in source.chunks_exact(width).enumerate() {
        first[..width]
            .iter_mut()
            .zip(input)
            .for_each(|(dest, &value)| *dest = u32::from(value));
        let mut len = width;
        for size in [window, window, last] {
            let mut sum = 0u32;
            for (index, output) in second[..len + size - 1].iter_mut().enumerate() {
                if index >= size {
                    sum -= first[index - size];
                }
                if index < len {
                    sum += first[index];
                }
                *output = sum;
            }
            len += size - 1;
            std::mem::swap(&mut first, &mut second);
        }
        for (column, value) in first.iter().enumerate() {
            result[column * height + row] = ((u64::from(*value) * weight + (1 << 31)) >> 32) as u8;
        }
    }
    result
}

pub(crate) fn blur(mut image: SwashImage, window: usize) -> SwashImage {
    let width = image.placement.width as usize;
    let height = image.placement.height as usize;
    if window < 2 || width == 0 || height == 0 {
        return image;
    }
    let alpha = match image.content {
        SwashContent::Mask => image.data,
        SwashContent::Color => image.data.chunks_exact(4).map(|p| p[3]).collect(),
        SwashContent::SubpixelMask => image.data.chunks_exact(4).map(|p| p[1]).collect(),
    };
    let pad = (2 * (window - 1) + (window | 1) - 1) / 2;
    let horizontal = filter_rows(&alpha, width, height, window);
    image.data = filter_rows(&horizontal, height, width + 2 * pad, window);
    image.content = SwashContent::Mask;
    image.placement.top += pad as i32;
    image.placement.left -= pad as i32;
    image.placement.width += (2 * pad) as u32;
    image.placement.height += (2 * pad) as u32;
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtering_preserves_the_glyph_origin_and_rounds_coverage_between_axes() {
        let mut glyph = SwashImage::new();
        glyph.placement.width = 1;
        glyph.placement.height = 1;
        glyph.placement.left = 4;
        glyph.placement.top = 6;
        glyph.data = vec![255];
        let mask = blur(glyph, 3);
        assert_eq!((mask.placement.left, mask.placement.top), (1, 9));
        assert_eq!((mask.placement.width, mask.placement.height), (7, 7));
        assert_eq!(&mask.data[..7], &[0, 1, 2, 2, 2, 1, 0]);
        assert_eq!(&mask.data[21..28], &[2, 7, 15, 17, 15, 7, 2]);
    }
}
