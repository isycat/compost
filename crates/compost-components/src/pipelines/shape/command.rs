use compost_ui::{
    Color, Px, PxPosition, PxSize,
    render::{DrawCommand, DrawGeometry, DrawRegion, PaddingRect, SampleRegion, SceneBlendSpace},
};
use glam::{Vec2, Vec4};

use crate::shape_def::ResolvedShape;

use super::pipeline::ShapeUniforms;

/// Represents a shape drawable
#[derive(Debug, Clone, PartialEq)]
pub enum ShapeCommand {
    /// One half-open interval of a clamped linear gradient.
    GradientBand {
        /// Projection from normalized local coordinates onto the gradient axis.
        projection: [f32; 3],
        /// Start and end positions of this interval on the gradient axis.
        interval: [f32; 2],
        /// Colors at the two interval boundaries.
        colors: [Color; 2],
    },
    /// A shape filled from top to bottom with a two-stop gradient.
    VerticalGradient {
        /// Color at the top edge.
        top: Color,
        /// Color at the bottom edge.
        bottom: Color,
        /// Outline in local pixels.
        shape: ResolvedShape,
    },
    /// A filled rectangle
    Rect {
        /// Color of the rectangle (RGBA)
        color: Color,
        /// Corner radii of the rectangle (tl, tr, br, bl)
        corner_radii: [f32; 4],
        /// G2 exponent per corner (tl, tr, br, bl).
        /// k=2.0 results in standard G1 circular corners.
        corner_g2: [f32; 4],
    },
    /// A rounded rectangle of fractional dimensions, centered in its draw bounds.
    FractionalRoundRect {
        /// Fill color.
        color: Color,
        /// Local width and height in physical pixels.
        extent: [f32; 2],
        /// Local corner radii ordered clockwise from the top left.
        corner_radii: [f32; 4],
    },
    /// A filled rectangle scaled around its center without changing its draw
    /// bounds.
    ScaledRect {
        /// Fill color.
        color: Color,
        /// Original circular corner radii in local pixels, ordered clockwise.
        corner_radii: [f32; 4],
        /// Original corner exponents, ordered clockwise.
        corner_g2: [f32; 4],
        /// Finite horizontal and vertical scales in the inclusive range
        /// `0..=1`. A zero axis produces an empty shape.
        scale: [f32; 2],
    },
    /// An outlined rectangle
    OutlinedRect {
        /// Color of the border (RGBA)
        color: Color,
        /// Corner radii of the rectangle (tl, tr, br, bl)
        corner_radii: [f32; 4],
        /// G2 exponent per corner (tl, tr, br, bl).
        corner_g2: [f32; 4],
        /// Width of the border
        border_width: f32,
    },
    /// A filled rectangle with ripple effect animation
    RippleRect {
        /// Color of the rectangle (RGBA)
        color: Color,
        /// Corner radii of therectangle (tl, tr, br, bl)
        corner_radii: [f32; 4],
        /// G2 exponent per corner (tl, tr, br, bl).
        corner_g2: [f32; 4],
        /// Ripple effect properties
        ripple: RippleProps,
    },
    /// An outlined rectangle with ripple effect animation
    RippleOutlinedRect {
        /// Color of the border (RGBA)
        color: Color,
        /// Corner radii of the rectangle (tl, tr, br, bl)
        corner_radii: [f32; 4],
        /// G2 exponent per corner (tl, tr, br, bl).
        corner_g2: [f32; 4],
        /// Width of the border
        border_width: f32,
        /// Ripple effect properties
        ripple: RippleProps,
    },
    /// A filled ellipse
    Ellipse {
        /// Color of the ellipse (RGBA)
        color: Color,
    },
    /// An outlined ellipse
    OutlinedEllipse {
        /// Color of the border (RGBA)
        color: Color,
        /// Width of the border
        border_width: f32,
    },
    /// A filled rectangle with an outline
    FilledOutlinedRect {
        /// Color of the rectangle (RGBA)
        color: Color,
        /// Color of the border (RGBA)
        border_color: Color,
        /// Corner radii of the rectangle (tl, tr, br, bl)
        corner_radii: [f32; 4],
        /// G2 exponent per corner (tl, tr, br, bl).
        corner_g2: [f32; 4],
        /// Width of the border
        border_width: f32,
    },
    /// A filled rectangle with an outline and ripple effect animation
    RippleFilledOutlinedRect {
        /// Color of the rectangle (RGBA)
        color: Color,
        /// Color of the border (RGBA)
        border_color: Color,
        /// Corner radii of the rectangle (tl, tr, br, bl)
        corner_radii: [f32; 4],
        /// G2 exponent per corner (tl, tr, br, bl).
        corner_g2: [f32; 4],
        /// Width of the border
        border_width: f32,
        /// Ripple effect properties
        ripple: RippleProps,
    },
    /// A filled ellipse with an outline
    FilledOutlinedEllipse {
        /// Color of the ellipse (RGBA)
        color: Color,
        /// Color of the border (RGBA)
        border_color: Color,
        /// Width of the border
        border_width: f32,
    },
    /// A soft shadow that extends beyond its bounds by `smoothness`.
    Shadow {
        /// Shadow color (RGBA)
        color: Color,
        /// Shape that casts the shadow.
        shape: ResolvedShape,
        /// Penumbra extent in pixels.
        smoothness: f32,
        /// The unprojected caster, when the shadow is visible only outside it.
        cutout: Option<ShadowCutout>,
        /// Composite the shadow in encoded sRGB over the existing surface.
        srgb_composite: bool,
        /// Projection from the viewport's overhead area light.
        projection: Option<SpotShadow>,
        /// Inner edge and peak of an elevation shadow's penumbra.
        falloff: Option<ShadowFalloff>,
    },
}

