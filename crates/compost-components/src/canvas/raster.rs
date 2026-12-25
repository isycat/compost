use std::{cell::RefCell, collections::VecDeque, time::Duration};

use compost_ui::{Color, RuntimeSession, time::Instant};
use smallvec::SmallVec;
use tiny_skia::{
    GradientStop, IntSize, LinearGradient, Paint, Pixmap, Point, RadialGradient, Rect, SpreadMode,
    Transform,
};

use crate::image::ImageData;

use super::{
    MeasuredText,
    shapes::{self, Shape},
};

pub(super) struct Surface {
    size: IntSize,
    content: Option<Content>,
}

enum Content {
    Empty,
    Drawing(Drawing),
    Shapes(Vec<Shape>),
    Raster(Pixmap),
}

enum Drawing {
    Gradient(Gradient),
    Text(MeasuredText, Transform, Color),
}

impl Drawing {
    fn draw(&self, bitmap: &mut Pixmap) {
        match self {
            Self::Gradient(gradient) => gradient.draw(bitmap),
            Self::Text(text, transform, ink) => text.draw(bitmap, *transform, *ink),
        }
    }

    fn cacheable(&self) -> bool {
        match self {
            Self::Gradient(gradient) => {
                gradient.stops.len() <= 16 && gradient.transform.is_identity()
            }
            Self::Text(..) => true,
        }
    }
}

impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Gradient(a), Self::Gradient(b)) => a == b,
            (Self::Text(a, at, ac), Self::Text(b, bt, bc)) => {
                at == bt && ac == bc && a.shares_layout(b)
            }
            _ => false,
        }
    }
}

#[derive(PartialEq)]
pub(super) struct Gradient {
    /// Spreads round `start` as far as `end` instead of from one to the other.
    pub(super) radial: bool,
    pub(super) start: [f32; 2],
    pub(super) end: [f32; 2],
    pub(super) stops: SmallVec<[GradientStop; 8]>,
    pub(super) rect: Rect,
    pub(super) transform: Transform,
}

impl Gradient {
    fn draw(&self, surface: &mut Pixmap) {
        let start = Point::from_xy(self.start[0], self.start[1]);
        let end = Point::from_xy(self.end[0], self.end[1]);
        let stops = self.stops.to_vec();
        let still = Transform::identity();
        let shader = if self.radial {
            let radius = start.distance(end);
            RadialGradient::new(start, 0.0, start, radius, stops, SpreadMode::Pad, still)
        } else {
            LinearGradient::new(start, end, stops, SpreadMode::Pad, still)
        };
        if let Some(shader) = shader {
            surface.fill_rect(
                self.rect,
                &Paint {
                    shader,
                    ..Default::default()
                },
                self.transform,
                None,
            );
        }
    }
}

impl Surface {
    pub(super) fn new(width: u32, height: u32) -> Option<Self> {
        let size = IntSize::from_wh(width, height)?;
        i32::try_from(width).ok()?.checked_mul(4)?;
        rgba_bytes(size)?;
        Some(Self {
            size,
            content: Some(Content::Empty),
        })
    }

    pub(super) fn size(&self) -> IntSize {
        self.size
    }

    pub(super) fn raster(&mut self) -> Option<&mut Pixmap> {
        if !matches!(self.content, Some(Content::Raster(_))) {
            let content = self.content.take()?;
            let mut bitmap = Pixmap::new(self.size.width(), self.size.height())?;
            match content {
                Content::Drawing(drawing) => drawing.draw(&mut bitmap),
                Content::Shapes(shapes) => {
                    for shape in shapes {
                        shape.draw(&mut bitmap);
                    }
                }
                Content::Empty => {}
                Content::Raster(_) => unreachable!(),
            }
            self.content = Some(Content::Raster(bitmap));
        }
        match self.content.as_mut()? {
            Content::Raster(bitmap) => Some(bitmap),
            _ => unreachable!(),
        }
    }

