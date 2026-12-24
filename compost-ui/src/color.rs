//! Linear sRGB colors.
//!
//! ## Usage
//!
//! Define straight RGBA colors and convert encoded assets explicitly.

use std::sync::LazyLock;

use bytemuck::{Pod, Zeroable};

static SRGB_TO_LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let value = i as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
});

fn linear_to_srgb8(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0 + 0.5) as u8
}

/// Straight RGBA components in linear sRGB, normally in the range `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)] // Ensures C-compatible memory layout for WGPU
pub struct Color {
    /// Red component (0.0 to 1.0)
    pub r: f32,
    /// Green component (0.0 to 1.0)
    pub g: f32,
    /// Blue component (0.0 to 1.0)
    pub b: f32,
    /// Alpha (transparency) component (0.0 = fully transparent, 1.0 = fully
    /// opaque)
    pub a: f32,
}

impl Color {
    /// Fully transparent color (0, 0, 0, 0).
    pub const TRANSPARENT: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    /// Pure black color (0, 0, 0, 1).
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);

    /// Pure white color (1, 1, 1, 1).
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);

    /// Pure red color (1, 0, 0, 1).
    pub const RED: Self = Self::new(1.0, 0.0, 0.0, 1.0);

    /// Pure green color (0, 1, 0, 1).
    pub const GREEN: Self = Self::new(0.0, 1.0, 0.0, 1.0);

    /// Pure blue color (0, 0, 1, 1).
    pub const BLUE: Self = Self::new(0.0, 0.0, 1.0, 1.0);

    /// Gray color (0.12, 0.12, 0.12, 1).
    pub const GRAY: Self = Self::new(0.12, 0.12, 0.12, 1.0);

    /// Alias for [`Color::GRAY`].
    pub const GREY: Self = Self::GRAY;

    /// Teal color (0, 0.5, 0.5, 1).
    pub const TEAL: Self = Self::new(0.0, 0.5, 0.5, 1.0);

    /// Orange color (1, 0.5, 0, 1).
    pub const ORANGE: Self = Self::new(1.0, 0.5, 0.0, 1.0);

    /// Creates a new `Color` from four `f32` values (red, green, blue, alpha).
    #[inline]
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates a new opaque `Color` from three `f32` values (red, green, blue).
    #[inline]
    #[must_use]
    pub const fn from_rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    /// Normalizes byte RGBA components to `[0, 1]` without sRGB decoding.
    #[inline]
    #[must_use]
    pub const fn from_rgba_u8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: a as f32 / 255.0,
        }
    }

    /// Normalizes byte RGB components without sRGB decoding; alpha is 1.
    #[inline]
    #[must_use]
    pub const fn from_rgb_u8(r: u8, g: u8, b: u8) -> Self {
        Self::from_rgba_u8(r, g, b, 255)
    }

    /// Decodes a straight, eight-bit sRGB color into linear RGB with linear alpha.
    #[must_use]
    pub fn from_srgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        let table = &*SRGB_TO_LINEAR;
        Self::new(
            table[r as usize],
            table[g as usize],
            table[b as usize],
            f32::from(a) / 255.0,
        )
    }

    /// Encodes this color as straight, eight-bit sRGB with linear alpha.
    #[must_use]
    pub fn to_srgba8(self) -> [u8; 4] {
        [
            linear_to_srgb8(self.r),
            linear_to_srgb8(self.g),
            linear_to_srgb8(self.b),
            (self.a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        ]
    }

    /// Composites this foreground over a background in eight-bit sRGB.
    #[must_use]
    pub fn composite_over_srgb(self, background: Self) -> Self {
        let [r, g, b, alpha] = self.to_srgba8();
        if alpha == 255 {
            return Self::from_srgba8(r, g, b, alpha);
        }
        let [br, bg, bb, ba] = background.to_srgba8();
        let foreground_weight = u32::from(alpha) * 255;
        let background_weight = u32::from(ba) * (255 - u32::from(alpha));
        let total = foreground_weight + background_weight;
        if total == 0 {
            return Self::TRANSPARENT;
        }
        let channel = |fg, bg| {
            ((u32::from(fg) * foreground_weight + u32::from(bg) * background_weight + total / 2)
                / total) as u8
        };
        Self::from_srgba8(
            channel(r, br),
            channel(g, bg),
            channel(b, bb),
            ((total + 127) / 255) as u8,
        )
    }

    /// Converts the color to an array of `[f32; 4]`.
    #[inline]
    #[must_use]
    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    /// Sets the alpha (transparency) component of the color.
    #[inline]
    #[must_use]
    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self {
            r: self.r,
            g: self.g,
            b: self.b,
            a: alpha,
        }
    }

    /// Composites `overlay` over this base color using straight RGBA values.
    ///
    /// `overlay_alpha` scales the overlay's own alpha. Transparent colors do
    /// not darken the result, and a fully transparent result returns
    /// transparent black.
    ///
    /// # Parameters
    ///
    /// * `overlay` - The color to be composited on top of `self`.
    /// * `overlay_alpha` - Opacity of the overlay in range `[0.0, 1.0]`.
    ///
    /// # Returns
    ///
    /// A new `Color` representing the blended result.
    #[inline]
    #[must_use]
    pub fn blend_over(self, overlay: Color, overlay_alpha: f32) -> Self {
        let source_alpha = overlay.a * overlay_alpha.clamp(0.0, 1.0);
        let destination_alpha = self.a * (1.0 - source_alpha);
        let alpha = source_alpha + destination_alpha;
        if alpha <= 0.0 {
            return Self::TRANSPARENT;
        }
        Self::new(
            overlay.r.mul_add(source_alpha, self.r * destination_alpha) / alpha,
            overlay.g.mul_add(source_alpha, self.g * destination_alpha) / alpha,
            overlay.b.mul_add(source_alpha, self.b * destination_alpha) / alpha,
            alpha,
        )
    }
    /// Interpolates linear components, clamping `t` to `[0, 1]`.
    #[inline]
    #[must_use]
    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: (other.r - self.r).mul_add(t, self.r),
            g: (other.g - self.g).mul_add(t, self.g),
            b: (other.b - self.b).mul_add(t, self.b),
            a: (other.a - self.a).mul_add(t, self.a),
        }
    }
}

