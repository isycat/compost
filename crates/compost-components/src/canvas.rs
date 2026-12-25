//! Custom two-dimensional drawing in the local pixel coordinates of a layout node.

use std::{cell::RefCell, rc::Rc};

use compost_ui::{
    CallbackWith, Color, DrawModifierContent, DrawModifierContext, DrawModifierNode, Modifier, Px,
    PxPosition, PxSize, RenderInput, compost, modifier::ModifierCapabilityExt as _,
};
use tiny_skia::{FilterQuality, Path, PathBuilder, Pixmap, PixmapPaint, Transform};

pub(crate) mod distance_field;
mod raster;
mod shapes;
mod text;

use crate::{
    painter::Painter,
    pipelines::{
        image::command::ImageCommand,
        text::pipeline::{TextData, color_to_glyphon},
    },
    spacer::spacer,
};

use self::raster::{Gradient, Surface};

pub use text::{MeasuredText, TextMeasurer};

/// A decoded bitmap that can be shared across draw calls.
#[derive(Clone)]
pub struct CanvasBitmap(Rc<Pixmap>);

/// Color, stroke width and compositing mode for a canvas shape.
#[derive(Clone, Copy, PartialEq)]
pub struct CanvasPaint {
    color: Color,
    stroke: Option<f32>,
    round: bool,
    dash: Option<[f32; 2]>,
    clear: bool,
}

/// Lines and curves in local pixel coordinates, for [`DrawScope::draw_path`].
#[derive(Clone, Default)]
pub struct CanvasPath(PathBuilder);

impl CanvasPath {
    /// Creates an empty path.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a new contour at a point.
    pub fn move_to(&mut self, point: [f32; 2]) -> &mut Self {
        self.0.move_to(point[0], point[1]);
        self
    }

    /// Adds a straight line to a point.
    pub fn line_to(&mut self, point: [f32; 2]) -> &mut Self {
        self.0.line_to(point[0], point[1]);
        self
    }

    /// Adds a quadratic curve with one control point.
    pub fn quadratic_to(&mut self, control: [f32; 2], end: [f32; 2]) -> &mut Self {
        self.0.quad_to(control[0], control[1], end[0], end[1]);
        self
    }

    /// Adds a cubic curve with two control points.
    pub fn cubic_to(&mut self, first: [f32; 2], second: [f32; 2], end: [f32; 2]) -> &mut Self {
        self.0
            .cubic_to(first[0], first[1], second[0], second[1], end[0], end[1]);
        self
    }

    /// Closes the current contour.
    pub fn close(&mut self) -> &mut Self {
        self.0.close();
        self
    }

    /// Reads the path data of an SVG, as its `d` attribute has it. `None` where nothing in it can be drawn.
    pub fn from_svg_data(data: &str) -> Option<Self> {
        let quoted = data.replace('&', "&amp;").replace('"', "&quot;");
        let quoted = quoted.replace('<', "&lt;");
        // The outline keeps lines without an area.
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><path fill="none" stroke="black" d="{quoted}"/></svg>"#
        );
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
        let [usvg::Node::Path(path)] = tree.root().children() else {
            return None;
        };
        let mut read = Self::new();
        for segment in path.data().segments() {
            use usvg::tiny_skia_path::PathSegment;
            match segment {
                PathSegment::MoveTo(to) => read.move_to([to.x, to.y]),
                PathSegment::LineTo(to) => read.line_to([to.x, to.y]),
                PathSegment::QuadTo(by, to) => read.quadratic_to([by.x, by.y], [to.x, to.y]),
                PathSegment::CubicTo(a, b, to) => {
                    read.cubic_to([a.x, a.y], [b.x, b.y], [to.x, to.y])
                }
                PathSegment::Close => read.close(),
            };
        }
        Some(read)
    }

    /// Adds a rectangle.
    pub fn add_rect(&mut self, origin: [f32; 2], size: [f32; 2]) -> &mut Self {
        let [left, top] = origin;
        let [right, bottom] = [left + size[0], top + size[1]];
        self.move_to([left, top])
            .line_to([right, top])
            .line_to([right, bottom])
            .line_to([left, bottom])
            .close()
    }

    /// Adds a circle.
    pub fn add_circle(&mut self, center: [f32; 2], radius: f32) -> &mut Self {
        let [x, y] = center;
        if let Some(bounds) =
            tiny_skia::Rect::from_ltrb(x - radius, y - radius, x + radius, y + radius)
        {
            self.0.push_oval(bounds);
        }
        self
    }

    /// Adds a rectangle with the given corner radii, which go clockwise from the top left. The outline, and so its
    /// dashes, begins at the foot of the left side and goes up.
    pub fn add_round_rect(
        &mut self,
        origin: [f32; 2],
        size: [f32; 2],
        radii: [f32; 4],
    ) -> &mut Self {
        let [left, top] = origin;
        let [right, bottom] = [left + size[0], top + size[1]];
        let most = (size[0].min(size[1]) * 0.5).max(0.0);
        let [tl, tr, br, bl] = radii.map(|radius| radius.clamp(0.0, most));
        let bend = 1.0 - 0.552_284_8;
        self.move_to([left, bottom - bl])
            .line_to([left, top + tl])
            .cubic_to(
                [left, top + tl * bend],
                [left + tl * bend, top],
                [left + tl, top],
            )
            .line_to([right - tr, top])
            .cubic_to(
                [right - tr * bend, top],
                [right, top + tr * bend],
                [right, top + tr],
            )
            .line_to([right, bottom - br])
            .cubic_to(
                [right, bottom - br * bend],
                [right - br * bend, bottom],
                [right - br, bottom],
            )
            .line_to([left + bl, bottom])
            .cubic_to(
                [left + bl * bend, bottom],
                [left, bottom - bl * bend],
                [left, bottom - bl],
            )
            .close()
    }
}

impl CanvasPaint {
    /// Draws an outline centered on the path, with width in local pixels.
    pub fn stroke(color: Color, width: f32) -> Self {
        Self {
            color,
            stroke: Some(width),
            round: false,
            dash: None,
            clear: false,
        }
    }

