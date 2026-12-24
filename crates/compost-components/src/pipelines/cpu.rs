//! CPU rasterization of component scenes into premultiplied RGBA pixels.

use compost_ui::{
    Color, Px, PxPosition, PxRect,
    render::{AlphaMask, ClipRegion, ClipShape, Command, CpuRenderer, DrawGeometry, RenderGraph},
};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, PixmapRef, Transform};

use super::{
    divider::DividerCommand,
    image::command::ImageCommand,
    image_vector::command::{ImageVectorCommand, VectorTintMode},
    shape::command::{ShapeCommand, rect_to_uniforms},
    simple_rect::command::SimpleRectCommand,
    text::{command::TextCommand, pipeline::shaping_fonts},
};

/// Software rendering for component draw commands. Unsupported effects return an error.
#[derive(Default)]
pub struct SoftwareRenderer {
    surface: Option<Pixmap>,
    previous: Option<RenderGraph>,
    scratch: Option<Pixmap>,
    glyphs: Option<glyphon::SwashCache>,
}

fn rect_clip(rect: PxRect) -> ClipRegion {
    ClipRegion {
        position: PxPosition {
            x: rect.x.to_f32(),
            y: rect.y.to_f32(),
        },
        size: [rect.width.to_f32(), rect.height.to_f32()],
        shape: ClipShape::RoundedRectangle {
            radii: [0.; 4],
            exponents: [2.; 4],
        },
    }
}

fn layer_bounds(geometry: DrawGeometry, layer: &Pixmap) -> [u32; 4] {
    let bounds = geometry.window_bounds();
    [
        (bounds.x.floor() as u32).min(layer.width()),
        (bounds.y.floor() as u32).min(layer.height()),
        ((bounds.x + bounds.width).ceil() as u32).min(layer.width()),
        ((bounds.y + bounds.height).ceil() as u32).min(layer.height()),
    ]
}

fn surface(width: u32, height: u32) -> Result<Pixmap, String> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels > 64 * 1024 * 1024 {
        return Err("software surface exceeds 64 megapixels".into());
    }
    Pixmap::new(width, height).ok_or_else(|| "invalid software surface size".into())
}

impl CpuRenderer for SoftwareRenderer {
    fn pixels(&self) -> &[u8] {
        self.surface.as_ref().map_or(&[], Pixmap::data)
    }

