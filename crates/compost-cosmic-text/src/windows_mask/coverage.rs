use tiny_skia::{Path, PathSegment, Point};

#[derive(Clone, Copy)]
struct Edge {
    start: Point,
    control: Point,
    end: Point,
}

impl Edge {
    fn line(start: Point, end: Point) -> Self {
        Self {
            start,
            control: interpolate(start, end, 0.5),
            end,
        }
    }

    fn insert(self, edges: &mut Vec<Self>) {
        let Self {
            start,
            control,
            end,
        } = self;
        let t = (start.y - control.y) / (start.y - 2.0 * control.y + end.y);
        if t > 0.0 && t < 1.0 {
            let a = interpolate(start, control, t);
            let b = interpolate(control, end, t);
            let middle = interpolate(a, b, t);
            edges.push(Self {
                start,
                control: a,
                end: middle,
            });
            edges.push(Self {
                start: middle,
                control: b,
                end,
            });
        } else if start.y != end.y {
            edges.push(self);
        }
    }

    fn crossing(self, y: f32) -> Option<(f32, i32)> {
        let Self {
            start,
            control,
            end,
        } = self;
        if y < start.y.min(end.y) || y > start.y.max(end.y) {
            return None;
        }
        let a = start.y - 2.0 * control.y + end.y;
        let b = 2.0 * (control.y - start.y);
        let c = start.y - y;
        let direction = if end.y > start.y { 1 } else { -1 };
        let t = if y == start.y {
            0.0
        } else if y == end.y {
            1.0
        } else if a.abs() < 1e-6 {
            -c / b
        } else {
            let root = (b * b - 4.0 * a * c).max(0.0).sqrt() * direction as f32;
            if b * direction as f32 > 0.0 {
                -2.0 * c / (b + root)
            } else {
                (root - b) / (2.0 * a)
            }
        };
        let first = interpolate(start, control, t);
        let second = interpolate(control, end, t);
        Some((interpolate(first, second, t).x, direction))
    }
}

fn interpolate(a: Point, b: Point, t: f32) -> Point {
    Point::from_xy(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
}

fn accumulate(row: &mut [u8], samples_per_pixel: usize, mut start: usize, end: usize) {
    while start < end {
        let pixel = start / samples_per_pixel;
        let next = end.min((pixel + 1) * samples_per_pixel);
        row[pixel] += (next - start) as u8;
        start = next;
    }
}

pub(super) fn raster(
    path: &Path,
    width: usize,
    height: usize,
    offset: Point,
    sx: usize,
    sy: usize,
) -> Option<Vec<u8>> {
    let mut edges = Vec::new();
    let mut start = Point::zero();
    let mut last = start;
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                start = p;
                last = p;
            }
            PathSegment::LineTo(p) => {
                Edge::line(last, p).insert(&mut edges);
                last = p;
            }
            PathSegment::QuadTo(control, p) => {
                Edge {
                    start: last,
                    control,
                    end: p,
                }
                .insert(&mut edges);
                last = p;
            }
            PathSegment::CubicTo(..) => return None,
            PathSegment::Close => {
                Edge::line(last, start).insert(&mut edges);
                last = start;
            }
        }
    }
    let mut pixels = vec![0_u8; width * height];
    let mut crossings = Vec::new();
    for y in 0..height * sy {
        let sample = (y as f32 + 0.5) / sy as f32 - offset.y;
        for edge in &edges {
            if let Some((x, direction)) = edge.crossing(sample) {
                let column = (x + offset.x) * sx as f32 - 0.5;
                let above = direction * i32::from(sample > edge.start.y.min(edge.end.y));
                let below = direction * i32::from(sample < edge.start.y.max(edge.end.y));
                crossings.push((column, above, below));
            }
        }
        crossings.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let (mut above, mut below) = (0_i32, 0_i32);
        let mut start = 0;
        let limit = (width * sx) as f32;
        let row = &mut pixels[y / sy * width..][..width];
        let mut events = crossings.drain(..).peekable();
        while let Some((x, upper_delta, lower_delta)) = events.next() {
            let left = above.min(below);
            let boundary = x.ceil().clamp(0.0, limit) as usize;
            if left != 0 {
                accumulate(row, sx, start, boundary);
            }
            above += upper_delta;
            below += lower_delta;
            while let Some((_, upper_delta, lower_delta)) = events.next_if(|next| next.0 == x) {
                above += upper_delta;
                below += lower_delta;
            }
            start = (x.floor() + 1.0).clamp(0.0, limit) as usize;
            // Samples exactly on an outline inherit the lowest surrounding winding.
            if left.min(above).min(below) != 0 {
                accumulate(row, sx, boundary, start);
            }
        }
    }
    for value in &mut pixels {
        *value = ((usize::from(*value) * 255 + sx * sy / 2) / (sx * sy)) as u8;
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::PathBuilder;

    #[test]
    fn samples_centered_on_rectangle_edges_follow_the_contour_direction() {
        let corners = [
            (0.125, 0.125),
            (2.125, 0.125),
            (2.125, 1.125),
            (0.125, 1.125),
        ];
        for (indices, expected) in [
            ([0, 1, 2, 3], [255, 255, 64, 64, 64, 16]),
            ([0, 3, 2, 1], [143, 191, 0, 0, 0, 0]),
        ] {
            let mut outline = PathBuilder::new();
            outline.move_to(corners[0].0, corners[0].1);
            for index in &indices[1..] {
                let (x, y) = corners[*index];
                outline.line_to(x, y);
            }
            outline.close();
            let path = outline.finish().unwrap();
            assert_eq!(raster(&path, 3, 2, Point::zero(), 4, 4).unwrap(), expected);
        }
    }

    #[test]
    fn symmetric_smoothing_samples_both_sides_of_a_quadratic_extremum() {
        let mut outline = PathBuilder::new();
        outline.move_to(0.0, 0.0);
        outline.quad_to(1.0, 2.0, 2.0, 0.0);
        outline.close();
        let path = outline.finish().unwrap();
        let pixels = raster(&path, 2, 2, Point::zero(), 4, 4).unwrap();
        assert_eq!(pixels, [159, 159, 0, 0]);
    }
}
