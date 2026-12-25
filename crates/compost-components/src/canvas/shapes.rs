use std::{cell::RefCell, collections::VecDeque, time::Duration};

use compost_ui::{RuntimeSession, time::Instant};
use tiny_skia::{FillRule, IntSize, Path, Pixmap, Transform};

use crate::{image::ImageData, pipelines::path_mask::small_path_coverage};

use super::{CanvasPaint, color_to_glyphon};

#[derive(PartialEq)]
pub(super) enum Shape {
    Path {
        path: Path,
        transform: Transform,
        style: CanvasPaint,
    },
    Circle {
        center: [f32; 2],
        radius: f32,
        paint: CanvasPaint,
        clip_normal: Option<[f32; 2]>,
    },
}

impl Shape {
    pub(super) fn is_small(&self) -> bool {
        match self {
            Self::Path { path, .. } => path.points().len() <= 128,
            Self::Circle { .. } => true,
        }
    }

    pub(super) fn draw(&self, surface: &mut Pixmap) {
        match self {
            Self::Circle {
                center,
                radius,
                paint,
                clip_normal,
            } => draw_circle(surface, *center, *radius, *paint, *clip_normal),
            Self::Path {
                path,
                transform,
                style,
            } => {
                if style.stroke.is_none()
                    && let Some(mask) =
                        small_path_coverage(path, *transform, surface.width(), surface.height())
                {
                    let paint = CoveragePaint::new(*style);
                    for (dst, coverage) in surface.data_mut().chunks_exact_mut(4).zip(mask) {
                        paint.blend(dst, f32::from(coverage) / 255.0);
                    }
                    return;
                }
                let ink = color_to_glyphon(style.color);
                let mut paint = tiny_skia::Paint::default();
                paint.set_color_rgba8(ink.r(), ink.g(), ink.b(), ink.a());
                if style.clear {
                    paint.blend_mode = tiny_skia::BlendMode::Clear;
                }
                if let Some(width) = style.stroke {
                    surface.stroke_path(
                        path,
                        &paint,
                        &tiny_skia::Stroke {
                            width,
                            line_cap: if style.round {
                                tiny_skia::LineCap::Round
                            } else {
                                tiny_skia::LineCap::Butt
                            },
                            line_join: if style.round {
                                tiny_skia::LineJoin::Round
                            } else {
                                tiny_skia::LineJoin::Miter
                            },
                            dash: style
                                .dash
                                .and_then(|dash| tiny_skia::StrokeDash::new(dash.to_vec(), 0.0)),
                            ..Default::default()
                        },
                        *transform,
                        None,
                    );
                } else {
                    surface.fill_path(path, &paint, FillRule::Winding, *transform, None);
                }
            }
        }
    }
}

struct Entry {
    size: IntSize,
    shapes: Vec<Shape>,
    image: ImageData,
    used: Instant,
}

#[derive(Default)]
struct ShapeCache(VecDeque<Entry>);

pub(super) fn image(size: IntSize, shapes: Vec<Shape>) -> Option<ImageData> {
    let render = |shapes: &[Shape]| {
        let mut bitmap = Pixmap::new(size.width(), size.height())?;
        for shape in shapes {
            shape.draw(&mut bitmap);
        }
        Some(ImageData::from_canvas(bitmap))
    };
    let Some(session) = RuntimeSession::current() else {
        return render(&shapes);
    };
    let cache = session.resource::<RefCell<ShapeCache>>();
    let mut cache = cache.borrow_mut();
    let now = Instant::now();
    while cache
        .0
        .back()
        .is_some_and(|e| now.duration_since(e.used) >= Duration::from_secs(30))
    {
        cache.0.pop_back();
    }
    if let Some(i) = cache
        .0
        .iter()
        .position(|e| e.size == size && e.shapes == shapes)
    {
        let mut entry = cache.0.remove(i).unwrap();
        entry.used = now;
        let image = entry.image.clone();
        cache.0.push_front(entry);
        return Some(image);
    }
    let image = render(&shapes)?;
    if cache.0.len() >= 32 {
        cache.0.pop_back();
    }
    cache.0.push_front(Entry {
        size,
        shapes,
        image: image.clone(),
        used: now,
    });
    Some(image)
}

struct CoveragePaint {
    components: [f32; 4],
    opacity: f32,
}

impl CoveragePaint {
    fn new(paint: CanvasPaint) -> Self {
        if paint.clear {
            return Self {
                components: [0.0; 4],
                opacity: 1.0,
            };
        }
        let ink = color_to_glyphon(paint.color);
        Self {
            components: [ink.r(), ink.g(), ink.b(), 255].map(f32::from),
            opacity: f32::from(ink.a()) / 255.0,
        }
    }

    fn blend(&self, pixel: &mut [u8], coverage: f32) {
        let alpha = coverage * self.opacity;
        if alpha > 0.0 {
            for (dst, src) in pixel.iter_mut().zip(self.components) {
                *dst = (src * alpha + f32::from(*dst) * (1.0 - alpha)).round() as u8;
            }
        }
    }
}

fn draw_circle(
    bitmap: &mut Pixmap,
    center: [f32; 2],
    radius: f32,
    paint: CanvasPaint,
    clip_normal: Option<[f32; 2]>,
) {
    let stroke = paint.stroke.unwrap_or(0.0);
    if radius <= 0.0
        || !radius.is_finite()
        || !stroke.is_finite()
        || stroke < 0.0
        || !center.iter().all(|v| v.is_finite())
    {
        return;
    }
    let half_width = stroke * 0.5;
    let outer = radius + half_width + 0.5;
    let inner = paint
        .stroke
        .map(|_| radius - half_width)
        .filter(|r| *r > 0.0);
    let [cx, cy] = center;
    let stride = bitmap.width() as usize * 4;
    let left = (cx - outer).floor().max(0.0) as usize;
    let right = (cx + outer).ceil().min(bitmap.width() as f32) as usize;
    let top = (cy - outer).floor().max(0.0) as usize;
    let bottom = (cy + outer).ceil().min(bitmap.height() as f32) as usize;
    if left >= right || top >= bottom {
        return;
    }
    let paint = CoveragePaint::new(paint);
    let pixels = bitmap.data_mut();
    for y in top..bottom {
        let dy = y as f32 + 0.5 - cy;
        for x in left..right {
            let dx = x as f32 + 0.5 - cx;
            let distance = (dx * dx + dy * dy).sqrt();
            let coverage = (outer - distance).clamp(0.0, 1.0)
                * inner.map_or(1.0, |r| (distance - r + 0.5).clamp(0.0, 1.0))
                * clip_normal.map_or(1.0, |[nx, ny]| (dx * nx + dy * ny + 0.5).clamp(0.0, 1.0));
            let offset = y * stride + x * 4;
            paint.blend(&mut pixels[offset..offset + 4], coverage);
        }
    }
}
