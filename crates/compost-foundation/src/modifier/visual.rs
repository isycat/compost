use compost_ui::{
    Dp, DrawModifierContent, DrawModifierContext, DrawModifierNode, LocalToWindow,
    PlacementModifierNode, PxPosition, PxSize, render::ClipShape,
};

use crate::shape_def::{ResolvedShape, Shape};

#[derive(Clone, Copy)]
pub(crate) struct AlphaModifierNode(pub compost_ui::render::AlphaMask);

impl DrawModifierNode for AlphaModifierNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        ctx.render_input.draw_layer(self.0, content);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum LayerModifierNode {
    Scale(f32),
    Rotate(f32),
}

impl PlacementModifierNode for LayerModifierNode {
    fn transform_position(&self, position: PxPosition) -> PxPosition {
        position
    }

    fn transform_layer(&self, size: PxSize, _: PxPosition) -> LocalToWindow {
        let center = PxPosition::from_f32_xy(size.width.to_f32() * 0.5, size.height.to_f32() * 0.5);
        match *self {
            Self::Scale(scale) => LocalToWindow::scale_around(scale, center)
                .expect("scale must be finite and above 0"),
            Self::Rotate(degrees) => {
                LocalToWindow::rotate_around(degrees, center).expect("rotation must be finite")
            }
        }
    }
}

/// How [`graphics_layer`](super::ModifierExt::graphics_layer) draws a node: scaled about its
/// `origin`, and then moved by `translation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraphicsLayer {
    /// How many times as large, finite and above 0.
    pub scale: f32,
    /// How far it is moved, in pixels of what is around it.
    pub translation: PxPosition,
    /// The place that scaling leaves where it is, as shares of the node's width and height:
    /// its middle unless said otherwise.
    pub origin: [f32; 2],
}

impl Default for GraphicsLayer {
    fn default() -> Self {
        Self {
            scale: 1.0,
            translation: PxPosition::ZERO,
            origin: [0.5, 0.5],
        }
    }
}

pub(crate) struct GraphicsLayerNode<F>(pub F);

impl<F> PartialEq for GraphicsLayerNode<F> {
    fn eq(&self, _: &Self) -> bool {
        // What a new closure has captured may differ.
        false
    }
}

impl<F: Fn() -> GraphicsLayer + 'static> PlacementModifierNode for GraphicsLayerNode<F> {
    fn transform_position(&self, position: PxPosition) -> PxPosition {
        position
    }

    fn transform_layer(&self, size: PxSize, _: PxPosition) -> LocalToWindow {
        let layer = (self.0)();
        let origin = PxPosition::from_f32_xy(
            size.width.to_f32() * layer.origin[0] * (1.0 - layer.scale),
            size.height.to_f32() * layer.origin[1] * (1.0 - layer.scale),
        );
        LocalToWindow::new(layer.scale, origin + layer.translation)
            .expect("scale must be finite and above 0, and translation finite")
    }
}

pub(crate) struct AlphaGradientModifierNode<F>(pub F);

impl<F: Fn(f32) -> [[f32; 2]; 6] + 'static> DrawModifierNode for AlphaGradientModifierNode<F> {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let height = ctx
            .render_input
            .metadata_mut()
            .computed_data()
            .map_or(0.0, |size| size.height.to_f32());
        if height <= 0.0 {
            return content.draw(ctx.render_input);
        }
        let stops = (self.0)(height);
        if stops.iter().all(|[_, opacity]| *opacity >= 1.0) {
            return content.draw(ctx.render_input);
        }
        ctx.render_input
            .draw_layer(compost_ui::render::AlphaMask::VerticalRamp(stops), content);
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BlurModifierNode(pub Dp);

impl DrawModifierNode for BlurModifierNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let sigma_px = compost_ui::render::blur_radius_to_sigma(self.0.to_pixels_f32());
        ctx.render_input
            .draw_layer(compost_ui::render::AlphaMask::Blur { sigma_px }, content);
    }
}
#[derive(Clone, Copy, Default)]
pub(crate) struct ClipModifierNode;

impl DrawModifierNode for ClipModifierNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        ctx.render_input.draw_clipped(None, content);
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ShapeClipModifierNode {
    pub shape: Shape,
}

impl DrawModifierNode for ShapeClipModifierNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let size = ctx
            .render_input
            .metadata_mut()
            .computed_data()
            .expect("shape clip must have a measured size");
        let shape = match self.shape.resolve_for_size(size.into()) {
            ResolvedShape::Rounded {
                corner_radii,
                corner_g2,
            } => ClipShape::RoundedRectangle {
                radii: corner_radii,
                exponents: corner_g2,
            },
            ResolvedShape::Ellipse => ClipShape::Ellipse,
        };
        ctx.render_input.draw_clipped(
            Some(compost_ui::render::ClipRegion {
                shape,
                position: compost_ui::PxPosition::ZERO,
                size: [size.width.to_f32(), size.height.to_f32()],
            }),
            content,
        );
    }
}