impl Color {
    /// Its lightness, green to red, and blue to yellow in the Oklab color space, where
    /// equal steps look equal.
    #[must_use]
    pub fn to_oklab(self) -> [f64; 3] {
        let [r, g, b] = [self.r, self.g, self.b].map(f64::from);
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        [
            0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        ]
    }

    /// The opaque color at an Oklab `position`, as [`to_oklab`](Self::to_oklab) gives it,
    /// brought into the range that a screen shows.
    #[must_use]
    pub fn from_oklab(position: [f64; 3]) -> Self {
        let [lightness, a, b] = position;
        let lightness = lightness.clamp(0.0, 1.0);
        let [a, b] = [a, b].map(|axis| axis.clamp(-0.5, 0.5));
        let l = (lightness + 0.3963377774 * a + 0.2158037573 * b).powi(3);
        let m = (lightness - 0.1055613458 * a - 0.0638541728 * b).powi(3);
        let s = (lightness - 0.0894841775 * a - 1.2914855480 * b).powi(3);
        Self::from_rgb(
            (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s).clamp(0.0, 1.0) as f32,
            (-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s).clamp(0.0, 1.0) as f32,
            (-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s).clamp(0.0, 1.0) as f32,
        )
    }

    /// Goes from this color to `other` by equal steps to the eye, through Oklab, with
    /// `t` clamped to `[0, 1]`.
    #[must_use]
    pub fn lerp_oklab(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let (from, to) = (self.to_oklab(), other.to_oklab());
        Self::from_oklab(std::array::from_fn(|axis| {
            from[axis] + (to[axis] - from[axis]) * f64::from(t)
        }))
        .with_alpha((other.a - self.a).mul_add(t, self.a))
    }

    /// How bright it is, from 0 for black to 1 for white, whatever its alpha.
    #[must_use]
    pub fn luminance(self) -> f32 {
        (0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b).clamp(0.0, 1.0)
    }
}