    /// Rounds the ends and corners of an outline.
    pub fn rounded(mut self) -> Self {
        self.round = true;
        self
    }

    /// Breaks an outline into dashes, with the lengths of a dash and of a gap in local pixels.
    pub fn dashed(mut self, dash: f32, gap: f32) -> Self {
        self.dash = Some([dash, gap]);
        self
    }

    /// Removes covered pixels from the current canvas.
    pub fn clear() -> Self {
        Self {
            color: Color::TRANSPARENT,
            stroke: None,
            round: false,
            dash: None,
            clear: true,
        }
    }
}

impl From<Color> for CanvasPaint {
    fn from(color: Color) -> Self {
        Self {
            color,
            stroke: None,
            round: false,
            dash: None,
            clear: false,
        }
    }
}

impl CanvasBitmap {
    /// Decodes a PNG from memory into premultiplied sRGB pixels.
    pub fn from_png(bytes: &[u8]) -> Result<Self, std::io::Error> {
        Pixmap::decode_png(bytes)
            .map(|p| Self(Rc::new(p)))
            .map_err(std::io::Error::other)
    }
}

/// The measured drawing surface and its current transform.
#[derive(Clone)]
pub struct DrawScope {
    surface: Rc<RefCell<Surface>>,
    transform: Transform,
    /// Width in physical pixels.
    pub width: f32,
    /// Height in physical pixels.
    pub height: f32,
}

impl DrawScope {
    fn transformed(&self, local: Transform) -> Self {
        Self {
            surface: Rc::clone(&self.surface),
            transform: self.transform.pre_concat(local),
            width: self.width,
            height: self.height,
        }
    }

    /// Rotates subsequent drawing clockwise around a local pixel position.
    pub fn rotated(&self, degrees: f32, pivot: [f32; 2]) -> Self {
        self.transformed(Transform::from_rotate_at(degrees, pivot[0], pivot[1]))
    }

    /// Scales subsequent drawing around a local pixel position.
    pub fn scaled(&self, x: f32, y: f32, pivot: [f32; 2]) -> Self {
        self.transformed(Transform::from_row(
            x,
            0.,
            0.,
            y,
            pivot[0] * (1. - x),
            pivot[1] * (1. - y),
        ))
    }

    /// Moves subsequent drawing by `x` and `y` local pixels.
    pub fn translated(&self, x: f32, y: f32) -> Self {
        self.transformed(Transform::from_translate(x, y))
    }

    /// Draws what follows with a local step to the right going to `across`, a step down going to `down`, and the local
    /// origin lying at `origin`: turned, scaled and slanted at once.
    pub fn mapped(&self, across: [f32; 2], down: [f32; 2], origin: [f32; 2]) -> Self {
        self.transformed(Transform::from_row(
            across[0], across[1], down[0], down[1], origin[0], origin[1],
        ))
    }

    /// Draws what `content` does only inside a rectangle.
    pub fn clipped_rect(&self, origin: [f32; 2], size: [f32; 2], content: impl FnOnce(&Self)) {
        if size[0] <= 0.0 || size[1] <= 0.0 {
            return;
        }
        let mut path = CanvasPath::new();
        path.add_rect(origin, size);
        self.clipped(&path, content);
    }

    /// Draws what `content` does only inside `path`.
    pub fn clipped(&self, path: &CanvasPath, content: impl FnOnce(&Self)) {
        let Some(path) = path.0.clone().finish() else {
            return;
        };
        let clip = path.bounds().transform(self.transform);
        let Some(layer) = clip.and_then(|clip| self.surface.borrow().layer(clip)) else {
            return;
        };
        let layer = Rc::new(RefCell::new(layer));
        content(&Self {
            surface: Rc::clone(&layer),
            transform: self.transform,
            width: self.width,
            height: self.height,
        });
        let mut layer = layer.borrow_mut();
        if layer.raster().is_none() {
            return;
        }
        let (size, corner) = (layer.size(), layer.corner());
        let Some(mut mask) = tiny_skia::Mask::new(size.width(), size.height()) else {
            return;
        };
        let onto = layer.onto(self.transform);
        mask.fill_path(&path, tiny_skia::FillRule::Winding, true, onto);
        if let Some(layer) = layer.raster() {
            layer.apply_mask(&mask);
            let still = Transform::from_translate(corner[0] as f32, corner[1] as f32);
            self.paint_onto(layer, still, FilterQuality::Nearest);
        }
    }

    fn paint(&self, bitmap: &Pixmap, local: Transform) {
        self.paint_onto(
            bitmap,
            self.transform.pre_concat(local),
            FilterQuality::Bilinear,
        );
    }

    /// Draws `bitmap` where `transform` puts it on the node.
    fn paint_onto(&self, bitmap: &Pixmap, transform: Transform, quality: FilterQuality) {
        let mut surface = self.surface.borrow_mut();
        let [wide, tall] = [bitmap.width(), bitmap.height()].map(|side| side as f32);
        let covers = tiny_skia::Rect::from_xywh(0.0, 0.0, wide, tall);
        surface.cover(covers.and_then(|rect| rect.transform(transform)));
        // What waited to be drawn may have made more room.
        surface.raster();
        let onto = surface.onto(transform);
        if let Some(surface) = surface.raster() {
            let paint = PixmapPaint {
                quality,
                ..Default::default()
            };
            surface.draw_pixmap(0, 0, bitmap.as_ref(), &paint, onto, None);
        }
    }

    /// Draws a rectangle in local pixel coordinates.
    pub fn draw_rect(&self, origin: [f32; 2], size: [f32; 2], paint: impl Into<CanvasPaint>) {
        let paint = paint.into();
        if paint.stroke.is_some() || paint.clear {
            self.draw_path(CanvasPath::new().add_rect(origin, size), paint);
            return;
        }
        let color = paint.color;
        let Some(rect) = tiny_skia::Rect::from_xywh(origin[0], origin[1], size[0], size[1]) else {
            return;
        };
        let mut surface = self.surface.borrow_mut();
        surface.cover(rect.transform(self.transform));
        surface.raster();
        let onto = surface.onto(self.transform);
        if let Some(surface) = surface.raster() {
            let ink = color_to_glyphon(color);
            let mut paint = tiny_skia::Paint::default();
            paint.set_color_rgba8(ink.r(), ink.g(), ink.b(), ink.a());
            shapes::fill_rect(surface, rect, &paint, onto);
        }
    }

