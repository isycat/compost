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

/// What a canvas is drawn on. It begins as large as its node, and grows for what is drawn past the node's bounds, as far
/// as `limit`.
pub(super) struct Surface {
    size: IntSize,
    /// Where its corner lies from the corner of the node.
    corner: [i32; 2],
    limit: Bounds,
    content: Option<Content>,
}

/// Left, top, right and bottom, in whole pixels.
type Bounds = [i32; 4];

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

    fn moved(self, by: [i32; 2]) -> Self {
        let by = |at: Transform| at.post_translate(-by[0] as f32, -by[1] as f32);
        match self {
            Self::Gradient(gradient) => Self::Gradient(Gradient {
                transform: by(gradient.transform),
                ..gradient
            }),
            Self::Text(text, transform, ink) => Self::Text(text, by(transform), ink),
        }
    }

    /// What it covers of the node's pixels.
    fn covers(&self) -> Option<Rect> {
        match self {
            Self::Gradient(gradient) => gradient.rect.transform(gradient.transform),
            Self::Text(text, transform, _) => {
                let [wide, tall] = text.metrics().size.map(|side| side as f32);
                Rect::from_xywh(0.0, 0.0, wide, tall)?.transform(*transform)
            }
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
            corner: [0, 0],
            limit: [0, 0, width as i32, height as i32],
            content: Some(Content::Empty),
        })
    }

    /// Lets it grow for what is drawn outside the node, as far as these bounds.
    pub(super) fn growing(mut self, limit: Bounds) -> Self {
        self.limit = limit;
        self
    }

    /// An empty one for what is drawn of this inside `clip`. None where nothing of that shows.
    pub(super) fn layer(&self, clip: Rect) -> Option<Self> {
        let limit = overlap(self.limit, outward(clip)?)?;
        let start = overlap(self.bounds(), limit).unwrap_or([
            limit[0],
            limit[1],
            limit[0] + 1,
            limit[1] + 1,
        ]);
        let mut layer = Self::new((start[2] - start[0]) as u32, (start[3] - start[1]) as u32)?;
        layer.corner = [start[0], start[1]];
        Some(layer.growing(limit))
    }

    fn bounds(&self) -> Bounds {
        let [left, top] = self.corner;
        [
            left,
            top,
            left + self.size.width() as i32,
            top + self.size.height() as i32,
        ]
    }

    /// Puts its corner this far from the corner of the node.
    pub(super) fn lies(&mut self, corner: [i32; 2]) {
        self.corner = corner;
    }

    /// Where its corner lies from the corner of the node.
    pub(super) fn corner(&self) -> [i32; 2] {
        self.corner
    }

    /// `transform`, onto the pixels of [`raster`](Self::raster).
    pub(super) fn onto(&self, transform: Transform) -> Transform {
        let [left, top] = self.corner;
        transform.post_translate(-left as f32, -top as f32)
    }

    /// Makes room for what is drawn over `rect` of the node's pixels.
    pub(super) fn cover(&mut self, rect: Option<Rect>) {
        let Some(wanted) = rect
            .and_then(outward)
            .and_then(|rect| overlap(rect, self.limit))
        else {
            return;
        };
        let now = self.bounds();
        let all = [
            now[0].min(wanted[0]),
            now[1].min(wanted[1]),
            now[2].max(wanted[2]),
            now[3].max(wanted[3]),
        ];
        if all == now {
            return;
        }
        let Some(size) = IntSize::from_wh((all[2] - all[0]) as u32, (all[3] - all[1]) as u32)
        else {
            return;
        };
        if let Some(Content::Raster(before)) = &self.content {
            let Some(mut bitmap) = Pixmap::new(size.width(), size.height()) else {
                return;
            };
            let across = (now[0] - all[0]) as usize * 4;
            let (from, to) = (now[1] - all[1], size.width() as usize * 4);
            let rows = before.data().chunks_exact(before.width() as usize * 4);
            for (row, onto) in rows.zip(bitmap.data_mut().chunks_exact_mut(to).skip(from as usize))
            {
                onto[across..across + row.len()].copy_from_slice(row);
            }
            self.content = Some(Content::Raster(bitmap));
        }
        self.size = size;
        self.corner = [all[0], all[1]];
    }

    /// Makes room for a drawing that waited to be one, and moves it there.
    fn settle(&mut self) {
        let covers = match &self.content {
            Some(Content::Drawing(drawing)) => drawing.covers(),
            _ => return,
        };
        self.cover(covers);
        let corner = self.corner;
        if corner != [0, 0]
            && let Some(Content::Drawing(drawing)) = self.content.take()
        {
            self.content = Some(Content::Drawing(drawing.moved(corner)));
        }
    }

    pub(super) fn size(&self) -> IntSize {
        self.size
    }

    pub(super) fn raster(&mut self) -> Option<&mut Pixmap> {
        if !matches!(self.content, Some(Content::Raster(_))) {
            self.settle();
            let corner = self.corner;
            let content = self.content.take()?;
            let mut bitmap = Pixmap::new(self.size.width(), self.size.height())?;
            match content {
                Content::Drawing(drawing) => drawing.draw(&mut bitmap),
                Content::Shapes(shapes) => {
                    for shape in shapes {
                        shape.moved(corner).draw(&mut bitmap);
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
        self.cover(shape.covers(self.bounds()));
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
        let corner = self.corner;
        if let Some(bitmap) = self.raster() {
            shape.moved(corner).draw(bitmap);
        }
    }

    pub(super) fn draw_gradient(&mut self, gradient: Gradient) {
        if matches!(self.content, Some(Content::Empty)) {
            self.content = Some(Content::Drawing(Drawing::Gradient(gradient)));
        } else {
            let drawing = Drawing::Gradient(gradient);
            self.cover(drawing.covers());
            self.draw_now(drawing);
        }
    }

    pub(super) fn draw_text(&mut self, text: &MeasuredText, transform: Transform, ink: Color) {
        let drawing = Drawing::Text(text.clone(), transform, ink);
        if matches!(self.content, Some(Content::Empty)) && text.short_line() {
            self.content = Some(Content::Drawing(drawing));
        } else {
            self.cover(drawing.covers());
            self.draw_now(drawing);
        }
    }

    fn draw_now(&mut self, drawing: Drawing) {
        // What waits is drawn first, which may make more room.
        if self.raster().is_some() {
            let drawing = drawing.moved(self.corner);
            if let Some(bitmap) = self.raster() {
                drawing.draw(bitmap);
            }
        }
    }

    pub(super) fn distance_glyphs(&self) -> Option<Vec<super::distance_field::DistanceGlyph>> {
        let Content::Drawing(Drawing::Text(text, transform, ink)) = self.content.as_ref()? else {
            return None;
        };
        super::distance_field::commands(text, *transform, *ink, self.size)
    }

    pub(super) fn finish(&mut self) -> Option<ImageData> {
        self.settle();
        let corner = self.corner;
        match self.content.take()? {
            Content::Shapes(shapes) => {
                let shapes = shapes.into_iter().map(|shape| shape.moved(corner));
                shapes::image(self.size, shapes.collect())
            }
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

fn outward(rect: Rect) -> Option<Bounds> {
    let edges = [
        rect.left().floor(),
        rect.top().floor(),
        rect.right().ceil(),
        rect.bottom().ceil(),
    ];
    // A hair over the edge of a pixel shows nothing there.
    let slack = 0.02;
    let near = [rect.left(), rect.top(), rect.right(), rect.bottom()];
    let mut out = [0; 4];
    for (at, edge) in edges.into_iter().enumerate() {
        if !edge.is_finite() {
            return None;
        }
        let over = (near[at] - edge).abs();
        let inward = if at < 2 { 1.0 } else { -1.0 };
        out[at] = (if over > 1.0 - slack {
            edge + inward
        } else {
            edge
        }) as i32;
    }
    Some(out)
}

fn overlap(one: Bounds, other: Bounds) -> Option<Bounds> {
    let both = [
        one[0].max(other[0]),
        one[1].max(other[1]),
        one[2].min(other[2]),
        one[3].min(other[3]),
    ];
    (both[0] < both[2] && both[1] < both[3]).then_some(both)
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
