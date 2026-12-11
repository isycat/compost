use compost_ui::{
    Px, PxPosition,
    render::{DrawCommand, DrawRegion, PaddingRect},
};

use super::pipeline::TextData;

/// Draw command carrying formatted text layout data.
#[derive(Debug, Clone, PartialEq)]
pub struct TextCommand {
    /// Glyph layout and styling for the text draw.
    pub data: TextData,
    /// Offset applied to the command relative to the component origin.
    pub offset: PxPosition,
}

impl compost_ui::DrawModifierContent for TextCommand {
    fn draw(&mut self, input: &mut compost_ui::RenderInput<'_>) {
        input
            .metadata_mut()
            .fragment_mut()
            .push_draw_command(self.clone());
    }
}

impl DrawCommand for TextCommand {
    fn draw_region(&self) -> DrawRegion {
        let pad = self.data.shadow_sigma * 3.0;
        let ink = self.data.paint_bounds();
        let [width, height] = self.data.measure_info().size;
        let right = (ink.right - width as i32).max(0) as f32;
        let bottom = (ink.bottom - height as i32).max(0) as f32;
        DrawRegion::PaddedLocal(PaddingRect {
            left: Px((pad - ink.left as f32 - self.offset.x).max(0.0).ceil() as i32),
            top: Px((pad - ink.top as f32 - self.offset.y).max(0.0).ceil() as i32),
            right: Px((pad + right + self.offset.x).max(0.0).ceil() as i32),
            bottom: Px((pad + bottom + self.offset.y).max(0.0).ceil() as i32),
        })
    }

    fn supports_partial_redraw(&self) -> bool {
        true
    }

    fn apply_opacity(&mut self, opacity: f32) {
        self.data.apply_opacity(opacity);
    }
}

/// Describes size constraints for a text draw
#[derive(Debug, PartialEq, Clone, Default)]
pub struct TextConstraint {
    /// Maximum width of the text; `None` is unbounded.
    pub max_width: Option<f32>,
    /// Maximum height of the text; `None` is unbounded.
    pub max_height: Option<f32>,
    /// Keep text on one line and ellipsize horizontal overflow.
    pub single_line: bool,
}

impl std::hash::Hash for TextConstraint {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.single_line.hash(state);
        if let Some(w) = self.max_width {
            w.to_bits().hash(state);
        } else {
            0u32.hash(state); // Hash a constant for None
        }
        if let Some(h) = self.max_height {
            h.to_bits().hash(state);
        } else {
            0u32.hash(state); // Hash a constant for None
        }
    }
}