    /// Draws a rectangle with uniformly rounded corners in local pixel coordinates.
    pub fn draw_round_rect(
        &self,
        origin: [f32; 2],
        size: [f32; 2],
        radius: f32,
        paint: impl Into<CanvasPaint>,
    ) {
        let paint = paint.into();
        let Some(rect) = tiny_skia::Rect::from_xywh(origin[0], origin[1], size[0], size[1]) else {
            return;
        };
        let radius = radius.clamp(0.0, rect.width().min(rect.height()) * 0.5);
        if radius == 0.0 {
            self.draw_rect(origin, size, paint);
            return;
        }
        let [left, top, right, bottom] = [rect.left(), rect.top(), rect.right(), rect.bottom()];
        let control = radius * 0.552_284_8;
        let mut path = PathBuilder::new();
        path.move_to(left + radius, top);
        path.line_to(right - radius, top);
        path.cubic_to(
            right - radius + control,
            top,
            right,
            top + radius - control,
            right,
            top + radius,
        );
        path.line_to(right, bottom - radius);
        path.cubic_to(
            right,
            bottom - radius + control,
            right - radius + control,
            bottom,
            right - radius,
            bottom,
        );
        path.line_to(left + radius, bottom);
        path.cubic_to(
            left + radius - control,
            bottom,
            left,
            bottom - radius + control,
            left,
            bottom - radius,
        );
        path.line_to(left, top + radius);
        path.cubic_to(
            left,
            top + radius - control,
            left + radius - control,
            top,
            left + radius,
            top,
        );
        path.close();
        if let Some(path) = path.finish() {
            self.paint_path(path, paint);
        }
    }

    /// Draws a circle at the given center and radius in local pixel coordinates.
    pub fn draw_circle(&self, center: [f32; 2], radius: f32, paint: impl Into<CanvasPaint>) {
        let mut paint = paint.into();
        let transform = self.transform;
        if (transform.sx == transform.sy && transform.kx == -transform.ky)
            || (transform.sx == -transform.sy && transform.kx == transform.ky)
        {
            let scale = transform.sx.hypot(transform.ky);
            let mut center = tiny_skia::Point::from_xy(center[0], center[1]);
            transform.map_point(&mut center);
            if let Some(stroke) = &mut paint.stroke {
                *stroke = if *stroke == 0.0 { 1.0 } else { *stroke * scale };
            }
            self.surface.borrow_mut().draw_shape(shapes::Shape::Circle {
                center: [center.x, center.y],
                radius: radius * scale,
                paint,
                clip_normal: None,
            });
            return;
        }
        if let Some(path) = PathBuilder::from_circle(center[0], center[1], radius) {
            self.paint_path(path, paint);
        }
    }

    /// Draws a closed polygon whose vertices are in local pixel coordinates.
    pub fn draw_polygon(&self, points: &[[f32; 2]], paint: impl Into<CanvasPaint>) {
        let Some((first, rest)) = points.split_first() else {
            return;
        };
        let mut path = PathBuilder::new();
        path.move_to(first[0], first[1]);
        for point in rest {
            path.line_to(point[0], point[1]);
        }
        path.close();
        if let Some(path) = path.finish() {
            self.paint_path(path, paint.into());
        }
    }

    /// Draws a path.
    pub fn draw_path(&self, path: &CanvasPath, paint: impl Into<CanvasPaint>) {
        if let Some(path) = path.0.clone().finish() {
            self.paint_path(path, paint.into());
        }
    }

    /// Draws a straight line between two points.
    pub fn draw_line(&self, from: [f32; 2], to: [f32; 2], paint: CanvasPaint) {
        self.draw_path(CanvasPath::new().move_to(from).line_to(to), paint);
    }

    /// Draws an elliptical arc clockwise from the positive horizontal axis in degrees.
    pub fn draw_arc(
        &self,
        origin: [f32; 2],
        size: [f32; 2],
        start: f32,
        sweep: f32,
        use_center: bool,
        paint: impl Into<CanvasPaint>,
    ) {
        if !start.is_finite()
            || !sweep.is_finite()
            || sweep == 0.0
            || size.iter().any(|&v| !v.is_finite() || v <= 0.0)
        {
            return;
        }
        let radii = [size[0] * 0.5, size[1] * 0.5];
        let center = [origin[0] + radii[0], origin[1] + radii[1]];
        let sweep = sweep.clamp(-360.0, 360.0);
        let paint = paint.into();
        if radii[0] == radii[1] && paint.stroke.is_none() {
            if sweep.abs() == 360.0 {
                self.draw_circle(center, radii[0], paint);
                return;
            }
            if sweep.abs() == 180.0 && self.transform.is_identity() {
                let (ny, nx) = (start + sweep * 0.5).to_radians().sin_cos();
                self.surface.borrow_mut().draw_shape(shapes::Shape::Circle {
                    center,
                    radius: radii[0],
                    paint,
                    clip_normal: Some([nx, ny]),
                });
                return;
            }
        }
        let segments = (sweep.abs() / 90.0).ceil() as usize;
        let step = sweep.to_radians() / segments as f32;
        let tangent = (4.0 / 3.0) * (step * 0.25).tan();
        let position = |angle: f32| {
            [
                center[0] + radii[0] * angle.cos(),
                center[1] + radii[1] * angle.sin(),
            ]
        };
        let mut angle = start.to_radians();
        let mut point = position(angle);
        let mut path = PathBuilder::new();
        if use_center {
            path.move_to(center[0], center[1]);
            path.line_to(point[0], point[1]);
        } else {
            path.move_to(point[0], point[1]);
        }
        for _ in 0..segments {
            let first = [
                point[0] - tangent * radii[0] * angle.sin(),
                point[1] + tangent * radii[1] * angle.cos(),
            ];
            angle += step;
            point = position(angle);
            path.cubic_to(
                first[0],
                first[1],
                point[0] + tangent * radii[0] * angle.sin(),
                point[1] - tangent * radii[1] * angle.cos(),
                point[0],
                point[1],
            );
        }
        if use_center || sweep.abs() == 360.0 {
            path.close();
        }
        if let Some(path) = path.finish() {
            self.paint_path(path, paint);
        }
    }

