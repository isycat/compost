//! Drawing modifier extensions.
//!
//! ## Usage
//!
//! Attach backgrounds and borders to any subtree.

mod brush;
mod effects;
mod input;
#[cfg(test)]
mod isolated_blur_tests;

pub use brush::Brush;
pub use effects::{
    DropShadow, Outline, TintGradient, backdrop_blur, blurred_shape, blurred_shape_radius,
    drop_shadow, elevation_shadow, glow, keep_backdrop, kept_backdrop_blur, outline,
};

pub(crate) use effects::blur_sigma_px;
#[cfg(test)]
mod insets_tests;
mod visual;
use compost_ui::{Color, Dp, Modifier, modifier::ModifierCapabilityExt as _};

use crate::shape_def::Shape;

use visual::{BackgroundModifierNode, BorderModifierNode};

pub(crate) use input::{with_keyboard_input, with_pointer_input};
pub(crate) use visual::border_width_px;

/// Extensions for drawing around component subtrees.
pub trait ModifierExt {
    /// Draws a background behind the subtree.
    fn background(self, brush: impl Into<Brush>) -> Modifier;

    /// Draws a background behind the subtree using a custom shape.
    fn background_with_shape(self, color: Color, shape: Shape) -> Modifier;

    /// Draws a background scaled around its center while preserving layout and
    /// input bounds.
    ///
    /// Both scale axes must be finite and in `0..=1`. A zero axis draws
    /// nothing.
    fn background_with_scaled_shape(self, color: Color, shape: Shape, scale: [f32; 2]) -> Modifier;

    /// Draws an inside border above the subtree. A zero width draws a one-pixel hairline.
    fn border(self, width: Dp, color: Color) -> Modifier;

    /// Draws a border stroke above the subtree using a custom shape.
    fn border_with_shape(self, width: Dp, color: Color, shape: Shape) -> Modifier;
}

impl ModifierExt for Modifier {
    fn background(self, brush: impl Into<Brush>) -> Modifier {
        let brush = brush.into();
        match brush.solid() {
            Some(color) => self.background_with_shape(color, Shape::RECTANGLE),
            None => self.push_draw(brush),
        }
    }

    fn background_with_shape(self, color: Color, shape: Shape) -> Modifier {
        if color.a <= 0.0 {
            return self;
        }

        self.push_draw(BackgroundModifierNode { color, shape })
    }

    fn background_with_scaled_shape(self, color: Color, shape: Shape, scale: [f32; 2]) -> Modifier {
        assert!(
            scale
                .iter()
                .all(|value| value.is_finite() && (0.0..=1.0).contains(value)),
            "background scales must be finite and in 0..=1",
        );
        self.push_draw(visual::ScaledBackgroundModifierNode {
            color,
            shape,
            scale,
        })
    }

    fn border(self, width: Dp, color: Color) -> Modifier {
        self.border_with_shape(width, color, Shape::RECTANGLE)
    }

    fn border_with_shape(self, width: Dp, color: Color, shape: Shape) -> Modifier {
        if !(width.0 >= 0.0) || color.a <= 0.0 {
            return self;
        }

        self.push_draw(BorderModifierNode {
            width,
            color,
            shape,
        })
    }
}