/// A shadow caster's bounds in the projected shape's centered coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowCutout {
    pub(crate) center: [f32; 2],
    pub(crate) size: PxSize,
    pub(crate) shape: ResolvedShape,
}

/// Spot shadow inputs in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotShadow {
    pub(crate) elevation: f32,
    pub(crate) density: f32,
    pub(crate) opaque_caster: bool,
}

/// The inner edge and peak coverage of an elevation shadow's penumbra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowFalloff {
    inner_ratio: f32,
    peak: f32,
    fill_core: bool,
    pub(super) projected_size: Option<[f32; 2]>,
}

impl ShadowFalloff {
    pub(crate) fn ambient(elevation: f32) -> Self {
        Self {
            inner_ratio: elevation / 128.0,
            peak: 1.0,
            fill_core: false,
            projected_size: None,
        }
    }

    fn spot(penumbra: f32, size: [f32; 2], fill_core: bool) -> Self {
        let half_short_side = 0.5 * size[0].min(size[1]);
        let inset = (half_short_side - 0.01).clamp(0.0, penumbra);
        let inner_ratio = if penumbra > 0.0 {
            inset / penumbra
        } else {
            0.0
        };
        Self {
            inner_ratio,
            peak: (1.0 + inner_ratio) * 0.5,
            fill_core,
            projected_size: Some(size),
        }
    }

    fn uniforms(self) -> Vec4 {
        Vec4::new(
            self.inner_ratio,
            self.peak,
            if self.fill_core { 1.0 } else { 0.0 },
            0.0,
        )
    }
}