    fn render(&mut self, graph: &RenderGraph, width: u32, height: u32) -> Result<(), String> {
        let mut clips = Vec::new();
        let mut partial = None;
        let mut target = match self.surface.take() {
            Some(mut image) if image.width() == width && image.height() == height => {
                if let Some((damage, commands)) = self
                    .previous
                    .take()
                    .and_then(|previous| graph.repaint_since(&previous))
                {
                    let viewport =
                        PxRect::new(Px::ZERO, Px::ZERO, Px(width as i32), Px(height as i32));
                    let Some(rect) = damage.intersection(&viewport) else {
                        self.surface = Some(image);
                        self.previous = Some(graph.clone());
                        return Ok(());
                    };
                    for y in rect.y.0..rect.y.0 + rect.height.0 {
                        let offset = (y as usize * width as usize + rect.x.0 as usize) * 4;
                        image.data_mut()[offset..offset + rect.width.0 as usize * 4].fill(0);
                    }
                    clips.push(rect_clip(rect));
                    partial = Some(commands);
                } else {
                    image.data_mut().fill(0);
                }
                image
            }
            _ => surface(width, height)?,
        };
        let mut scratch = self
            .scratch
            .take()
            .filter(|image| image.width() == width && image.height() == height);
        let mut layers = Vec::new();
        let mut fonts = None;
        for (command, geometry) in partial.as_ref().unwrap_or(graph).commands() {
            match command {
                Command::ClipPush(rect) => clips.push(rect_clip(*rect)),
                Command::ShapeClipPush(region) => clips.push(*region),
                Command::ClipPop => {
                    clips.pop().ok_or("unbalanced clip")?;
                }
                Command::AlphaMaskPush(AlphaMask::Transformed) => {
                    return Err("unsupported transformed software layer".into());
                }
                Command::AlphaMaskPush(mask) => {
                    if layers.len() >= 8
                        || u64::from(width) * u64::from(height) * (layers.len() as u64 + 2)
                            > 64 * 1024 * 1024
                    {
                        return Err("software layer budget exceeded".into());
                    }
                    layers.push((target, *mask, geometry));
                    target = if let Some(mut layer) = scratch.take() {
                        // Only the input rectangle is sampled when the layer is popped.
                        let [left, top, right, bottom] = layer_bounds(geometry, &layer);
                        if right > left {
                            for y in top..bottom {
                                let start = (y * width + left) as usize * 4;
                                layer.data_mut()[start..start + (right - left) as usize * 4]
                                    .fill(0);
                            }
                        }
                        layer
                    } else {
                        surface(width, height)?
                    };
                }
                Command::AlphaMaskPop => {
                    let (mut parent, mask, bounds) = layers.pop().ok_or("unbalanced layer")?;
                    Canvas {
                        target: &mut parent,
                        clips: &clips,
                    }
                    .composite(bounds, mask, &target)?;
                    if target.data().len() <= 16 * 1024 * 1024 {
                        scratch = Some(target);
                    }
                    target = parent;
                }
                Command::Draw(draw) => {
                    let mut canvas = Canvas {
                        target: &mut target,
                        clips: &clips,
                    };
                    let origin = geometry.window_origin();
                    let size = geometry.window_size();
                    if let Some(rect) = draw.downcast_ref::<SimpleRectCommand>() {
                        canvas.fill(origin, size, rect.color, [0.; 4], None);
                    } else if let Some(shape) = draw.downcast_ref::<ShapeCommand>() {
                        canvas.shape(geometry, shape)?;
                    } else if let Some(divider) = draw.downcast_ref::<DividerCommand>() {
                        let mut extent = size;
                        extent[usize::from(!divider.vertical)] =
                            divider.stroke * geometry.local_to_window.scale();
                        canvas.fill(origin, extent, divider.color, [0.; 4], None);
                    } else if let Some(text) = draw.downcast_ref::<TextCommand>() {
                        let cache = self.glyphs.get_or_insert_with(glyphon::SwashCache::new);
                        canvas.text(
                            geometry,
                            text,
                            cache,
                            fonts.get_or_insert_with(shaping_fonts),
                        )?;
                    } else if let Some(image) = draw.downcast_ref::<ImageCommand>() {
                        canvas.image(geometry, image)?;
                    } else if let Some(vector) = draw.downcast_ref::<ImageVectorCommand>() {
                        canvas.vector(geometry, vector)?;
                    } else {
                        return Err(format!(
                            "unsupported CPU draw {:?}",
                            draw.as_ref().type_id()
                        ));
                    }
                }
                // Nothing here reads what is kept.
                Command::KeepScene => {}
                Command::Compute(_) => return Err("unsupported CPU compute effect".into()),
                Command::PlatformView(_) => return Err("native views require a window".into()),
            }
        }
        if !layers.is_empty() || clips.len() != usize::from(partial.is_some()) {
            return Err("unclosed software drawing scope".into());
        }
        if let Some(cache) = &mut self.glyphs {
            if cache.image_cache.len() > 4096
                || cache
                    .image_cache
                    .values()
                    .flatten()
                    .map(|img| img.data.len())
                    .sum::<usize>()
                    > 8 * 1024 * 1024
            {
                cache.image_cache.clear();
            }
        }
        self.previous = Some(graph.clone());
        self.scratch = scratch;
        self.surface = Some(target);
        Ok(())
    }
}

struct Canvas<'a> {
    target: &'a mut Pixmap,
    clips: &'a [ClipRegion],
}

fn blur(tile: Pixmap, sigma: f32) -> Result<Pixmap, String> {
    if !sigma.is_finite() || sigma > 256. {
        return Err("invalid software blur radius".into());
    }
    let size = tiny_skia::IntSize::from_wh(tile.width(), tile.height())
        .ok_or("invalid blur dimensions")?;
    let source = image::RgbaImage::from_raw(tile.width(), tile.height(), tile.take())
        .ok_or("invalid blur input")?;
    let result = image::imageops::fast_blur(&source, sigma);
    Pixmap::from_vec(result.into_raw(), size).ok_or_else(|| "invalid blur output".into())
}

fn multiply(a: u8, b: u8) -> u8 {
    ((u16::from(a) * u16::from(b) + 127) / 255) as u8
}

