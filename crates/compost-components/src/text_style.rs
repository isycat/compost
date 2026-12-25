//! How a text looks: its font, size, weight and spacing.

use compost_ui::Dp;

use crate::pipelines::text::pipeline::TextFormat;

/// Font family, metrics, weight, and tracking for a single text style.
#[derive(Clone, PartialEq, Copy, Debug)]
pub struct TextStyle {
    /// Font size in density-independent pixels (dp).
    pub font_size: Dp,
    /// Optional line height override in density-independent pixels (dp).
    pub line_height: Option<Dp>,
    /// CSS-compatible font weight, from 1 to 1000.
    pub font_weight: u16,
    /// Extra spacing between letters in density-independent pixels.
    pub letter_spacing: Dp,
    /// Optional name or generic family such as `"monospace"`.
    /// `None` uses the default sans-serif family.
    pub font_family: Option<&'static str>,
    /// Slants the text, also where the font has no italics of its own.
    pub italic: bool,
    /// The font's OpenType features to use, such as `"tnum"` for digits of one width. Each is
    /// four letters, parted by commas; one followed by 0 is turned off.
    pub font_features: Option<&'static str>,
    /// Draws only the outlines of the letters, this wide and round at their corners, half of it
    /// outside them. It takes no room.
    pub stroke: Option<Dp>,
}

impl From<TextStyle> for TextFormat {
    fn from(style: TextStyle) -> Self {
        Self::new(
            style.font_size,
            style.line_height.unwrap_or(style.font_size),
            style.font_weight,
            style.letter_spacing,
            style.font_family,
        )
        .with_italic(style.italic)
        .with_features(style.font_features)
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_size: Dp(16.0),
            line_height: Some(Dp(24.0)),
            font_weight: 400,
            letter_spacing: Dp(0.0),
            font_family: None,
            italic: false,
            font_features: None,
            stroke: None,
        }
    }
}
