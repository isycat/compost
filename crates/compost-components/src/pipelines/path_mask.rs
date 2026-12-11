use tiny_skia::{FillRule, Mask, Path, PathBuilder, PathSegment, Point, Transform};

const SAMPLE_SCALE: usize = 4;
const SAMPLES_PER_PIXEL: u32 = (SAMPLE_SCALE * SAMPLE_SCALE) as u32;

pub(crate) fn small_path_coverage(
    path: &Path,
    transform: Transform,
    width: u32,
    height: u32,
) -> Option<Vec<u8>> {
    if width > 64 || height > 64 || path.points().len() > 2048 {
        return None;
    }
    let map = |mut point: Point| {
        transform.map_point(&mut point);
        // Keep horizontal edge positions on the scan converter's quarter-pixel grid.
        [
            (point.x * 256.0).trunc() / 256.0,
            (point.y * 4.0).round() / 4.0,
        ]
        .map(|v| v * SAMPLE_SCALE as f32)
    };
    let mut builder = PathBuilder::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                let [x, y] = map(p);
                builder.move_to(x, y);
            }
            PathSegment::LineTo(p) => {
                let [x, y] = map(p);
                builder.line_to(x, y);
            }
            PathSegment::Close => builder.close(),
            _ => return None,
        }
    }
    let mut mask = Mask::new(width * SAMPLE_SCALE as u32, height * SAMPLE_SCALE as u32)?;
    mask.fill_path(
        &builder.finish()?,
        FillRule::Winding,
        true,
        Transform::identity(),
    );
    let stride = mask.width() as usize;
    let mut coverage = Vec::with_capacity(width as usize * height as usize);
    for rows in mask.data().chunks_exact(stride * SAMPLE_SCALE) {
        for x in (0..stride).step_by(SAMPLE_SCALE) {
            let sum: u32 = rows
                .chunks_exact(stride)
                .flat_map(|row| &row[x..x + SAMPLE_SCALE])
                .map(|v| u32::from(*v))
                .sum();
            coverage.push(((sum + SAMPLES_PER_PIXEL / 2) / SAMPLES_PER_PIXEL) as u8);
        }
    }
    Some(coverage)
}
