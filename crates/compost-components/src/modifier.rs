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
    DropShadow, Outline, TintGradient, blurred_shape, blurred_shape_radius, elevation_shadow, glow,
};

pub(crate) use effects::blur_sigma_px;

#[cfg(test)]
mod insets_tests;
mod visual;
use compost_ui::{CallbackWith, Color, Dp, Modifier, modifier::ModifierCapabilityExt as _};

use crate::{canvas::DrawScope, shape_def::Shape};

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

    /// Draws a shadow around a shape, beneath the content and never inside the shape, so
    /// that a translucent shape does not show its own shadow.
    fn drop_shadow(self, shadow: DropShadow, shape: Shape) -> Modifier;

    /// Draws a line around a shape, concentric with it, without changing its layout.
    fn outline(self, outline: Outline, shape: Shape) -> Modifier;

    /// Draws what lies behind the node within `shape`, blurred by `radius`, under the rest of it.
    ///
    /// Only what was drawn before it is seen: the window's content beneath a dialog, or a page beneath a bar.
    fn backdrop_blur(self, radius: Dp, shape: Shape) -> Modifier;

    /// Keeps the node as drawn, clear where it draws nothing, as the backdrop that
    /// [`kept_backdrop_blur`](Self::kept_backdrop_blur) draws, whatever is laid between the two.
    ///
    /// For a window's content, under a shade and a dialog that shows the content through it
    /// without the shade. One kept later takes its place.
    fn keep_backdrop(self) -> Modifier;

    /// [`backdrop_blur`](Self::backdrop_blur) of the backdrop as [`keep_backdrop`](Self::keep_backdrop) kept it.
    fn kept_backdrop_blur(self, radius: Dp, shape: Shape) -> Modifier;

    /// Draws on the node's own room beneath what is within it.
    fn draw_behind(self, on_draw: impl Into<CallbackWith<DrawScope>>) -> Modifier;

    /// Draws on the node's own room over what is within it.
    fn draw_over(self, on_draw: impl Into<CallbackWith<DrawScope>>) -> Modifier;
}

impl ModifierExt for Modifier {
    fn drop_shadow(self, shadow: DropShadow, shape: Shape) -> Modifier {
        effects::drop_shadow(self, shadow, shape)
    }

    fn outline(self, outline: Outline, shape: Shape) -> Modifier {
        effects::outline(self, outline, shape)
    }

    fn backdrop_blur(self, radius: Dp, shape: Shape) -> Modifier {
        effects::backdrop_blur(self, radius, shape)
    }

    fn keep_backdrop(self) -> Modifier {
        effects::keep_backdrop(self)
    }

    fn kept_backdrop_blur(self, radius: Dp, shape: Shape) -> Modifier {
        effects::kept_backdrop_blur(self, radius, shape)
    }

    fn draw_behind(self, on_draw: impl Into<CallbackWith<DrawScope>>) -> Modifier {
        crate::canvas::draw_behind(self, on_draw)
    }

    fn draw_over(self, on_draw: impl Into<CallbackWith<DrawScope>>) -> Modifier {
        crate::canvas::draw_over(self, on_draw)
    }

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
