//! Shared calendar focus drawing for day and year choices.
//!
//! ## Usage
//!
//! Keep keyboard and assistive-technology focus visible in date selectors.

use compost_ui::Color;

use crate::{md3::surface::record_focus_indicator, shape_def::Shape};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct CalendarFocusIndicator {
    pub(super) visible: bool,
    pub(super) shape: Shape,
    pub(super) color: Color,
}

impl compost_ui::DrawModifierNode for CalendarFocusIndicator {
    fn draw(
        &self,
        context: &mut compost_ui::DrawModifierContext<'_, '_>,
        content: &mut dyn compost_ui::DrawModifierContent,
    ) {
        if self.visible {
            record_focus_indicator(context.render_input, self.shape, self.color);
        }
        content.draw(context.render_input);
    }
}