/// The default color is fully transparent.
impl Default for Color {
    #[inline]
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

/// Converts from a 4-element `f32` array `[r, g, b, a]` to a `Color`.
impl From<[f32; 4]> for Color {
    #[inline]
    fn from([r, g, b, a]: [f32; 4]) -> Self {
        Self { r, g, b, a }
    }
}

/// Converts from a `Color` to a 4-element `f32` array `[r, g, b, a]`.
impl From<Color> for [f32; 4] {
    #[inline]
    fn from(color: Color) -> Self {
        [color.r, color.g, color.b, color.a]
    }
}

/// Converts from a 3-element `f32` array `[r, g, b]` to an opaque `Color`.
impl From<[f32; 3]> for Color {
    #[inline]
    fn from([r, g, b]: [f32; 3]) -> Self {
        Self { r, g, b, a: 1.0 }
    }
}

/// Converts from a 4-element `u8` array `[r, g, b, a]` to a `Color`.
impl From<[u8; 4]> for Color {
    #[inline]
    fn from([r, g, b, a]: [u8; 4]) -> Self {
        Self::from_rgba_u8(r, g, b, a)
    }
}

/// Converts from a 3-element `u8` array `[r, g, b]` to an opaque `Color`.
impl From<[u8; 3]> for Color {
    #[inline]
    fn from([r, g, b]: [u8; 3]) -> Self {
        Self::from_rgb_u8(r, g, b)
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn srgb_compositing_matches_the_opaque_surface_reference() {
        let surface = Color::from_srgba8(20, 24, 41, 255);
        let content = Color::from_srgba8(233, 234, 244, 255).with_alpha(0.38);
        assert_eq!(
            content.composite_over_srgb(surface).to_srgba8(),
            [101, 104, 118, 255]
        );
    }

    #[test]
    fn srgb_compositing_preserves_straight_channels_on_translucent_backgrounds() {
        let foreground = Color::from_srgba8(0xdf, 0x37, 0x21, 0x80);
        let background = Color::from_srgba8(0x41, 0x48, 0xb3, 0x60);
        assert_eq!(
            foreground.composite_over_srgb(background).to_srgba8(),
            [0xb4, 0x3c, 0x49, 0xb0]
        );
        assert_eq!(
            foreground.with_alpha(0.0).composite_over_srgb(background),
            background
        );
        assert_eq!(
            foreground
                .with_alpha(0.0)
                .composite_over_srgb(background.with_alpha(0.0)),
            Color::TRANSPARENT
        );
    }

    fn assert_color(actual: Color, expected: Color) {
        for (actual, expected) in actual.to_array().into_iter().zip(expected.to_array()) {
            assert!(
                (actual - expected).abs() <= 1.0e-6,
                "{actual} != {expected}"
            );
        }
    }

    #[test]
    fn state_layer_over_a_transparent_container_keeps_its_rgb() {
        let layer = Color::new(0.2, 0.4, 0.8, 1.0);
        assert_color(
            Color::TRANSPARENT.blend_over(layer, 0.1),
            layer.with_alpha(0.1),
        );
        assert_color(
            Color::new(1.0, 0.0, 0.0, 0.0).blend_over(layer, 0.1),
            layer.with_alpha(0.1),
        );
    }

    #[test]
    fn source_over_combines_both_alphas_instead_of_interpolating_them() {
        assert_color(
            Color::RED
                .with_alpha(0.5)
                .blend_over(Color::BLUE.with_alpha(0.5), 0.5),
            Color::new(0.6, 0.0, 0.4, 0.625),
        );
        assert_color(
            Color::RED.blend_over(Color::BLUE.with_alpha(0.5), 0.5),
            Color::new(0.75, 0.0, 0.25, 1.0),
        );
    }

    #[test]
    fn transparent_and_opaque_source_endpoints_are_preserved() {
        let base = Color::RED.with_alpha(0.4);
        assert_color(base.blend_over(Color::BLUE, 0.0), base);
        assert_color(base.blend_over(Color::BLUE.with_alpha(0.0), 1.0), base);
        assert_color(base.blend_over(Color::BLUE, 1.0), Color::BLUE);
        assert_color(
            Color::TRANSPARENT.blend_over(Color::TRANSPARENT, 1.0),
            Color::TRANSPARENT,
        );
    }
}