    fn paint_path(&self, path: Path, style: CanvasPaint) {
        self.surface.borrow_mut().draw_shape(shapes::Shape::Path {
            path,
            transform: self.transform,
            style,
        });
    }

    /// Fills the drawing bounds with a clamped linear gradient in local pixel coordinates.
    pub fn draw_linear_gradient(&self, start: [f32; 2], end: [f32; 2], stops: &[(f32, Color)]) {
        self.draw_gradient(false, start, end, stops);
    }

    /// Fills the drawing bounds with a clamped gradient that spreads `radius` pixels round `center`.
    pub fn draw_radial_gradient(&self, center: [f32; 2], radius: f32, stops: &[(f32, Color)]) {
        self.draw_gradient(true, center, [center[0] + radius, center[1]], stops);
    }

    fn draw_gradient(&self, radial: bool, start: [f32; 2], end: [f32; 2], stops: &[(f32, Color)]) {
        let Some(rect) = tiny_skia::Rect::from_xywh(0., 0., self.width, self.height) else {
            return;
        };
        let stops = stops
            .iter()
            .map(|(at, color)| {
                let ink = color_to_glyphon(*color);
                tiny_skia::GradientStop::new(
                    *at,
                    tiny_skia::Color::from_rgba8(ink.r(), ink.g(), ink.b(), ink.a()),
                )
            })
            .collect();
        self.surface.borrow_mut().draw_gradient(Gradient {
            radial,
            start,
            end,
            stops,
            rect,
            transform: self.transform,
        });
    }

    /// Draws a bitmap into a destination rectangle.
    pub fn draw_image(&self, bitmap: &CanvasBitmap, origin: [f32; 2], size: [f32; 2]) {
        self.paint(
            &bitmap.0,
            Transform::from_row(
                size[0] / bitmap.0.width() as f32,
                0.,
                0.,
                size[1] / bitmap.0.height() as f32,
                origin[0],
                origin[1],
            ),
        );
    }

    /// Draws what `painter` shows into a rectangle, all of it in `tint`. It draws nothing while the painter is still
    /// being read, and is drawn again once it has been.
    pub fn draw_painter(&self, painter: &Painter, origin: [f32; 2], size: [f32; 2], tint: Color) {
        match painter.clone().resolve() {
            Some(Painter::Vector(vector)) => {
                let at = |index: u32| {
                    let [x, y] = vector.vertices[index as usize].position;
                    [origin[0] + x * size[0], origin[1] + y * size[1]]
                };
                let mut path = PathBuilder::new();
                for corners in vector.indices.chunks_exact(3) {
                    let [a, mut b, mut c] = [at(corners[0]), at(corners[1]), at(corners[2])];
                    // All one way round, so that two sharing an edge leave no seam along it.
                    if (b[0] - a[0]) * (c[1] - a[1]) < (b[1] - a[1]) * (c[0] - a[0]) {
                        std::mem::swap(&mut b, &mut c);
                    }
                    path.move_to(a[0], a[1]);
                    path.line_to(b[0], b[1]);
                    path.line_to(c[0], c[1]);
                    path.close();
                }
                if let Some(path) = path.finish() {
                    self.paint_path(path, tint.into());
                }
            }
            Some(Painter::Raster(raster)) => {
                let Some(mut bitmap) = Pixmap::new(raster.width, raster.height) else {
                    return;
                };
                let ink = color_to_glyphon(tint);
                for (pixel, rgba) in bitmap
                    .pixels_mut()
                    .iter_mut()
                    .zip(raster.data.chunks_exact(4))
                {
                    let alpha = (u16::from(ink.a()) * u16::from(rgba[3]) / 255) as u8;
                    *pixel = tiny_skia::ColorU8::from_rgba(ink.r(), ink.g(), ink.b(), alpha)
                        .premultiply();
                }
                self.draw_image(&CanvasBitmap(Rc::new(bitmap)), origin, size);
            }
            _ => {}
        }
    }

    /// Draws a measured paragraph at its top-left layout origin.
    pub fn draw_text(&self, text: &MeasuredText, origin: [f32; 2], ink: Color) {
        self.surface.borrow_mut().draw_text(
            text,
            self.transform.pre_translate(origin[0], origin[1]),
            ink,
        );
    }
}

#[derive(Clone, PartialEq)]
struct CanvasDraw {
    draws: CallbackWith<DrawScope>,
    /// Over the content, and not behind it.
    over: bool,
}

impl DrawModifierNode for CanvasDraw {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        if self.over {
            content.draw(ctx.render_input);
        }
        let input = &mut *ctx.render_input;
        if let Some(size) = input.metadata_mut().computed_data() {
            let w = size.width.positive();
            let h = size.height.positive();
            // Nothing of it shows past a clip of its own node; without one, this far is further than any part reaches.
            let limit = match input.clip_bounds() {
                Some(clip) => {
                    let clip = clip.outward();
                    [clip.x.0, clip.y.0, clip.right().0, clip.bottom().0]
                }
                None => [-REACH, -REACH, w as i32 + REACH, h as i32 + REACH],
            };
            if let Some(surface) = Surface::new(w, h) {
                let surface = Rc::new(RefCell::new(surface.growing(limit)));
                self.draws.call(DrawScope {
                    surface: Rc::clone(&surface),
                    transform: Transform::identity(),
                    width: w as f32,
                    height: h as f32,
                });
                let glyphs = surface.borrow().distance_glyphs();
                if let Some(glyphs) = glyphs {
                    for command in glyphs {
                        input
                            .metadata_mut()
                            .fragment_mut()
                            .push_draw_command(command);
                    }
                } else {
                    push_surface(input, &mut surface.borrow_mut());
                }
            }
        }
        if !self.over {
            content.draw(input);
        }
    }
}