impl SpotShadow {
    fn project(self, geometry: DrawGeometry, viewport: PxSize) -> (f32, PxPosition, f32) {
        let shortest_side = viewport.width.min(viewport.height).to_f32();
        let light_z = 500.0 * self.density * ((shortest_side / (450.0 * self.density) + 2.0) / 3.0);
        let depth = light_z - self.elevation;
        let perspective = (self.elevation / depth).clamp(0.0, 0.95);
        let scale = (light_z / depth).clamp(1.0, 1.95);
        let light = geometry
            .local_to_window
            .inverse_point(PxPosition::from_f32_xy(viewport.width.to_f32() * 0.5, 0.0));
        let offset = PxPosition::from_f32_xy(-perspective * light.x, -perspective * light.y);
        let penumbra = (800.0 * self.density * perspective) / geometry.local_to_window.scale();
        (scale, offset, penumbra)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spot_shadow_follows_caster_position_and_smallest_viewport_side() {
        let shadow = SpotShadow {
            elevation: 36.0,
            density: 1.5,
            opaque_caster: true,
        };
        let cases = [
            ((960, 720), (192.0, 290.0), (-14.190, 14.288, 59.124)),
            ((960, 720), (638.0, 290.0), (7.785, 14.288, 59.124)),
            ((960, 720), (638.0, 100.0), (7.785, 4.927, 59.124)),
            ((960, 500), (638.0, 290.0), (8.762, 16.082, 66.545)),
            ((1778, 1144), (924.0, 188.0), (1.419, 7.624, 48.665)),
        ];
        let size = PxSize::new(Px(130), Px(36));
        for ((width, height), (x, y), (expected_x, expected_y, expected_penumbra)) in cases {
            let bounds = DrawGeometry::from_position_size(PxPosition::from_f32_xy(x, y), size);
            let mut command = ShapeCommand::Shadow {
                color: Color::WHITE,
                shape: ResolvedShape::Ellipse,
                smoothness: 0.0,
                cutout: None,
                srgb_composite: true,
                projection: Some(shadow),
                falloff: None,
            };
            let (projected, offset) = command
                .resolve_viewport(bounds, PxSize::new(Px(width), Px(height)))
                .expect("projected geometry");
            let ShapeCommand::Shadow {
                smoothness,
                cutout: Some(cutout),
                ..
            } = command
            else {
                panic!("resolved opaque caster shadow");
            };
            assert!((offset.x - expected_x).abs() < 0.001);
            assert!((offset.y - expected_y).abs() < 0.001);
            assert!((smoothness - expected_penumbra).abs() < 0.001);
            assert_eq!(cutout.size, size);
            let projected_width = size.width.to_f32() * (1.0 + expected_penumbra / 1200.0);
            assert_eq!(projected.width, Px(projected_width.ceil() as i32));
            let caster_origin = 0.5 * (projected_width - size.width.to_f32()) + cutout.center[0];
            assert!((caster_origin + expected_x).abs() < 0.001);
            assert_eq!(
                command.sample_region_in(SceneBlendSpace::Linear),
                Some(SampleRegion::PaddedLocal(PaddingRect::uniform(Px(
                    expected_penumbra.ceil() as i32
                )))),
            );
            assert_eq!(command.sample_region_in(SceneBlendSpace::Srgb), None);
        }
    }

    #[test]
    fn elevation_shadow_packs_the_full_penumbra_and_caps_collapsed_umbra() {
        let viewport = PxSize::new(Px(780), Px(540));
        let size = PxSize::new(Px(129), Px(36));
        let position = PxPosition::from_f32_xy(210.0, 150.0);
        for (elevation, expected_extent, expected_peak) in
            [(9.0, 15.6295, 1.0), (36.0, 65.0602, 0.645756)]
        {
            let mut spot = ShapeCommand::Shadow {
                color: Color::WHITE,
                shape: ResolvedShape::Ellipse,
                smoothness: 0.0,
                cutout: None,
                srgb_composite: true,
                projection: Some(SpotShadow {
                    elevation,
                    density: 1.5,
                    opaque_caster: false,
                }),
                falloff: None,
            };
            let (projected, shift) = spot
                .resolve_viewport(DrawGeometry::from_position_size(position, size), viewport)
                .expect("projected geometry");
            let uniforms = rect_to_uniforms(&spot, projected, position + shift);
            assert!((uniforms.border_width - expected_extent).abs() < 0.001);
            assert!((uniforms.border_color.y - expected_peak).abs() < 0.001);
            assert_eq!(uniforms.render_mode, 7.0);
        }
    }
}

impl DrawCommand for ShapeCommand {
    fn supports_circular_clip(&self) -> bool {
        matches!(
            self,
            Self::Rect { .. } | Self::VerticalGradient { .. } | Self::OutlinedRect { .. }
        )
    }

    fn samples_destination_pixel_only(&self) -> bool {
        matches!(
            self,
            Self::Shadow {
                srgb_composite: true,
                ..
            }
        )
    }

    fn supports_partial_redraw(&self) -> bool {
        true
    }

    fn has_identical_pixels(&self, other: &dyn DrawCommand) -> bool {
        matches!(
            self,
            Self::Rect { .. }
                | Self::FractionalRoundRect { .. }
                | Self::ScaledRect { .. }
                | Self::Ellipse { .. }
                | Self::VerticalGradient { .. }
                | Self::GradientBand { .. }
        ) && other.downcast_ref::<Self>() == Some(self)
    }