    pub(super) fn draw_shape(&mut self, shape: Shape) {
        if self.size.width() <= 128 && self.size.height() <= 128 && shape.is_small() {
            match self.content.as_mut() {
                Some(content @ Content::Empty) => {
                    *content = Content::Shapes(vec![shape]);
                    return;
                }
                Some(Content::Shapes(shapes)) if shapes.len() < 16 => {
                    shapes.push(shape);
                    return;
                }
                _ => {}
            }
        }
        if let Some(bitmap) = self.raster() {
            shape.draw(bitmap);
        }
    }

    pub(super) fn draw_gradient(&mut self, gradient: Gradient) {
        if matches!(self.content, Some(Content::Empty)) {
            self.content = Some(Content::Drawing(Drawing::Gradient(gradient)));
        } else if let Some(bitmap) = self.raster() {
            gradient.draw(bitmap);
        }
    }

    pub(super) fn draw_text(&mut self, text: &MeasuredText, transform: Transform, ink: Color) {
        if matches!(self.content, Some(Content::Empty)) && text.short_line() {
            self.content = Some(Content::Drawing(Drawing::Text(
                text.clone(),
                transform,
                ink,
            )));
        } else if let Some(bitmap) = self.raster() {
            text.draw(bitmap, transform, ink);
        }
    }

    pub(super) fn distance_glyphs(&self) -> Option<Vec<super::distance_field::DistanceGlyph>> {
        let Content::Drawing(Drawing::Text(text, transform, ink)) = self.content.as_ref()? else {
            return None;
        };
        super::distance_field::commands(text, *transform, *ink, self.size)
    }

    pub(super) fn finish(&mut self) -> Option<ImageData> {
        match self.content.take()? {
            Content::Shapes(shapes) => shapes::image(self.size, shapes),
            Content::Raster(bitmap) => Some(ImageData::from_canvas(bitmap)),
            Content::Empty => {
                Pixmap::new(self.size.width(), self.size.height()).map(ImageData::from_canvas)
            }
            Content::Drawing(drawing) => {
                if let Some(session) = RuntimeSession::current() {
                    session
                        .resource::<RefCell<DrawingCache>>()
                        .borrow_mut()
                        .image(self.size, drawing, Instant::now())
                } else {
                    render_drawing(self.size, &drawing)
                }
            }
        }
    }
}

const CACHE_BYTES: usize = 8 * 1024 * 1024;
const CACHE_ENTRIES: usize = 32;
const CACHE_AGE: Duration = Duration::from_secs(30);

#[derive(Default)]
struct DrawingCache {
    entries: VecDeque<Entry>,
    bytes: usize,
}

struct Entry {
    size: IntSize,
    drawing: Drawing,
    image: ImageData,
    used: Instant,
}

impl DrawingCache {
    fn image(&mut self, size: IntSize, drawing: Drawing, now: Instant) -> Option<ImageData> {
        let bytes = rgba_bytes(size)?;
        while self
            .entries
            .back()
            .is_some_and(|entry| now.duration_since(entry.used) >= CACHE_AGE)
        {
            self.evict_oldest();
        }
        if bytes > CACHE_BYTES || !drawing.cacheable() {
            return render_drawing(size, &drawing);
        }
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.size == size && entry.drawing == drawing)
        {
            let mut entry = self.entries.remove(index).expect("matching canvas drawing");
            entry.used = now;
            let image = entry.image.clone();
            self.entries.push_front(entry);
            return Some(image);
        }

        let image = render_drawing(size, &drawing)?;
        while self.bytes + bytes > CACHE_BYTES || self.entries.len() >= CACHE_ENTRIES {
            self.evict_oldest();
        }
        self.bytes += bytes;
        self.entries.push_front(Entry {
            size,
            drawing,
            image: image.clone(),
            used: now,
        });
        Some(image)
    }

    fn evict_oldest(&mut self) {
        self.bytes -= self
            .entries
            .pop_back()
            .expect("cached canvas drawing")
            .image
            .data
            .len();
    }
}

fn rgba_bytes(size: IntSize) -> Option<usize> {
    (size.width() as usize)
        .checked_mul(4)?
        .checked_mul(size.height() as usize)
}

fn render_drawing(size: IntSize, drawing: &Drawing) -> Option<ImageData> {
    let mut bitmap = Pixmap::new(size.width(), size.height())?;
    drawing.draw(&mut bitmap);
    Some(ImageData::from_canvas(bitmap))
}