/// How many pixels past its node a canvas is drawn, where nothing cuts it off sooner.
const REACH: i32 = 512;

/// Shows `surface` where it lies on the node.
fn push_surface(input: &mut RenderInput<'_>, surface: &mut Surface) {
    let Some(data) = surface.finish() else {
        return;
    };
    let (size, corner) = (surface.size(), surface.corner());
    let node = input.metadata_mut().computed_data();
    let within = corner == [0, 0]
        && node.is_some_and(|node| {
            [node.width.positive(), node.height.positive()] == [size.width(), size.height()]
        });
    let mut metadata = input.metadata_mut();
    let fragment = metadata.fragment_mut();
    let index = fragment.push_draw_command(ImageCommand {
        data,
        opacity: 1.,
        filter_quality: crate::image::FilterQuality::Low,
        tint: None,
    });
    if !within && let Some(op) = fragment.ops_mut().get_mut(index as usize) {
        op.position_override = Some(PxPosition::new(Px(corner[0]), Px(corner[1])));
        op.size_override = Some(PxSize::new(
            Px(size.width() as i32),
            Px(size.height() as i32),
        ));
    }
}

/// Draws the outlines of a paragraph's letters, `width` pixels wide.
pub(crate) fn stroke_text(input: &mut RenderInput<'_>, text: &TextData, width: f32, ink: Color) {
    let Some(size) = input.metadata_mut().computed_data() else {
        return;
    };
    // A corner may reach as far again, and a letter a little out of its line.
    let reach = width.ceil() as u32 + 2;
    let Some(mut surface) = Surface::new(
        size.width.positive() + reach * 2,
        size.height.positive() + reach * 2,
    ) else {
        return;
    };
    if let Some(bitmap) = surface.raster() {
        text::stroke(text, bitmap, reach as f32, width, ink);
    }
    surface.lies([-(reach as i32); 2]);
    push_surface(input, &mut surface);
}

/// Draws behind the wrapped content in local pixel coordinates.
/// State read by the callback invalidates paint. What is drawn past the bounds shows there too, unless a clip cuts it off.
pub fn draw_behind(modifier: Modifier, on_draw: impl Into<CallbackWith<DrawScope>>) -> Modifier {
    modifier.push_draw(CanvasDraw {
        draws: on_draw.into(),
        over: false,
    })
}

/// [`draw_behind`], over the wrapped content.
pub(crate) fn draw_over(
    modifier: Modifier,
    on_draw: impl Into<CallbackWith<DrawScope>>,
) -> Modifier {
    modifier.push_draw(CanvasDraw {
        draws: on_draw.into(),
        over: true,
    })
}

