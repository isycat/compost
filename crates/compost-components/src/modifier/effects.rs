//! Size-aware drawing effects for control backgrounds.

use compost_foundation::shape_def::{ResolvedShape, Shape};
use compost_ui::{
    Color, Dp, DrawModifierContent, DrawModifierContext, DrawModifierNode, Modifier, Px,
    PxPosition, PxSize, RenderInput, modifier::ModifierCapabilityExt,
};

use crate::pipelines::{
    blur::command::DualBlurCommand,
    fluid_glass::{FluidGlassCommand, FluidGlassRenderArgs},
    shape::command::{ShadowCutout, ShadowFalloff, ShapeCommand, SpotShadow},
};

use super::visual::shape_background_command;

#[derive(Clone)]
struct Glow {
    color: Color,
    extent: Dp,
    shape: Shape,
}

pub(crate) fn blur_sigma_px(radius: Dp) -> f32 {
    compost_ui::render::blur_radius_to_sigma(radius.to_pixels_f32())
}

impl DrawModifierNode for Glow {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        {
            let mut metadata = ctx.render_input.metadata_mut();
            if let Some(size) = metadata.computed_data() {
                let shape = self.shape.resolve_for_size(PxSize::from(size));
                metadata
                    .fragment_mut()
                    .push_draw_command(ShapeCommand::Shadow {
                        color: self.color,
                        shape,
                        smoothness: self.extent.to_pixels_f32(),
                        cutout: None,
                        srgb_composite: false,
                        projection: None,
                        falloff: None,
                    });
            }
        }
        content.draw(ctx.render_input);
    }
}

#[derive(Clone)]
struct ElevationShadow {
    elevation: Dp,
    shape: Shape,
    ambient: Color,
    spot: Color,
    opaque_caster: bool,
}

impl DrawModifierNode for ElevationShadow {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        {
            let mut metadata = ctx.render_input.metadata_mut();
            if let Some(size) = metadata.computed_data() {
                let size = PxSize::from(size);
                if size.width.0 > 0 && size.height.0 > 0 {
                    let caster = self.shape.resolve_for_size(size);
                    let elevation = self.elevation.to_pixels_f32();
                    let fragment = metadata.fragment_mut();
                    if self.ambient.a > 0.0 {
                        fragment.push_draw_command(ShapeCommand::Shadow {
                            color: self.ambient,
                            shape: caster,
                            smoothness: (elevation * 0.5).min(150.0),
                            cutout: self.opaque_caster.then_some(ShadowCutout {
                                center: [0.0, 0.0],
                                size,
                                shape: caster,
                            }),
                            srgb_composite: true,
                            projection: None,
                            falloff: Some(ShadowFalloff::ambient(elevation)),
                        });
                    }
                    if self.spot.a > 0.0 {
                        fragment.push_draw_command(ShapeCommand::Shadow {
                            color: self.spot,
                            shape: caster,
                            smoothness: 0.0,
                            cutout: None,
                            srgb_composite: true,
                            projection: Some(SpotShadow {
                                elevation,
                                density: Dp(1.0).to_pixels_f32(),
                                opaque_caster: self.opaque_caster,
                            }),
                            falloff: None,
                        });
                    }
                }
            }
        }
        content.draw(ctx.render_input);
    }
}

/// Draws an elevation shadow beneath content. An opaque caster hides its interior shadow.
pub fn elevation_shadow(
    base: Modifier,
    elevation: Dp,
    shape: Shape,
    ambient: Color,
    spot: Color,
    opaque_caster: bool,
) -> Modifier {
    if !elevation.0.is_finite() || elevation.0 <= 0.0 {
        return base;
    }
    base.push_draw(ElevationShadow {
        elevation,
        shape,
        ambient: elevation_paint(ambient, 0.039),
        spot: elevation_paint(spot, 0.19),
        opaque_caster,
    })
}

fn elevation_paint(color: Color, strength: f32) -> Color {
    let alpha = (color.a.clamp(0.0, 1.0) * 255.0).round();
    color.with_alpha((alpha * strength).floor() / 255.0)
}

/// Draws a centered soft halo beneath content without changing its layout.
pub fn glow(base: Modifier, color: Color, radius: Dp, shape: Shape) -> Modifier {
    base.push_draw(Glow {
        color,
        extent: Dp(radius.0 * 1.75),
        shape,
    })
}

