use crate::{image::ImageData, pipelines::path_mask::small_path_coverage};

use super::command::ImageVectorData;

pub(super) fn rasterize_solid(
    data: &ImageVectorData,
    width: u32,
    height: u32,
    padding: u32,
) -> Option<ImageData> {
    if width > 64 || height > 64 || data.indices.len() > 2048 {
        return None;
    }
    let color = data.vertices.first()?.color;
    if color.a != 1.0 || data.vertices.iter().any(|v| v.color != color) {
        return None;
    }
    let mut path = tiny_skia::PathBuilder::new();
    let position = |index: u32| {
        let [x, y] = data.vertices.get(index as usize)?.position;
        Some([x * width as f32, y * height as f32])
    };
    for &[ia, ib, ic] in data.indices.as_chunks::<3>().0 {
        let (a, mut b, mut c) = (position(ia)?, position(ib)?, position(ic)?);
        if (b[0] - a[0]) * (c[1] - a[1]) < (b[1] - a[1]) * (c[0] - a[0]) {
            std::mem::swap(&mut b, &mut c);
        }
        path.move_to(a[0], a[1]);
        path.line_to(b[0], b[1]);
        path.line_to(c[0], c[1]);
        path.close();
    }
    let coverage = small_path_coverage(
        &path.finish()?,
        tiny_skia::Transform::identity(),
        width,
        height,
    )?;
    let rgba = [color.r, color.g, color.b, 1.0].map(|v| (v * 255.0).round() as u8);
    let stride = (width + 2 * padding) as usize;
    let mut pixels = vec![0; stride * (height + 2 * padding) as usize * 4];
    for (row, alphas) in coverage.chunks_exact(width as usize).enumerate() {
        let offset = ((row + padding as usize) * stride + padding as usize) * 4;
        for (dst, &alpha) in pixels[offset..].chunks_exact_mut(4).zip(alphas) {
            dst.copy_from_slice(&[rgba[0], rgba[1], rgba[2], alpha]);
        }
    }
    Some(ImageData::from_rgba(
        pixels,
        width + 2 * padding,
        height + 2 * padding,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fractional_vector_edge_retains_coverage_and_an_interior_hole() {
        let data = crate::image_vector::decode_vector(
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M1 1H8.125V10H1Z M3 3V7H6V3Z"/></svg>"#,
        ).unwrap();
        let image = rasterize_solid(&data, 16, 16, 1).unwrap();
        let alpha = |x: usize, y: usize| image.data[(y * image.width as usize + x) * 4 + 3];
        assert_eq!(alpha(0, 5), 0);
        assert_eq!(alpha(3, 5), 255);
        assert_eq!(alpha(5, 5), 0);
        assert_eq!(alpha(9, 5), 32);
    }
}