fn premultiply([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    [multiply(r, a), multiply(g, a), multiply(b, a), a]
}

fn blend(dst: &mut [u8], src: [u8; 4]) {
    let inverse = 255 - src[3];
    for (channel, value) in dst.iter_mut().zip(src) {
        *channel = value.saturating_add(multiply(*channel, inverse));
    }
}

impl Canvas<'_> {
    fn composite(
        &mut self,
        geometry: DrawGeometry,
        mask: AlphaMask,
        layer: &Pixmap,
    ) -> Result<(), String> {
        let bounds = geometry.window_bounds();
        let [left, top, right, bottom] = layer_bounds(geometry, layer);
        if right <= left || bottom <= top {
            return Ok(());
        }
        let sigma = if let AlphaMask::Blur { sigma_px } = mask {
            sigma_px * geometry.local_to_window.scale()
        } else {
            0.
        };
        let pad = (3. * sigma).ceil().min(768.) as u32;
        let mut tile = surface(right - left + 2 * pad, bottom - top + 2 * pad)?;
        let stride = tile.width() as usize * 4;
        for y in top..bottom {
            let at = ((y * layer.width() + left) * 4) as usize;
            let len = ((right - left) * 4) as usize;
            let dst = (y - top + pad) as usize * stride + pad as usize * 4;
            let row = &mut tile.data_mut()[dst..dst + len];
            row.copy_from_slice(&layer.data()[at..at + len]);
            let alpha = match mask {
                AlphaMask::Uniform(alpha) => alpha,
                AlphaMask::Vertical([start, end]) => {
                    let t = (y as f32 + 0.5 - bounds.y) / bounds.height;
                    if t < start && start > 0. {
                        t / start
                    } else if t > end && end < 1. {
                        (1. - t) / (1. - end)
                    } else {
                        1.
                    }
                }
                AlphaMask::VerticalRamp(points) => {
                    let t = (y as f32 + 0.5 - bounds.y) / bounds.height;
                    let next = points.partition_point(|[place, _]| *place < t);
                    match (
                        next.checked_sub(1).map(|last| points[last]),
                        points.get(next),
                    ) {
                        (Some([from, a]), Some(&[to, b])) => a + (b - a) * (t - from) / (to - from),
                        (None, Some(&[_, only])) | (Some([_, only]), None) => only,
                        (None, None) => 1.,
                    }
                }
                _ => 1.,
            };
            if alpha < 1. {
                let a = (alpha * 255.).round() as u8;
                for c in row {
                    *c = multiply(*c, a);
                }
            }
        }
        if sigma > 0. {
            tile = blur(tile, sigma)?;
        }
        self.blit(
            PxPosition {
                x: left as f32 - pad as f32,
                y: top as f32 - pad as f32,
            },
            tile,
            None,
        );
        Ok(())
    }

    fn pixel(&mut self, x: i32, y: i32, src: [u8; 4]) {
        let width = self.target.width();
        if src[3] == 0 || x < 0 || y < 0 || x as u32 >= width || y as u32 >= self.target.height() {
            return;
        }
        let at = PxPosition {
            x: x as f32 + 0.5,
            y: y as f32 + 0.5,
        };
        if self.clips.iter().any(|clip| !clip.contains(at)) {
            return;
        }
        let index = (y as usize * width as usize + x as usize) * 4;
        blend(&mut self.target.data_mut()[index..index + 4], src);
    }

    fn shape(&mut self, geometry: DrawGeometry, shape: &ShapeCommand) -> Result<(), String> {
        let origin = geometry.window_origin();
        let size = geometry.window_size();
        let scale = geometry.local_to_window.scale();
        match *shape {
            ShapeCommand::Shadow {
                color,
                falloff,
                projection: None,
                ..
            } => {
                let uniforms = rect_to_uniforms(shape, geometry.local_size, origin);
                let width = uniforms.position.z * scale;
                let height = uniforms.position.w * scale;
                let radius = uniforms.border_width * scale;
                if radius <= 0. || width <= 0. || height <= 0. {
                    return Ok(());
                }
                let radii = uniforms.corner_radii.to_array().map(|r| r * scale);
                let exponents = uniforms.corner_g2.to_array();
                let [cx, cy, cw, ch] = uniforms.ripple_params.to_array().map(|v| v * scale);
                let cutout = ClipRegion {
                    position: PxPosition {
                        x: origin.x + cx + (width - cw) * 0.5,
                        y: origin.y + cy + (height - ch) * 0.5,
                    },
                    size: [cw, ch],
                    shape: if uniforms.ripple_color.x < 0. {
                        ClipShape::Ellipse
                    } else {
                        ClipShape::RoundedRectangle {
                            radii: uniforms.ripple_color.to_array().map(|r| r * scale),
                            exponents,
                        }
                    },
                };
                if falloff.is_some() {
                    let [ratio, peak, core, _] = uniforms.border_color.to_array();
                    let paint = premultiply(color.to_srgba8());
                    for y in (origin.y - radius).floor().max(0.) as u32
                        ..((origin.y + height + radius).ceil() as u32).min(self.target.height())
                    {
                        let dy = y as f32 + 0.5 - origin.y - height * 0.5;
                        for x in (origin.x - radius).floor().max(0.) as u32
                            ..((origin.x + width + radius).ceil() as u32).min(self.target.width())
                        {
                            let dx = x as f32 + 0.5 - origin.x - width * 0.5;
                            let corner = match (dx < 0., dy < 0.) {
                                (true, true) => 0,
                                (false, true) => 1,
                                (false, false) => 2,
                                (true, false) => 3,
                            };
                            let r = radii[corner];
                            let qx = dx.abs() - width * 0.5 + r;
                            let qy = dy.abs() - height * 0.5 + r;
                            let d = if r < 0. {
                                ((dx * height / width).hypot(dy) - height * 0.5) * width.min(height)
                                    / height
                            } else if qx <= 0. || qy <= 0. {
                                qx.max(qy) - r
                            } else {
                                qx.hypot(qy) - r
                            };
                            if d >= radius || (core == 0. && d < -ratio * radius) {
                                continue;
                            }
                            if cw > 0.
                                && ch > 0.
                                && cutout.contains(PxPosition {
                                    x: x as f32 + 0.5,
                                    y: y as f32 + 0.5,
                                })
                            {
                                continue;
                            }
                            let t =
                                1. - ((radius - d) / (radius * (1. + ratio))).clamp(0., 1.) * peak;
                            let a = (((-4. * t * t).exp() - 0.018) * 255.).round() as u8;
                            self.pixel(x as i32, y as i32, paint.map(|v| multiply(v, a)));
                        }
                    }
                } else {
                    let pad = (3. * radius).ceil();
                    let mut tile = surface(
                        (width + 2. * pad).ceil() as u32,
                        (height + 2. * pad).ceil() as u32,
                    )?;
                    Canvas {
                        target: &mut tile,
                        clips: &[],
                    }
                    .fill(
                        PxPosition { x: pad, y: pad },
                        [width, height],
                        color,
                        radii,
                        None,
                    );
                    let mut tile = blur(tile, radius)?;
                    let pos = PxPosition {
                        x: origin.x - pad,
                        y: origin.y - pad,
                    };
                    if cw > 0. && ch > 0. {
                        let stride = tile.width() as usize;
                        for (i, pixel) in tile.data_mut().chunks_exact_mut(4).enumerate() {
                            if cutout.contains(PxPosition {
                                x: pos.x + (i % stride) as f32 + 0.5,
                                y: pos.y + (i / stride) as f32 + 0.5,
                            }) {
                                pixel.fill(0);
                            }
                        }
                    }
                    self.blit(pos, tile, None);
                }
            }
            ShapeCommand::GradientBand {
                projection: [u, v, offset],
                interval: [start, end],
                colors,
            } => {
                let [a, b] = colors.map(|color| premultiply(color.to_srgba8()));
                for y in origin.y.floor().max(0.) as u32
                    ..((origin.y + size[1]).ceil() as u32).min(self.target.height())
                {
                    let row = v * ((y as f32 + 0.5 - origin.y) / size[1]) + offset;
                    for x in origin.x.floor().max(0.) as u32
                        ..((origin.x + size[0]).ceil() as u32).min(self.target.width())
                    {
                        let t = u * ((x as f32 + 0.5 - origin.x) / size[0]) + row;
                        if (start..end).contains(&t) {
                            let f = (t - start) / (end - start);
                            self.pixel(
                                x as i32,
                                y as i32,
                                std::array::from_fn(|i| {
                                    (a[i] as f32 + (b[i] as f32 - a[i] as f32) * f).round() as u8
                                }),
                            );
                        }
                    }
                }
            }
            ShapeCommand::VerticalGradient { top, bottom, shape } => {
                let clip = ClipRegion {
                    position: origin,
                    size,
                    shape: match shape {
                        crate::shape_def::ResolvedShape::Rounded {
                            corner_radii,
                            corner_g2,
                        } => ClipShape::RoundedRectangle {
                            radii: corner_radii.map(|r| r * scale),
                            exponents: corner_g2,
                        },
                        crate::shape_def::ResolvedShape::Ellipse => ClipShape::Ellipse,
                    },
                };
                for y in origin.y.floor().max(0.) as u32
                    ..((origin.y + size[1]).ceil() as u32).min(self.target.height())
                {
                    let center = y as f32 + 0.5;
                    if let Some((left, right)) = span(clip, center) {
                        let color = top.lerp(&bottom, (center - origin.y) / size[1]);
                        self.fill(
                            PxPosition {
                                x: left,
                                y: y as f32,
                            },
                            [right - left, 1.],
                            color,
                            [0.; 4],
                            None,
                        );
                    }
                }
            }
            ShapeCommand::RippleRect {
                color,
                corner_radii,
                corner_g2,
                ripple,
            }
            | ShapeCommand::RippleOutlinedRect {
                color,
                corner_radii,
                corner_g2,
                ripple,
                ..
            }
            | ShapeCommand::RippleFilledOutlinedRect {
                color,
                corner_radii,
                corner_g2,
                ripple,
                ..
            } => {
                let base = match *shape {
                    ShapeCommand::RippleOutlinedRect { border_width, .. } => {
                        ShapeCommand::OutlinedRect {
                            color,
                            corner_radii,
                            corner_g2,
                            border_width,
                        }
                    }
                    ShapeCommand::RippleFilledOutlinedRect {
                        border_width,
                        border_color,
                        ..
                    } => ShapeCommand::FilledOutlinedRect {
                        color,
                        corner_radii,
                        corner_g2,
                        border_width,
                        border_color,
                    },
                    _ => ShapeCommand::Rect {
                        color,
                        corner_radii,
                        corner_g2,
                    },
                };
                self.shape(geometry, &base)?;
                if ripple.alpha > 0. && ripple.radius > 0. {
                    let mut clips = self.clips.to_vec();
                    clips.push(ClipRegion {
                        position: origin,
                        size,
                        shape: ClipShape::RoundedRectangle {
                            radii: if ripple.bounded {
                                corner_radii.map(|v| v * scale)
                            } else {
                                [0.; 4]
                            },
                            exponents: corner_g2,
                        },
                    });
                    let radius = ripple.radius * size[0].min(size[1]).max(1.);
                    let center = PxPosition {
                        x: origin.x + (ripple.center[0] + 0.5) * size[0] - radius,
                        y: origin.y + (ripple.center[1] + 0.5) * size[1] - radius,
                    };
                    Canvas {
                        target: self.target,
                        clips: &clips,
                    }
                    .fill(
                        center,
                        [radius * 2.; 2],
                        ripple.color.with_alpha(ripple.alpha),
                        [-1.; 4],
                        None,
                    );
                }
            }
            ShapeCommand::FilledOutlinedEllipse {
                color,
                border_color,
                border_width,
            } => {
                self.fill(origin, size, color, [-1.; 4], None);
                self.fill(
                    origin,
                    size,
                    border_color,
                    [-1.; 4],
                    Some(border_width * scale),
                );
            }
            ShapeCommand::Rect {
                color,
                corner_radii,
                ..
            } => self.fill(origin, size, color, corner_radii.map(|r| r * scale), None),
            ShapeCommand::OutlinedRect {
                color,
                corner_radii,
                border_width,
                ..
            } => self.fill(
                origin,
                size,
                color,
                corner_radii.map(|r| r * scale),
                Some(border_width * scale),
            ),
            ShapeCommand::FilledOutlinedRect {
                color,
                border_color,
                corner_radii,
                border_width,
                ..
            } => {
                let radii = corner_radii.map(|r| r * scale);
                self.fill(origin, size, color, radii, None);
                self.fill(
                    origin,
                    size,
                    border_color,
                    radii,
                    Some(border_width * scale),
                );
            }
            ShapeCommand::FractionalRoundRect {
                color,
                extent,
                corner_radii,
            } => {
                let extent = extent.map(|v| v * scale);
                let point = PxPosition {
                    x: origin.x + (size[0] - extent[0]) * 0.5,
                    y: origin.y + (size[1] - extent[1]) * 0.5,
                };
                self.fill(point, extent, color, corner_radii.map(|r| r * scale), None);
            }
            ShapeCommand::Ellipse { color } => self.fill(origin, size, color, [-1.; 4], None),
            ShapeCommand::OutlinedEllipse {
                color,
                border_width,
            } => self.fill(origin, size, color, [-1.; 4], Some(border_width * scale)),
            _ => return Err(format!("unsupported CPU shape {shape:?}")),
        }
        Ok(())
    }

    fn fill(
        &mut self,
        origin: PxPosition,
        size: [f32; 2],
        color: Color,
        radii: [f32; 4],
        stroke: Option<f32>,
    ) {
        let [width, height] = size;
        if width <= 0. || height <= 0. || color.a <= 0. {
            return;
        }
        let paint = premultiply(color.to_srgba8());
        let left = origin.x;
        let right = left + width;
        let bottom = origin.y + height;
        let start = origin.y.floor().max(0.) as u32;
        let end = (bottom.ceil() as u32).min(self.target.height());
        let stride = self.target.width() as usize;
        for y in start..end {
            let center = y as f32 + 0.5;
            let mut x0 = left;
            let mut x1 = right;
            for clip in self.clips {
                let Some((a, b)) = span(*clip, center) else {
                    x1 = x0;
                    break;
                };
                x0 = x0.max(a);
                x1 = x1.min(b);
            }
            if x1 <= x0 {
                continue;
            }
            let region = |inset: f32| ClipRegion {
                position: PxPosition {
                    x: left + inset,
                    y: origin.y + inset,
                },
                size: [width - 2. * inset, height - 2. * inset],
                shape: if radii[0] < 0. {
                    ClipShape::Ellipse
                } else {
                    ClipShape::RoundedRectangle {
                        radii: radii.map(|r| (r - inset).max(0.)),
                        exponents: [2.; 4],
                    }
                },
            };
            let Some((a, b)) = span(
                region(0.),
                (origin.y.max(y as f32) + bottom.min(y as f32 + 1.)) * 0.5,
            ) else {
                continue;
            };
            let x0 = x0.max(a).max(0.);
            let x1 = x1.min(b).min(stride as f32);
            let vertical = (bottom.min(y as f32 + 1.) - origin.y.max(y as f32)).clamp(0., 1.);
            let row =
                &mut self.target.data_mut()[y as usize * stride * 4..(y as usize + 1) * stride * 4];
            let mut draw = |a: f32, b: f32| {
                if b <= a {
                    return;
                }
                let first = a.floor() as usize;
                let last = b.ceil() as usize;
                let pixels = &mut row[first * 4..last * 4];
                if paint[3] == 255 && vertical == 1. && a.fract() == 0. && b.fract() == 0. {
                    pixels.as_chunks_mut::<4>().0.fill(paint);
                } else {
                    for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
                        let x = (first + i) as f32;
                        let coverage = ((b.min(x + 1.) - a.max(x)) * vertical * 255.).round() as u8;
                        blend(pixel, paint.map(|v| multiply(v, coverage)));
                    }
                }
            };
            if let Some((inner_left, inner_right)) = stroke.and_then(|s| span(region(s), center)) {
                draw(x0, x1.min(inner_left));
                draw(x0.max(inner_right), x1);
            } else {
                draw(x0, x1);
            }
        }
    }

    fn text(
        &mut self,
        geometry: DrawGeometry,
        command: &TextCommand,
        cache: &mut glyphon::SwashCache,
        fonts: &mut glyphon::FontSystem,
    ) -> Result<(), String> {
        let area = command.data.text_area(
            geometry.local_to_window.map_point(command.offset),
            geometry.local_to_window.scale(),
        );
        let sigma = command.data.shadow_sigma * area.scale;
        let bounds = area.bounds;
        let mut shadow = if sigma > 0. {
            if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
                return Ok(());
            }
            Some(surface(
                bounds.right.abs_diff(bounds.left),
                bounds.bottom.abs_diff(bounds.top),
            )?)
        } else {
            None
        };
        for run in area.buffer.layout_runs() {
            let baseline = (run.line_y * area.scale).round() as i32;
            for glyph in run.glyphs {
                let base = glyph.color_opt.unwrap_or(area.default_color);
                let physical = glyph.physical((area.left, area.top), area.scale);
                if shadow.is_none()
                    && let Some(image) = cache.get_image(fonts, physical.cache_key)
                    && image.content == glyphon::SwashContent::Mask
                {
                    let x = physical.x.saturating_add(image.placement.left);
                    let y = physical
                        .y
                        .saturating_add(baseline)
                        .saturating_sub(image.placement.top);
                    let stride = self.target.width() as usize;
                    let first = x.max(0).max(bounds.left);
                    let last = x
                        .saturating_add(image.placement.width as i32)
                        .min(stride as i32)
                        .min(bounds.right);
                    let top = y.max(0).max(bounds.top);
                    let bottom = y
                        .saturating_add(image.placement.height as i32)
                        .min(self.target.height() as i32)
                        .min(bounds.bottom);
                    if first >= last || top >= bottom {
                        continue;
                    }
                    let [r, g, b, a] = base.as_rgba();
                    'rows: for row in top..bottom {
                        let mut start = first;
                        let mut end = last;
                        for clip in self.clips {
                            let Some((left, right)) = span(*clip, row as f32 + 0.5) else {
                                continue 'rows;
                            };
                            start = start.max((left - 0.5).ceil() as i32);
                            end = end.min((right - 0.5).ceil() as i32);
                        }
                        if start >= end {
                            continue;
                        }
                        let from = (row - y) as usize * image.placement.width as usize
                            + (start - x) as usize;
                        let to = row as usize * stride + start as usize;
                        let n = (end - start) as usize;
                        let dst = &mut self.target.data_mut()[to * 4..(to + n) * 4];
                        for (&mask, pixel) in image.data[from..from + n]
                            .iter()
                            .zip(dst.chunks_exact_mut(4))
                        {
                            if mask != 0 {
                                blend(pixel, premultiply([r, g, b, multiply(mask, a)]));
                            }
                        }
                    }
                    continue;
                }
                cache.with_pixels(fonts, physical.cache_key, base, |dx, dy, color| {
                    let x = physical.x.saturating_add(dx);
                    let y = physical.y.saturating_add(baseline).saturating_add(dy);
                    if x >= area.bounds.left
                        && x < area.bounds.right
                        && y >= area.bounds.top
                        && y < area.bounds.bottom
                    {
                        let mut rgba = color.as_rgba();
                        rgba[3] = multiply(rgba[3], base.a());
                        if let Some(tile) = &mut shadow {
                            let index = (y.abs_diff(bounds.top) as usize * tile.width() as usize
                                + x.abs_diff(bounds.left) as usize)
                                * 4;
                            blend(&mut tile.data_mut()[index..index + 4], premultiply(rgba));
                        } else {
                            self.pixel(x, y, premultiply(rgba));
                        }
                    }
                });
            }
        }
        if let Some(tile) = shadow {
            self.blit(
                PxPosition {
                    x: bounds.left as f32,
                    y: bounds.top as f32,
                },
                blur(tile, sigma)?,
                None,
            );
        }
        Ok(())
    }

    fn image(&mut self, geometry: DrawGeometry, image: &ImageCommand) -> Result<(), String> {
        let data = &image.data;
        let source = PixmapRef::from_bytes(&data.data, data.width, data.height)
            .ok_or("invalid image pixels")?;
        let [width, height] = geometry.window_size();
        let mut tile = surface(width.ceil().max(1.) as u32, height.ceil().max(1.) as u32)?;
        let paint = PixmapPaint {
            opacity: image.opacity,
            quality: tiny_skia::FilterQuality::Bilinear,
            ..Default::default()
        };
        tile.draw_pixmap(
            0,
            0,
            source,
            &paint,
            Transform::from_scale(width / data.width as f32, height / data.height as f32),
            None,
        );
        self.blit(geometry.window_origin(), tile, image.tint);
        Ok(())
    }

    fn blit(&mut self, origin: PxPosition, tile: Pixmap, tint: Option<(Color, VectorTintMode)>) {
        let tint = tint.map(|(color, mode)| (premultiply(color.to_srgba8()), mode));
        let x = origin.x.round() as i32;
        let y = origin.y.round() as i32;
        let stride = self.target.width() as usize;
        'rows: for (i, source) in tile
            .data()
            .chunks_exact(tile.width() as usize * 4)
            .enumerate()
        {
            let row = y.saturating_add(i as i32);
            if row < 0 || row >= self.target.height() as i32 {
                continue;
            }
            let mut start = x.max(0);
            let mut end = x.saturating_add(tile.width() as i32).min(stride as i32);
            for clip in self.clips {
                let Some((left, right)) = span(*clip, row as f32 + 0.5) else {
                    continue 'rows;
                };
                start = start.max((left - 0.5).ceil() as i32);
                end = end.min((right - 0.5).ceil() as i32);
            }
            if end <= start {
                continue;
            }
            let offset = (row as usize * stride + start as usize) * 4;
            let len = (end - start) as usize * 4;
            let target = &mut self.target.data_mut()[offset..offset + len];
            let skip = (start - x) as usize * 4;
            for (dst, src) in target
                .chunks_exact_mut(4)
                .zip(source[skip..skip + len].as_chunks::<4>().0)
            {
                if src[3] == 0 {
                    continue;
                }
                let rgba = match tint {
                    None => *src,
                    Some((color, VectorTintMode::Solid)) => color.map(|c| multiply(c, src[3])),
                    Some((color, VectorTintMode::Multiply)) => {
                        std::array::from_fn(|j| multiply(color[j], src[j]))
                    }
                };
                if rgba[3] == 255 {
                    dst.copy_from_slice(&rgba);
                } else {
                    blend(dst, rgba);
                }
            }
        }
    }

    fn vector(
        &mut self,
        geometry: DrawGeometry,
        vector: &ImageVectorCommand,
    ) -> Result<(), String> {
        let [width, height] = geometry.window_size();
        let mut tile = surface(width.ceil().max(1.) as u32, height.ceil().max(1.) as u32)?;
        let mut path = PathBuilder::new();
        let mut paint = Paint::default();
        let mut flush = |path: PathBuilder, [r, g, b, a]: [u8; 4]| {
            if let Some(path) = path.finish() {
                paint.set_color_rgba8(r, g, b, a);
                tile.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    Transform::from_rotate_at(vector.rotation, width * 0.5, height * 0.5),
                    None,
                );
            }
        };
        let mut last = None;
        for triangle in vector.data.indices.chunks_exact(3) {
            for (i, index) in triangle.iter().enumerate() {
                let vertex = vector
                    .data
                    .vertices
                    .get(*index as usize)
                    .ok_or("invalid vector index")?;
                let color = vertex.color.to_srgba8();
                if let Some(previous) = last
                    && previous != color
                {
                    if i != 0 {
                        return Err("unsupported interpolated vector color".into());
                    }
                    flush(std::mem::replace(&mut path, PathBuilder::new()), previous);
                }
                last = Some(color);
                let [x, y] = vertex.position;
                if i == 0 {
                    path.move_to(x * width, y * height)
                } else {
                    path.line_to(x * width, y * height)
                }
            }
            path.close();
        }
        if let Some(color) = last {
            flush(path, color);
            let mut origin = geometry.window_origin();
            let sigma = vector.blur_sigma * geometry.local_to_window.scale();
            if sigma > 0. {
                let pad = (sigma * 3.).ceil().min(768.) as u32;
                let mut padded = surface(tile.width() + 2 * pad, tile.height() + 2 * pad)?;
                padded.draw_pixmap(
                    pad as i32,
                    pad as i32,
                    tile.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
                tile = blur(padded, sigma)?;
                origin.x -= pad as f32;
                origin.y -= pad as f32;
            }
            self.blit(origin, tile, Some((vector.tint, vector.tint_mode)));
        }
        Ok(())
    }
}