/// Draws a shape blurred on both axes with the given Gaussian standard deviation.
pub fn blurred_shape(base: Modifier, color: Color, sigma: Dp, shape: Shape) -> Modifier {
    base.push_draw(Glow {
        color,
        extent: Dp(sigma.0 * 3.0),
        shape,
    })
}

/// Draws an unbounded rounded-shape blur with the given radius.
pub fn blurred_shape_radius(base: Modifier, color: Color, radius: Dp, shape: Shape) -> Modifier {
    base.push_draw(BlurredShape {
        color,
        radius,
        shape,
    })
}

/// A soft shadow of a shape, cast on what lies beneath it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropShadow {
    /// Shadow color.
    pub color: Color,
    /// Distance to the right of and below the shape.
    pub offset: [Dp; 2],
    /// Blur radius, converted as [`blurred_shape_radius`] does. Zero draws a sharp shadow.
    pub blur_radius: Dp,
}

#[derive(Clone, Copy)]
struct DropShadowNode {
    shadow: DropShadow,
    shape: Shape,
}

impl DrawModifierNode for DropShadowNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        {
            let mut metadata = ctx.render_input.metadata_mut();
            if let Some(size) = metadata.computed_data() {
                let size = PxSize::from(size);
                let shape = self.shape.resolve_for_size(size);
                let [x, y] = self.shadow.offset.map(|offset| offset.to_pixels_f32());
                let sigma = blur_sigma_px(self.shadow.blur_radius).max(0.01);
                let fragment = metadata.fragment_mut();
                let index = fragment.push_draw_command(ShapeCommand::Shadow {
                    color: self.shadow.color,
                    shape,
                    smoothness: sigma * 3.0,
                    cutout: Some(ShadowCutout {
                        center: [-x, -y],
                        size,
                        shape,
                    }),
                    srgb_composite: true,
                    projection: None,
                    falloff: None,
                });
                if let Some(op) = fragment.ops_mut().get_mut(index as usize) {
                    op.position_override = Some(PxPosition::from_f32_xy(x, y));
                }
            }
        }
        content.draw(ctx.render_input);
    }
}

pub(super) fn drop_shadow(base: Modifier, shadow: DropShadow, shape: Shape) -> Modifier {
    if shadow.color.a <= 0.0 {
        return base;
    }
    base.push_draw(DropShadowNode { shadow, shape })
}

/// A line around a shape, outside its bounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// Line color.
    pub color: Color,
    /// Line width.
    pub width: Dp,
    /// Distance between the shape's edge and the line.
    pub gap: Dp,
    /// Draws the line beneath the content instead of over it.
    pub behind: bool,
    /// Keeps the shape's own corner radii on the line, instead of the wider ones that run
    /// alongside the shape.
    pub keep_corners: bool,
}

#[derive(Clone, Copy)]
struct OutlineNode {
    outline: Outline,
    shape: Shape,
}

impl OutlineNode {
    fn record(&self, input: &mut RenderInput<'_>) {
        let mut metadata = input.metadata_mut();
        let Some(size) = metadata.computed_data() else {
            return;
        };
        let size = PxSize::from(size);
        let width = self.outline.width.to_pixels_f32().round().max(1.0);
        let outset = Px((self.outline.gap.to_pixels_f32() + width).round() as i32);
        let grown = if self.outline.keep_corners {
            width / 2.0
        } else {
            outset.to_f32()
        };
        let command = match self.shape.resolve_for_size(size) {
            ResolvedShape::Rounded {
                corner_radii,
                corner_g2,
            } => ShapeCommand::OutlinedRect {
                color: self.outline.color,
                corner_radii: corner_radii.map(|radius| (radius + grown).max(0.0)),
                corner_g2,
                border_width: width,
            },
            ResolvedShape::Ellipse => ShapeCommand::OutlinedEllipse {
                color: self.outline.color,
                border_width: width,
            },
        };
        let fragment = metadata.fragment_mut();
        let index = fragment.push_draw_command(command);
        if let Some(op) = fragment.ops_mut().get_mut(index as usize) {
            op.position_override = Some(PxPosition::new(-outset, -outset));
            op.size_override = Some(PxSize::new(
                size.width + outset + outset,
                size.height + outset + outset,
            ));
        }
    }
}

impl DrawModifierNode for OutlineNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        if self.outline.behind {
            self.record(ctx.render_input);
            content.draw(ctx.render_input);
        } else {
            content.draw(ctx.render_input);
            self.record(ctx.render_input);
        }
    }
}