/// Draws into the space assigned by the modifier. State read by the callback invalidates paint.
#[compost]
pub fn canvas(on_draw: CallbackWith<DrawScope>, modifier: Option<Modifier>) {
    spacer().modifier(draw_behind(modifier.unwrap_or_default(), on_draw));
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {

    use std::sync::Arc;

    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Dp, RuntimeSession, testing::UiTest};

    use crate::md3::theme::TextStyle;

    use super::*;

    #[test]
    fn svg_path_data_reads_arcs_and_flat_lines() {
        let round = CanvasPath::from_svg_data("M20 22a12 12 0 1 1 24 0a12 12 0 1 1 -24 0z")
            .expect("a circle");
        let bounds = round.0.finish().expect("a path").compute_tight_bounds();
        let bounds = bounds.expect("bounds");
        assert!((bounds.top() - 10.0).abs() < 0.05 && (bounds.bottom() - 34.0).abs() < 0.05);
        assert!(CanvasPath::from_svg_data("M34 38H62M40 14V20").is_some());
        assert!(CanvasPath::from_svg_data("\"<").is_none());
    }

    fn test_gradient(scope: &DrawScope) {
        scope.draw_linear_gradient(
            [0.0, 0.0],
            [28.0, 11.0],
            &[
                (0.0, Color::RED.with_alpha(0.35)),
                (0.25, Color::BLUE),
                (1.0, Color::TRANSPARENT),
            ],
        );
    }

    #[test]
    fn repeated_canvas_text_reuses_pixels_and_respects_paint_and_position() {
        RuntimeSession::new().run(|| {
            let paint = |label: &str, x: f32, ink: Color, eager: bool| {
                let text = MeasuredText::new(label, Dp(11.0), 400);
                rasterize(48, |scope| {
                    if eager {
                        scope.surface.borrow_mut().raster();
                    }
                    scope.draw_text(&text, [x, 0.0], ink);
                })
            };
            let first = paint("Text", 2.0, Color::WHITE, false);
            assert!(first.data.chunks_exact(4).any(|pixel| pixel[3] != 0));
            let repeated = paint("Text", 2.0, Color::WHITE, false);
            assert!(Arc::ptr_eq(&first.data, &repeated.data));
            assert_eq!(first.data, paint("Text", 2.0, Color::WHITE, true).data);
            for (label, x, ink) in [
                ("Text", 5.0, Color::WHITE),
                ("Text", 2.0, Color::BLUE),
                ("Next", 2.0, Color::WHITE),
            ] {
                let changed = paint(label, x, ink, false);
                assert_ne!(first.data, changed.data);
                assert_eq!(changed.data, paint(label, x, ink, true).data);
            }
        });
    }

    #[test]
    fn a_span_of_canvas_text_keeps_its_color_whatever_ink_the_rest_takes() {
        use crate::md3::text::{TextSpan, TextSpanStyle};
        RuntimeSession::new().run(|| {
            let measurer = TextMeasurer::default();
            let style = TextStyle {
                font_size: Dp(20.0),
                line_height: None,
                ..TextStyle::default()
            };
            let blue = [TextSpan::new(3..6, TextSpanStyle::color(Color::BLUE))];
            let paint = |spans: &[TextSpan], ink| {
                let text = measurer.measure_spans("MMMMMM", spans, style, None);
                rasterize(160, |scope| scope.draw_text(&text, [0.0, 0.0], ink)).data
            };
            let mixed = paint(&blue, Color::RED);
            let has = |of: fn(&[u8]) -> bool| mixed.chunks_exact(4).any(of);
            assert!(has(|pixel| pixel[0] > 200
                && pixel[2] == 0
                && pixel[3] > 200));
            assert!(has(|pixel| pixel[2] > 200
                && pixel[0] == 0
                && pixel[3] > 200));
            assert_ne!(mixed, paint(&[], Color::RED));
        });
    }

    #[test]
    fn canvas_text_is_as_sharp_at_any_height_as_on_a_whole_pixel() {
        RuntimeSession::new().run(|| {
            let text = MeasuredText::new("Text", Dp(11.0), 400);
            let at = |y| rasterize(48, |scope| scope.draw_text(&text, [2.0, y], Color::WHITE)).data;
            let whole = at(0.0);
            assert_eq!(at(0.3), whole);
            assert_ne!(at(1.0), whole);
        });
    }

    #[test]
    fn a_straight_line_or_rectangle_covers_what_it_covers_of_each_pixel() {
        RuntimeSession::new().run(|| {
            let line = rasterize(8, |scope| {
                scope.draw_line(
                    [3.4, 0.0],
                    [3.4, 8.0],
                    CanvasPaint::stroke(Color::WHITE, 2.0),
                );
            });
            let rect = rasterize(8, |scope| {
                (scope.translated(0.4, 0.0)).draw_rect([2.0, 0.0], [2.0, 8.0], Color::WHITE);
            });
            for drawn in [line, rect] {
                let row: Vec<_> = (1..6).map(|x| drawn.data[(4 * 8 + x) * 4 + 3]).collect();
                for (alpha, covered) in row.iter().zip([0.0, 0.6, 1.0, 0.4, 0.0]) {
                    assert!(
                        (f32::from(*alpha) / 255.0 - covered).abs() < 0.02,
                        "{row:?}"
                    );
                }
            }
        });
    }

    #[test]
    fn a_line_on_the_edge_covers_as_much_of_a_pixel_as_one_inside() {
        let paint = |width| CanvasPaint::stroke(Color::WHITE, width);
        for width in [0.6, 1.0, 1.5, 2.0] {
            let image = rasterize(16, |scope| {
                scope.draw_line([0.0, 0.0], [0.0, 16.0], paint(width));
                scope.draw_line([8.0, 0.0], [8.0, 16.0], paint(width));
                scope.clipped_rect([12.0, 0.0], [4.0, 16.0], |scope| {
                    scope.draw_line([12.0, 0.0], [12.0, 16.0], paint(width));
                });
            });
            let row: Vec<u8> = image.data[8 * 64..9 * 64]
                .iter()
                .skip(3)
                .step_by(4)
                .copied()
                .collect();
            assert!(
                [row[0], row[12]]
                    .iter()
                    .all(|edge| edge.abs_diff(row[8]) <= 1)
            );
        }
    }

    #[test]
    fn a_measured_line_is_as_high_as_its_style_says_with_its_text_in_the_middle() {
        RuntimeSession::new().run(|| {
            let measurer = TextMeasurer::keeping(2);
            let style = TextStyle {
                line_height: None,
                ..TextStyle::default()
            };
            let natural = measurer.measure_style("Name", style).metrics();
            let line = Dp(f64::from(natural.size[1]) + 10.0);
            let tall = TextStyle {
                line_height: Some(line),
                ..style
            };
            let tall = measurer.measure_style("Name", tall).metrics();
            assert_eq!(tall.size, [natural.size[0], natural.size[1] + 10]);
            assert!((tall.first_baseline - natural.first_baseline - 5.0).abs() <= 0.5);
        });
    }

    #[test]
    fn a_measured_line_ends_in_an_ellipsis_where_it_is_too_wide() {
        RuntimeSession::new().run(|| {
            let measurer = TextMeasurer::keeping(2);
            let style = TextStyle::default();
            let natural = measurer.measure_style("A rather long name", style);
            let [wide, tall] = natural.metrics().size;
            let roomy = measurer.measure_line("A rather long name", style, wide as f32 + 1.0);
            assert_eq!(roomy.metrics().size, [wide, tall]);
            let cut = measurer.measure_line("A rather long name", style, wide as f32 / 2.0);
            assert!(cut.metrics().size[0] <= wide / 2);
            assert_eq!(cut.metrics().size[1], tall);
        });
    }

    #[test]
    fn drawing_is_slanted_by_where_its_steps_go_and_kept_inside_a_rectangle() {
        let image = rasterize(16, |scope| {
            scope.clipped_rect([0.0, 0.0], [16.0, 8.0], |scope| {
                // A step to the right goes down, and a step down goes to the left.
                let turned = scope.mapped([0.0, 1.0], [-1.0, 0.0], [10.0, 2.0]);
                turned.draw_rect([0.0, 0.0], [12.0, 4.0], Color::RED);
            });
        });
        let filled = |x: usize, y: usize| image.data[(y * 16 + x) * 4 + 3] == 255;
        assert!(filled(6, 2) && filled(9, 7));
        assert!(!filled(5, 4) && !filled(10, 4) && !filled(8, 1));
        assert!(!filled(8, 8), "it is cut off below the rectangle");
    }

    fn rasterize(width: u32, paint: impl FnOnce(&DrawScope)) -> crate::image::ImageData {
        let surface = Rc::new(RefCell::new(Surface::new(width, 16).unwrap()));
        paint(&DrawScope {
            surface: Rc::clone(&surface),
            transform: Transform::identity(),
            width: width as f32,
            height: 16.0,
        });
        surface.borrow_mut().finish().unwrap()
    }

    #[test]
    fn repeated_canvas_shapes_share_pixels_and_repaint_after_geometry_or_paint_changes() {
        RuntimeSession::new().run(|| {
            let draw = |radius, ink, eager| {
                rasterize(20, |scope| {
                    if eager {
                        scope.surface.borrow_mut().raster();
                    }
                    scope.draw_circle([8.5, 6.25], radius, ink);
                    scope.draw_polygon(&[[2.0, 3.0], [8.0, 1.0], [9.0, 5.0]], CanvasPaint::clear());
                })
            };
            let first = draw(5.5, Color::RED, false);
            assert!(Arc::ptr_eq(&first.data, &draw(5.5, Color::RED, false).data));
            assert_eq!(first, draw(5.5, Color::RED, true));
            assert_ne!(first, draw(5.0, Color::RED, false));
            assert_ne!(first, draw(5.5, Color::BLUE, false));
        });
    }

    #[test]
    fn a_clear_sector_removes_only_covered_pixels_and_accepts_a_later_outline() {
        let image = rasterize(16, |scope| {
            scope.draw_polygon(
                &[[1.0, 1.0], [15.0, 1.0], [15.0, 15.0], [1.0, 15.0]],
                Color::RED,
            );
            scope.draw_arc(
                [2.0, 2.0],
                [12.0, 12.0],
                -90.0,
                180.0,
                true,
                CanvasPaint::clear(),
            );
            scope.draw_circle([8.0, 8.0], 5.5, CanvasPaint::stroke(Color::BLUE, 2.0));
        });
        let pixel = |x, y| &image.data[(y * 16 + x) * 4..][..4];
        assert_eq!(pixel(0usize, 0usize), [0, 0, 0, 0]);
        assert_eq!(pixel(6, 8), [255, 0, 0, 255]);
        assert_eq!(pixel(10, 8), [0, 0, 0, 0]);
        assert_eq!(pixel(13, 8), [0, 0, 255, 255]);
    }

    #[test]
    fn canvas_reuses_exact_gradient_pixels_across_independent_paints_in_one_session() {
        let session = RuntimeSession::new();
        let (first, again, eager, resized) = session.run(|| {
            let first = rasterize(32, test_gradient);
            let again = rasterize(32, test_gradient);
            let eager = rasterize(32, |scope| {
                scope.surface.borrow_mut().raster();
                test_gradient(scope);
            });
            let resized = rasterize(33, test_gradient);
            (first, again, eager, resized)
        });
        assert_eq!(first, eager);
        assert!(Arc::ptr_eq(&first.data, &again.data));
        assert_eq!(resized.width, 33);
        assert!(!Arc::ptr_eq(&first.data, &resized.data));
    }

    #[test]
    fn canvas_composites_deferred_gradients_in_the_original_order() {
        RuntimeSession::new().run(|| {
            let paint = |scope: &DrawScope| {
                test_gradient(scope);
                scope.draw_rect([2.0, 1.0], [15.0, 10.0], Color::WHITE.with_alpha(0.4));
                test_gradient(&scope.rotated(17.0, [11.0, 3.0]));
            };
            let deferred = rasterize(32, paint);
            let eager = rasterize(32, |scope| {
                scope.surface.borrow_mut().raster();
                paint(scope);
            });
            assert_eq!(deferred, eager);
            assert_ne!(deferred, rasterize(32, test_gradient));
        });
    }
    use crate::{boxed::boxed, modifier::ModifierExt as _};

    #[cfg(target_os = "windows")]
    #[test]
    fn canvas_text_preserves_natural_baselines_and_trailing_empty_lines() {
        for (density, line_height, first, empty_first) in [
            (1.0, 32, 26.039307, 25.628662),
            (1.5, 47, 38.05896, 38.442993),
        ] {
            let mut view = UiTest::new().scale_factor(density).content(|| {
                boxed();
            });
            view.frame();
            view.run(|| {
                for weight in [400, 600, 900] {
                    for label in ["M-A", "M-A\n", "M-A\n漢😀", "\n", ""] {
                        let metrics = MeasuredText::new(label, Dp(23.75), weight).metrics();
                        let lines = if label.contains('\n') { 2 } else { 1 };
                        assert_eq!(metrics.line_count, lines, "{label:?} at {density}");
                        assert_eq!(metrics.size[1], lines * line_height);
                        let baseline = if label.is_empty() { empty_first } else { first };
                        assert!((metrics.first_baseline - baseline).abs() < 0.001);
                        assert!(
                            (metrics.last_baseline
                                - baseline
                                - (lines - 1) as f32 * line_height as f32)
                                .abs()
                                < 0.001
                        );
                    }
                }
            });
        }
    }

    #[test]
    fn canvas_text_measurer_reuses_current_layouts_and_updates_after_density_and_font_changes() {
        let session = compost_ui::RuntimeSession::new();
        session.run(|| {
            let measurer = TextMeasurer::default();
            let measure = || measurer.measure("Measured canvas text", Dp(20.0), 400);
            let original = measure();
            assert!(Rc::ptr_eq(&original, &measure()));
            compost_ui::dp::set_scale_factor(1.5);
            let scaled = measure();
            assert!(scaled.metrics().size[0] > original.metrics().size[0]);
            assert!(Rc::ptr_eq(&scaled, &measure()));
            let mut fonts = crate::pipelines::text::pipeline::write_font_system();
            fonts.db_mut().load_font_data(
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/assets/Roboto-Regular.ttf"
                ))
                .to_vec(),
            );
            fonts.db_mut().set_sans_serif_family("Roboto");
            drop(fonts);
            let updated = measure();
            assert!(!Rc::ptr_eq(&scaled, &updated));
            assert_eq!(
                updated.metrics(),
                MeasuredText::new("Measured canvas text", Dp(20.0), 400).metrics()
            );
        });
    }

    type Given = Rc<std::cell::Cell<Option<compost_ui::State<i32>>>>;

    #[compost]
    fn told_drawing(#[prop(skip_eq)] given: Given, #[prop(skip_eq)] drawn: Rc<RefCell<Vec<i32>>>) {
        let state = compost_ui::remember(|| 1);
        given.set(Some(state));
        let now = state.get();
        let modifier = Modifier::new().size(Dp(10.0), Dp(10.0));
        crate::boxed::boxed().modifier(draw_behind(modifier, move |_: DrawScope| {
            drawn.borrow_mut().push(now);
        }));
    }

    #[test]
    fn a_drawing_is_made_again_when_what_it_was_given_changes() {
        let given = Given::default();
        let kept = given.clone();
        let drawn = Rc::new(RefCell::new(Vec::new()));
        let log = drawn.clone();
        let mut ui = UiTest::new()
            .viewport(40, 40)
            .record_scene()
            .content(move || {
                told_drawing(kept.clone(), log.clone());
            });
        ui.frames(2);
        ui.run(|| given.get().expect("a state").set(2));
        ui.frames(2);
        assert_eq!(drawn.borrow().last(), Some(&2));
    }

    #[test]
    fn canvas_round_rect_and_circle_fill_only_their_local_paths() {
        let scope = DrawScope {
            surface: Rc::new(RefCell::new(Surface::new(20, 12).unwrap())),
            transform: Transform::identity(),
            width: 20.0,
            height: 12.0,
        };
        scope.draw_round_rect([2.0, 0.0], [16.0, 10.0], 5.0, Color::RED);
        scope.draw_circle([10.0, 5.0], 3.0, Color::BLUE);
        let mut surface = scope.surface.borrow_mut();
        let pixels = surface.raster().unwrap();
        assert_eq!(pixels.pixel(2, 0).unwrap().alpha(), 0);
        assert_eq!(pixels.pixel(5, 5).unwrap().red(), 255);
        assert_eq!(pixels.pixel(10, 5).unwrap().blue(), 255);
        assert_eq!(pixels.pixel(10, 10).unwrap().alpha(), 0);
    }

    #[test]
    #[ignore = "Requires a native GPU adapter for canvas compositing"]
    fn a_rotated_shape_clip_moves_with_its_content_beyond_the_original_bounds() {
        let mut view = UiTest::new()
            .viewport(16, 16)
            .rendered(crate::CompostComponents)
            .content(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                    .alignment(crate::alignment::Alignment::Center)
                    .children(|| {
                        compost_ui::geometry::rotated_box(90.0)
                            .modifier(Modifier::new().size(Dp(12.0), Dp(4.0)))
                            .child(|| {
                                canvas(|scope: DrawScope| {
                                    scope.draw_rect(
                                        [0.0, 0.0],
                                        [scope.width, scope.height],
                                        Color::RED,
                                    );
                                })
                                .modifier(
                                    Modifier::new()
                                        .fill_max_size()
                                        .clip_shape(crate::shape_def::Shape::Ellipse),
                                );
                            });
                    });
            });
        view.frames(4);
        let pixels = view.read_pixels();
        let pixel = |x: usize, y: usize| &pixels[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4];
        assert_eq!(pixel(8, 3), [255, 0, 0, 255]);
        assert_eq!(pixel(6, 2), [0, 0, 0, 255]);
        assert_eq!(pixel(3, 8), [0, 0, 0, 255]);
    }

    #[test]
    #[ignore = "Requires a native GPU adapter for canvas compositing"]
    fn a_canvas_shows_what_it_draws_past_its_node_unless_something_clips_it() {
        let outlined = |clips: bool| {
            let mut view = UiTest::new()
                .viewport(16, 16)
                .rendered(crate::CompostComponents)
                .content(move || {
                    let ground = Modifier::new().fill_max_size().background(Color::BLACK);
                    boxed().modifier(ground).children(move || {
                        let small = Modifier::new()
                            .offset(Dp(4.0), Dp(4.0))
                            .size(Dp(8.0), Dp(8.0));
                        let small = if clips { small.clip_to_bounds() } else { small };
                        canvas(|scope: DrawScope| {
                            scope.draw_rect([-2.0, -2.0], [12.0, 12.0], Color::RED);
                        })
                        .modifier(small);
                    });
                });
            view.frames(4);
            view.read_pixels()
        };
        let red = |pixels: &[u8], x: usize, y: usize| pixels[(y * 16 + x) * 4] == 255;
        let (free, clipped) = (outlined(false), outlined(true));
        assert!(red(&free, 2, 2) && red(&free, 13, 13) && !red(&free, 1, 8));
        assert!(red(&clipped, 4, 4) && red(&clipped, 11, 11));
        assert!(!red(&clipped, 3, 8) && !red(&clipped, 12, 8));
    }

    #[test]
    #[ignore = "Requires a native GPU adapter for canvas compositing"]
    fn transformed_canvas_group_pixels_match_compose_at_both_densities() {
        for extent in [16_u32, 24] {
            let view = UiTest::new()
                .viewport(extent, extent)
                .scale_factor(f64::from(extent) / 16.)
                .rendered(crate::CompostComponents);
            let degrees = view.state(0.0);
            let mut view = view.content(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                    .children(move || {
                        canvas(|scope: DrawScope| {
                            scope.draw_rect(
                                [scope.width / 2., 0.],
                                [scope.width / 2., scope.height],
                                Color::BLUE,
                            );
                        })
                        .modifier(Modifier::new().fill_max_size());
                        compost_ui::geometry::rotated_box(degrees.get())
                            .modifier(Modifier::new().fill_max_size().alpha(0.5))
                            .child(|| {
                                canvas(|scope: DrawScope| {
                                    let unit = scope.width / 8.0;
                                    scope.draw_rect([unit, unit], [4.0 * unit; 2], Color::WHITE);
                                })
                                .modifier(Modifier::new().fill_max_size());
                                canvas(|scope: DrawScope| {
                                    let unit = scope.width / 8.0;
                                    scope.draw_rect([3.0 * unit; 2], [4.0 * unit; 2], Color::RED);
                                })
                                .modifier(Modifier::new().fill_max_size());
                            });
                    });
            });
            view.frames(2);
            let unrotated = view.read_pixels();
            view.run(|| degrees.set(90.0));
            view.frames(4);
            let expected = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                "tests/fixtures/compose-canvas/kotlin-canvas-{extent}.png"
            ));
            let expected = image::open(expected)
                .expect("Kotlin canvas fixture")
                .to_rgba8();
            let rotated = view.read_pixels();
            assert_ne!(
                unrotated, rotated,
                "turning the retained subtree must repaint it"
            );
            assert_eq!(rotated, *expected.as_raw(), "{extent} px");
        }
    }
}
