const PAD: usize = 4;
const ROOT_TWO: f32 = std::f32::consts::SQRT_2;

fn edge_distance(alpha: f32, x: f32, y: f32) -> f32 {
    let (a, b) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
    if b < 1. / 4096. {
        return 0.5 - alpha;
    }
    let area = alpha * a;
    if area < 0.5 * b {
        0.5 * (a + b) - (2. * b * area).sqrt()
    } else if area < a - 0.5 * b {
        (0.5 - alpha) * a
    } else {
        (2. * a * b * (1. - alpha)).sqrt() - 0.5 * (a + b)
    }
}

pub(crate) fn glyph_field(mask: &[u8], width: usize, height: usize) -> Vec<u8> {
    let margin = PAD + 1;
    let stride = width + 2 * margin;
    let rows = height + 2 * margin;
    let mut alpha = vec![0; stride * rows];
    for (row, data) in mask.chunks_exact(width).enumerate() {
        let start = (row + margin) * stride + margin;
        alpha[start..start + width].copy_from_slice(data);
    }
    let mut squared = vec![2_000_000.; alpha.len()];
    let mut edge = vec![false; alpha.len()];
    let mut vectors = vec![(1000., 1000.); alpha.len()];
    for y in margin - 1..rows - margin + 1 {
        for x in margin - 1..stride - margin + 1 {
            let i = y * stride + x;
            let a = alpha[i];
            let neighbors = [
                i - stride - 1,
                i - stride,
                i - stride + 1,
                i - 1,
                i + 1,
                i + stride - 1,
                i + stride,
                i + stride + 1,
            ];
            if !neighbors
                .iter()
                .map(|&j| alpha[j])
                .any(|b| (a >= 128) != (b >= 128) || (a > 0 && a < 128 && b > 0 && b < 128))
            {
                continue;
            }
            let [tl, t, tr, l, r, bl, b, br] = neighbors.map(|j| f32::from(alpha[j]) / 255.);
            let gx = (tr - tl) + ROOT_TWO * r - ROOT_TWO * l + (br - bl);
            let gy = (bl - tl) + ROOT_TWO * b - ROOT_TWO * t + (br - tr);
            let len = gx.hypot(gy);
            let (nx, ny) = if len == 0. {
                (0., 0.)
            } else {
                (gx / len, gy / len)
            };
            let dist = edge_distance(f32::from(a) / 255., nx, ny);
            edge[i] = true;
            squared[i] = dist * dist;
            vectors[i] = (nx * dist, ny * dist);
        }
    }

    let mut relax = |i: usize, steps: &[(isize, isize)]| {
        if edge[i] {
            return;
        }
        for &(dx, dy) in steps {
            let j = i.wrapping_add_signed(dx + dy * (stride as isize));
            let (vx, vy) = vectors[j];
            let ds =
                squared[j] + 2. * (dx as f32 * vx + dy as f32 * vy) + (dx * dx + dy * dy) as f32;
            if ds < squared[i] {
                squared[i] = ds;
                vectors[i] = (vx + dx as f32, vy + dy as f32);
            }
        }
    };
    for y in 1..rows - 1 {
        for x in 1..stride - 1 {
            relax(y * stride + x, &[(-1, -1), (0, -1), (1, -1), (-1, 0)]);
        }
        for x in (1..stride - 1).rev() {
            relax(y * stride + x, &[(1, 0)]);
        }
    }
    // The reverse sweep starts one texel before the last interior row.
    for y in (1..rows - 1).rev() {
        for x in 1..stride - 1 {
            relax(y * stride + x - 2, &[(-1, 0)]);
        }
        for x in (1..stride - 1).rev() {
            relax(y * stride + x - 2, &[(1, 0), (-1, 1), (0, 1), (1, 1)]);
        }
    }
    let mut out = Vec::with_capacity((stride - 2) * (rows - 2));
    for y in 1..rows - 1 {
        for x in 1..stride - 1 {
            let i = y * stride + x;
            let d = if alpha[i] >= 128 {
                squared[i].sqrt()
            } else {
                -squared[i].sqrt()
            };
            out.push((128. + 32. * d).round().clamp(0., 255.) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::glyph_field;

    #[test]
    fn vertical_ink_edge_preserves_half_pixel_distance_on_either_side() {
        let mask: Vec<_> = (0..256).map(|p| if p % 16 < 8 { 255 } else { 0 }).collect();
        let field = glyph_field(&mask, 16, 16);
        let row = &field[12 * 24..13 * 24];
        assert_eq!(&row[9..15], &[208, 176, 144, 112, 80, 48]);
        assert_eq!(row[0], 16);
        assert_eq!(row[23], 0);
    }
}