fn span(region: ClipRegion, y: f32) -> Option<(f32, f32)> {
    let [width, height] = region.size;
    let local = y - region.position.y;
    if width <= 0. || local < 0. || local >= height {
        return None;
    }
    let edge = local.min(height - local);
    let inset = match region.shape {
        ClipShape::Ellipse => {
            let dy = 2. * local / height - 1.;
            let dx = width * 0.5 * (1. - (1. - dy * dy).max(0.).sqrt());
            [dx, dx]
        }
        ClipShape::RoundedRectangle { radii, exponents } => {
            let indices = if local < height * 0.5 { [0, 1] } else { [3, 2] };
            indices.map(|i| {
                let r = radii[i].clamp(0., width.min(height) * 0.5);
                if edge >= r {
                    return 0.;
                }
                if exponents[i] == 2. {
                    return r - (edge * (2. * r - edge)).sqrt();
                }
                let k = exponents[i].max(1.);
                r * (1. - (1. - (1. - edge / r).powf(k)).powf(1. / k))
            })
        }
    };
    Some((
        region.position.x + inset[0],
        region.position.x + width - inset[1],
    ))
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use std::cell::Cell;

    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{
        Color, Dp, EntryPoint, Modifier, State,
        headless::HeadlessConfig,
        remember,
        render::{CpuRenderer, RenderGraph},
    };

    use crate::{boxed::boxed, modifier::ModifierExt as _};

    use super::SoftwareRenderer;

    thread_local! {
        static MOVED_HANDLE: Cell<Option<State<bool>>> = const { Cell::new(None) };
    }

    mod moving_child_entry {
        use super::*;

        #[compost_ui::entry]
        pub(super) fn entry() -> EntryPoint {
            EntryPoint::new(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
                    .children(|| {
                        let moved = remember(|| false);
                        MOVED_HANDLE.with(|cell| cell.set(Some(moved)));
                        let x = if moved.get() { Dp(5.) } else { Dp(0.) };
                        boxed().modifier(
                            Modifier::new()
                                .offset(x, Dp(0.))
                                .size(Dp(2.), Dp(2.))
                                .background(Color::RED),
                        );
                    });
            })
        }
    }

    mod paint_order_entry {
        use super::*;

        #[compost_ui::entry]
        pub(super) fn entry() -> EntryPoint {
            EntryPoint::new(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
                    .children(|| {
                        boxed()
                            .modifier(Modifier::new().size(Dp(2.), Dp(2.)).background(Color::RED));
                    });
            })
        }
    }

    struct CheckedRenderer(SoftwareRenderer);

    impl CpuRenderer for CheckedRenderer {
        fn render(&mut self, graph: &RenderGraph, width: u32, height: u32) -> Result<(), String> {
            self.0.render(graph, width, height)?;
            let mut reference = SoftwareRenderer::default();
            reference.render(graph, width, height)?;
            assert_eq!(self.pixels(), reference.pixels());
            Ok(())
        }
        fn pixels(&self) -> &[u8] {
            self.0.pixels()
        }
    }

    #[test]
    fn moving_a_child_restores_the_underlying_pixels() {
        MOVED_HANDLE.with(|cell| cell.set(None));
        let entry = moving_child_entry::entry();
        let mut scene = entry.into_cpu_headless(
            HeadlessConfig {
                width: 12,
                height: 4,
                scale_factor: 1.,
                ..Default::default()
            },
            CheckedRenderer(SoftwareRenderer::default()),
        );
        scene.step_frame();
        assert_eq!(&scene.read_pixels().unwrap()[..4], &[255, 0, 0, 255]);
        MOVED_HANDLE.with(|cell| cell.get().unwrap().set(true));
        scene.step_frame();
        let pixels = scene.read_pixels().unwrap();
        assert_eq!(&pixels[..4], &[255; 4]);
        assert_eq!(&pixels[20..24], &[255, 0, 0, 255]);
        scene.step_frame();
        assert_eq!(pixels, scene.read_pixels().unwrap());
    }

    #[test]
    fn cpu_session_paints_in_order_and_replaces_pixels_after_resize() {
        let entry = paint_order_entry::entry();
        let mut scene = entry.into_cpu_headless(
            HeadlessConfig {
                width: 4,
                height: 3,
                scale_factor: 1.,
                ..Default::default()
            },
            SoftwareRenderer::default(),
        );
        scene.step_frame();
        let first = scene.read_pixels().unwrap();
        assert_eq!(first.len(), 48);
        assert_eq!(&first[0..4], &[255, 0, 0, 255]);
        assert_eq!(&first[8..12], &[255; 4]);
        scene.resize(1, 1);
        assert!(scene.read_pixels().is_err());
        scene.step_frame();
        assert_eq!(scene.read_pixels().unwrap(), [255, 0, 0, 255]);
    }
}