pub(super) fn outline(base: Modifier, outline: Outline, shape: Shape) -> Modifier {
    if outline.color.a <= 0.0 {
        return base;
    }
    base.push_draw(OutlineNode { outline, shape })
}

#[derive(Clone, Copy)]
struct BlurredShape {
    color: Color,
    radius: Dp,
    shape: Shape,
}

struct ShapeFill(ShapeCommand);

impl DrawModifierContent for ShapeFill {
    fn draw(&mut self, input: &mut RenderInput<'_>) {
        input
            .metadata_mut()
            .fragment_mut()
            .push_draw_command(self.0.clone());
    }
}

impl DrawModifierNode for BlurredShape {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let input = &mut *ctx.render_input;
        if let Some(size) = input.metadata_mut().computed_data() {
            let mut fill = ShapeFill(shape_background_command(
                self.color,
                self.shape,
                size.into(),
            ));
            let sigma_px = blur_sigma_px(self.radius);
            if sigma_px > 0.0 {
                input.draw_layer(compost_ui::render::AlphaMask::Blur { sigma_px }, &mut fill);
            } else {
                fill.draw(input);
            }
        }
        content.draw(input);
    }
}

pub(super) fn backdrop_blur(base: Modifier, radius: Dp, shape: Shape) -> Modifier {
    base.push_draw(BackdropBlur {
        radius,
        shape,
        kept: false,
    })
}

pub(super) fn keep_backdrop(base: Modifier) -> Modifier {
    base.push_draw(KeepBackdrop)
}

pub(super) fn kept_backdrop_blur(base: Modifier, radius: Dp, shape: Shape) -> Modifier {
    base.push_draw(BackdropBlur {
        radius,
        shape,
        kept: true,
    })
}

#[derive(Clone, Copy)]
struct KeepBackdrop;

impl DrawModifierNode for KeepBackdrop {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let mut kept = KeptContent(content);
        (ctx.render_input).draw_layer(compost_ui::render::AlphaMask::Kept, &mut kept);
    }
}

/// Content whose pixels are kept once it is drawn.
struct KeptContent<'a>(&'a mut dyn DrawModifierContent);

impl DrawModifierContent for KeptContent<'_> {
    fn draw(&mut self, input: &mut RenderInput<'_>) {
        self.0.draw(input);
        input.metadata_mut().fragment_mut().keep_scene();
    }
}

#[derive(Clone, Copy)]
struct BackdropBlur {
    radius: Dp,
    shape: Shape,
    kept: bool,
}

impl DrawModifierNode for BackdropBlur {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let sigma = blur_sigma_px(self.radius);
        if sigma > 0.0 {
            let mut metadata = ctx.render_input.metadata_mut();
            let fragment = metadata.fragment_mut();
            // The kernel ends three deviations out.
            let blur = DualBlurCommand::horizontal_then_vertical(sigma * 3.0);
            fragment.push_compute_command(if self.kept {
                blur.of_kept_scene()
            } else {
                blur
            });
            fragment.push_draw_command(FluidGlassCommand {
                render: FluidGlassRenderArgs {
                    tint_color: Color::TRANSPARENT,
                    shape: self.shape,
                    noise_amount: 0.0,
                    border_width: Px::ZERO,
                    blur_sigma_px: 0.0,
                    flat: true,
                    ..FluidGlassRenderArgs::default()
                },
            });
        }
        content.draw(ctx.render_input);
    }
}

#[cfg(test)]
mod tests {
    use compost_ui::{Dp, RuntimeSession, dp::set_scale_factor};

    use super::blur_sigma_px;

    #[test]
    fn blur_radius_converts_after_density_scaling() {
        RuntimeSession::new().run(|| {
            set_scale_factor(1.5);
            assert!((blur_sigma_px(Dp(8.0)) - 7.4282).abs() < 0.00001);
            assert_eq!(blur_sigma_px(Dp::ZERO), 0.0);
        });
    }
}

/// A vertical tint fading between two opacities, drawn behind the content.
#[derive(Clone, Copy, PartialEq)]
pub struct TintGradient {
    top: Color,
    bottom: Color,
    shape: Shape,
}

impl TintGradient {
    /// Constructs a gradient from top and bottom opacity stops.
    pub fn new(tint: Color, top: f32, bottom: f32) -> Self {
        Self::between(tint.with_alpha(top), tint.with_alpha(bottom))
    }