    fn draw_region(&self) -> DrawRegion {
        match self {
            Self::Ellipse { .. } => DrawRegion::PaddedLocal(PaddingRect {
                top: Px(1),
                right: Px(1),
                bottom: Px(1),
                left: Px(1),
            }),
            Self::Shadow { smoothness, .. } => {
                let pad = Px(smoothness.max(0.0).ceil() as i32);
                DrawRegion::PaddedLocal(PaddingRect {
                    top: pad,
                    right: pad,
                    bottom: pad,
                    left: pad,
                })
            }
            _ => DrawRegion::PaddedLocal(PaddingRect::ZERO),
        }
    }

    fn uses_viewport(&self) -> bool {
        matches!(
            self,
            Self::Shadow {
                projection: Some(_),
                ..
            }
        )
    }

    fn resolve_viewport(
        &mut self,
        geometry: DrawGeometry,
        viewport: PxSize,
    ) -> Option<(PxSize, PxPosition)> {
        let Self::Shadow {
            shape,
            smoothness,
            cutout,
            projection,
            falloff,
            ..
        } = self
        else {
            return None;
        };
        let projection = projection.take()?;
        let caster = *shape;
        let size = geometry.local_size;
        let (scale, offset, penumbra) = projection.project(geometry, viewport);
        let projected = [size.width.to_f32() * scale, size.height.to_f32() * scale];
        if let ResolvedShape::Rounded { corner_radii, .. } = shape {
            *corner_radii = corner_radii.map(|radius| radius * scale);
        }
        *smoothness = penumbra;
        *falloff = Some(ShadowFalloff::spot(
            penumbra,
            projected,
            !projection.opaque_caster,
        ));
        *cutout = projection.opaque_caster.then_some(ShadowCutout {
            center: [
                (size.width.to_f32() - projected[0]) * 0.5 - offset.x,
                (size.height.to_f32() - projected[1]) * 0.5 - offset.y,
            ],
            size,
            shape: caster,
        });
        let bounds = PxSize::new(
            Px(projected[0].ceil() as i32),
            Px(projected[1].ceil() as i32),
        );
        Some((bounds, offset))
    }

    fn sample_region(&self) -> Option<SampleRegion> {
        match self {
            Self::Shadow {
                srgb_composite: true,
                smoothness,
                ..
            } => Some(SampleRegion::PaddedLocal(PaddingRect::uniform(Px(
                smoothness.ceil() as i32,
            )))),
            _ => None,
        }
    }

    fn sample_region_in(&self, space: SceneBlendSpace) -> Option<SampleRegion> {
        match space {
            SceneBlendSpace::Srgb => None,
            SceneBlendSpace::Linear => self.sample_region(),
        }
    }