    /// Constructs a gradient interpolated between two sRGB colors.
    pub fn between(top: Color, bottom: Color) -> Self {
        let stop =
            |color: Color| color.with_alpha((color.a.clamp(0.0, 1.0) * 255.0).round() / 255.0);
        Self {
            top: stop(top),
            bottom: stop(bottom),
            shape: Shape::RECTANGLE,
        }
    }

    /// Sets the outline of the gradient fill without clipping the content.
    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }
}

impl DrawModifierNode for TintGradient {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        {
            let mut metadata = ctx.render_input.metadata_mut();
            if let Some(size) = metadata.computed_data() {
                let shape = self.shape.resolve_for_size(PxSize::from(size));
                metadata
                    .fragment_mut()
                    .push_draw_command(ShapeCommand::VerticalGradient {
                        top: self.top,
                        bottom: self.bottom,
                        shape,
                    });
            }
        }
        content.draw(ctx.render_input);
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod gradient_tests {
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::testing::UiTest;

    use crate::{boxed::boxed, modifier::ModifierExt as _};

    use super::*;

    #[test]
    #[ignore = "requires a native GPU adapter for gradient readback"]
    fn transparent_stop_does_not_tint_the_gradient_and_rounded_corners_leave_the_backdrop_visible()
    {
        let mut ui = UiTest::new()
            .viewport(101, 101)
            .rendered(crate::CompostComponents)
            .content(|| {
                let gradient = TintGradient::between(Color::RED.with_alpha(0.0), Color::BLUE)
                    .shape(Shape::rounded_rectangle(Dp(16.0)));
                boxed().modifier(
                    Modifier::new()
                        .fill_max_size()
                        .background(Color::BLACK)
                        .push_draw(gradient),
                );
            });
        ui.frames(1);
        let pixels = ui.read_pixels();
        assert_eq!(&pixels[..4], &[0, 0, 0, 255]);
        let center = (50 * 101 + 50) * 4;
        assert_eq!(&pixels[center..center + 2], &[0, 0]);
        assert!((127..=128).contains(&pixels[center + 2]));
        assert_eq!(pixels[center + 3], 255);
    }

    #[test]
    #[ignore = "requires a native GPU adapter for backdrop readback"]
    fn a_backdrop_blur_softens_an_edge_within_its_shape_only() {
        let mut ui = UiTest::new()
            .viewport(100, 100)
            .rendered(crate::CompostComponents)
            .content(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                    .children(|| {
                        let half = Modifier::new().size(Dp(50.0), Dp(100.0));
                        boxed().modifier(half.background(Color::WHITE));
                        boxed().modifier(backdrop_blur(
                            Modifier::new().size(Dp(100.0), Dp(50.0)),
                            Dp(12.0),
                            Shape::RECTANGLE,
                        ));
                    });
            });
        ui.frames(2);
        let red = |x, y| ui.pixel(x, y)[0];
        assert!((40..=215).contains(&red(46, 25)) && (40..=215).contains(&red(54, 25)));
        assert!(red(2, 25) > 250 && red(97, 25) < 5);
        assert_eq!((red(46, 75), red(54, 75)), (255, 0));
    }

    #[test]
    #[ignore = "requires a native GPU adapter for backdrop readback"]
    fn kept_content_is_blurred_alone_over_what_was_laid_on_it() {
        let mut ui = UiTest::new()
            .viewport(100, 100)
            .rendered(crate::CompostComponents)
            .content(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size())
                    .children(|| {
                        let whole = Modifier::new().size(Dp(100.0), Dp(100.0));
                        let content = Modifier::new().size(Dp(40.0), Dp(100.0));
                        boxed()
                            .modifier(keep_backdrop(whole.clone()))
                            .children(move || {
                                boxed().modifier(content.clone().background(Color::WHITE));
                            });
                        boxed().modifier(whole.background(Color::BLACK));
                        boxed().modifier(kept_backdrop_blur(
                            Modifier::new().size(Dp(100.0), Dp(50.0)),
                            Dp(12.0),
                            Shape::RECTANGLE,
                        ));
                    });
            });
        ui.frames(2);
        let white = |x, y| ui.pixel(x, y)[0];
        assert_eq!((white(5, 20), white(5, 80)), (255, 0));
        assert!((80..=175).contains(&white(40, 20)));
        assert_eq!(white(95, 20), 0, "nothing was kept there");
    }
}