    fn apply_opacity(&mut self, opacity: f32) {
        fn scale_color(color: &mut Color, factor: f32) {
            *color = color.with_alpha(color.a * factor);
        }

        let factor = opacity.clamp(0.0, 1.0);
        match self {
            Self::GradientBand { colors, .. } => {
                for color in colors {
                    scale_color(color, factor);
                }
            }
            Self::VerticalGradient { top, bottom, .. } => {
                scale_color(top, factor);
                scale_color(bottom, factor);
            }
            Self::Rect { color, .. }
            | Self::FractionalRoundRect { color, .. }
            | Self::ScaledRect { color, .. }
            | Self::OutlinedRect { color, .. }
            | Self::Ellipse { color }
            | Self::OutlinedEllipse { color, .. }
            | Self::Shadow { color, .. } => scale_color(color, factor),
            Self::RippleRect { color, ripple, .. }
            | Self::RippleOutlinedRect { color, ripple, .. } => {
                scale_color(color, factor);
                ripple.alpha *= factor;
            }
            Self::FilledOutlinedRect {
                color,
                border_color,
                ..
            }
            | Self::FilledOutlinedEllipse {
                color,
                border_color,
                ..
            } => {
                scale_color(color, factor);
                scale_color(border_color, factor);
            }
            Self::RippleFilledOutlinedRect {
                color,
                border_color,
                ripple,
                ..
            } => {
                scale_color(color, factor);
                scale_color(border_color, factor);
                ripple.alpha *= factor;
            }
        }
    }
}

/// Properties for ripple effect animation
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RippleProps {
    /// Center position of the ripple in normalized coordinates [-0.5, 0.5]
    pub center: [f32; 2],
    /// If true, the ripple is clipped by the shape bounds.
    ///
    /// If false, the ripple is not clipped by the shape (but is still bounded
    /// by the draw quad).
    pub bounded: bool,
    /// Current radius of the ripple (0.0 to 1.0, where 1.0 covers the entire
    /// shape)
    pub radius: f32,
    /// Alpha value for the ripple effect (0.0 to 1.0)
    pub alpha: f32,
    /// Color of the ripple effect (RGB)
    pub color: Color,
}

impl Default for RippleProps {
    fn default() -> Self {
        Self {
            center: [0.0, 0.0],
            bounded: true,
            radius: 0.0,
            alpha: 0.0,
            color: Color::WHITE,
        }
    }
}

pub(crate) fn rect_to_uniforms(
    command: &ShapeCommand,
    size: PxSize,
    position: PxPosition,
) -> ShapeUniforms {
    let (
        primary_color_rgba,
        border_color_rgba,
        corner_radii,
        corner_g2,
        border_width,
        render_mode,
        ripple,
    ) = match command {
        ShapeCommand::GradientBand { colors, .. } => {
            (colors[0], colors[1], [0.0; 4], [2.0; 4], 0.0, 12.0, None)
        }
        ShapeCommand::VerticalGradient { top, bottom, shape } => {
            let (radii, exponents) = match *shape {
                ResolvedShape::Rounded {
                    corner_radii,
                    corner_g2,
                } => (corner_radii, corner_g2),
                ResolvedShape::Ellipse => ([-1.0; 4], [0.0; 4]),
            };
            (*top, *bottom, radii, exponents, 0.0, 9.0, None)
        }
        ShapeCommand::Rect {
            color,
            corner_radii,
            corner_g2,
        } => (
            *color,
            Color::TRANSPARENT,
            *corner_radii,
            *corner_g2,
            0.0,
            0.0,
            None,
        ),
        ShapeCommand::FractionalRoundRect {
            color,
            corner_radii,
            ..
        } => (
            *color,
            Color::TRANSPARENT,
            *corner_radii,
            [2.0; 4],
            0.0,
            13.0,
            None,
        ),
        ShapeCommand::ScaledRect {
            color,
            corner_radii,
            corner_g2,
            scale,
        } => {
            assert!(
                scale
                    .iter()
                    .all(|value| value.is_finite() && (0.0..=1.0).contains(value)),
                "shape scales must be finite and in 0..=1",
            );
            (
                *color,
                Color::TRANSPARENT,
                *corner_radii,
                *corner_g2,
                0.0,
                2.0,
                None,
            )
        }
        ShapeCommand::OutlinedRect {
            color,
            corner_radii,
            corner_g2,
            border_width,
        } => (
            *color,
            Color::TRANSPARENT,
            *corner_radii,
            *corner_g2,
            *border_width,
            1.0,
            None,
        ),
        ShapeCommand::RippleRect {
            color,
            corner_radii,
            corner_g2,
            ripple,
        } => (
            *color,
            Color::TRANSPARENT,
            *corner_radii,
            *corner_g2,
            0.0,
            3.0,
            Some(*ripple),
        ),
        ShapeCommand::RippleOutlinedRect {
            color,
            corner_radii,
            corner_g2,
            border_width,
            ripple,
        } => (
            *color,
            Color::TRANSPARENT,
            *corner_radii,
            *corner_g2,
            *border_width,
            4.0,
            Some(*ripple),
        ),
        ShapeCommand::Ellipse { color } => (
            *color,
            Color::TRANSPARENT,
            [-1.0, -1.0, -1.0, -1.0],
            [0.0; 4],
            0.0,
            0.0,
            None,
        ),
        ShapeCommand::OutlinedEllipse {
            color,
            border_width,
        } => (
            *color,
            Color::TRANSPARENT,
            [-1.0, -1.0, -1.0, -1.0],
            [0.0; 4],
            *border_width,
            1.0,
            None,
        ),
        ShapeCommand::FilledOutlinedRect {
            color,
            border_color,
            corner_radii,
            corner_g2,
            border_width,
        } => (
            *color,
            *border_color,
            *corner_radii,
            *corner_g2,
            *border_width,
            5.0,
            None,
        ),
        ShapeCommand::RippleFilledOutlinedRect {
            color,
            border_color,
            corner_radii,
            corner_g2,
            border_width,
            ripple,
        } => (
            *color,
            *border_color,
            *corner_radii,
            *corner_g2,
            *border_width,
            5.0,
            Some(*ripple),
        ),
        ShapeCommand::FilledOutlinedEllipse {
            color,
            border_color,
            border_width,
        } => (
            *color,
            *border_color,
            [-1.0, -1.0, -1.0, -1.0],
            [0.0; 4],
            *border_width,
            5.0,
            None,
        ),
        ShapeCommand::Shadow {
            color,
            shape,
            smoothness,
            falloff,
            ..
        } => {
            let (corner_radii, corner_g2) = match *shape {
                ResolvedShape::Rounded {
                    corner_radii,
                    corner_g2,
                } => (corner_radii, corner_g2),
                ResolvedShape::Ellipse => ([-1.0; 4], [0.0; 4]),
            };
            (
                *color,
                Color::TRANSPARENT,
                corner_radii,
                corner_g2,
                if falloff.is_some() {
                    *smoothness
                } else {
                    smoothness / 3.0
                },
                if falloff.is_some() { 7.0 } else { 6.0 },
                None,
            )
        }
    };

    let width = size.width;
    let height = size.height;

    let (ripple_params, ripple_color) = if let ShapeCommand::Shadow {
        cutout: Some(cutout),
        ..
    } = command
    {
        let radii = match cutout.shape {
            ResolvedShape::Rounded { corner_radii, .. } => corner_radii,
            ResolvedShape::Ellipse => [-1.0; 4],
        };
        (
            Vec4::new(
                cutout.center[0],
                cutout.center[1],
                cutout.size.width.to_f32(),
                cutout.size.height.to_f32(),
            ),
            radii.into(),
        )
    } else if let ShapeCommand::GradientBand {
        projection: [x, y, offset],
        interval: [lo, hi],
        ..
    } = *command
    {
        (Vec4::new(x, y, offset, 0.0), Vec4::new(lo, hi, 0.0, 0.0))
    } else if let ShapeCommand::FractionalRoundRect { extent, .. } = command {
        assert!(
            (0.0..=width.to_f32()).contains(&extent[0])
                && (0.0..=height.to_f32()).contains(&extent[1]),
            "fractional rectangle must fit its draw bounds"
        );
        (Vec4::new(extent[0], extent[1], 0.0, 0.0), Vec4::ZERO)
    } else if let ShapeCommand::ScaledRect { scale, .. } = command {
        (Vec4::new(scale[0], scale[1], 0.0, 0.0), Vec4::ZERO)
    } else if let Some(r_props) = ripple {
        let bounded_flag = if r_props.bounded { 1.0 } else { 0.0 };
        (
            Vec4::new(
                r_props.center[0],
                r_props.center[1],
                r_props.radius,
                r_props.alpha,
            ),
            Vec4::new(
                r_props.color.r,
                r_props.color.g,
                r_props.color.b,
                bounded_flag,
            ),
        )
    } else {
        (Vec4::ZERO, Vec4::ZERO)
    };

    let border_color = match command {
        ShapeCommand::Shadow {
            falloff: Some(falloff),
            ..
        } => falloff.uniforms(),
        _ => border_color_rgba.to_array().into(),
    };

    ShapeUniforms {
        corner_radii: corner_radii.into(),
        corner_g2: corner_g2.into(),
        primary_color: primary_color_rgba.to_array().into(),
        border_color,
        render_mode,
        ripple_params,
        ripple_color,
        border_width,
        position: [position.x, position.y, width.to_f32(), height.to_f32()].into(),
        screen_size: Vec2::ZERO, // Will be populated in the pipeline
        scene: Vec4::ZERO,
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "scaled_rect_tests.rs"]
mod scaled_rect_tests;
