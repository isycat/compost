//! Popups placed within what opens them.
//!
//! ## Usage
//!
//! Place a popup at a corner, an edge or the middle of the component that opens it.

use compost_ui::{Px, PxPosition, PxRect, PxSize, popup::PopupPositionProvider};

use crate::alignment::Alignment;

/// Aligns a popup within its anchor, whether or not the window has room for it there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlignedPopup {
    /// Where within the anchor the popup lies.
    pub alignment: Alignment,
    /// How far from there it is moved.
    pub offset: PxPosition,
}

impl AlignedPopup {
    /// A popup at `alignment` of its anchor, moved by `offset`.
    pub const fn new(alignment: Alignment, offset: PxPosition) -> Self {
        Self { alignment, offset }
    }
}

impl PopupPositionProvider for AlignedPopup {
    fn calculate_position(
        &self,
        anchor_bounds: PxRect,
        _window_size: PxSize,
        popup_content_size: PxSize,
    ) -> PxPosition {
        use Alignment::{
            BottomCenter, BottomEnd, BottomStart, Center, CenterEnd, CenterStart, TopCenter,
            TopEnd, TopStart,
        };
        let across = anchor_bounds.width - popup_content_size.width;
        let down = anchor_bounds.height - popup_content_size.height;
        let x = match self.alignment {
            TopStart | CenterStart | BottomStart => Px::ZERO,
            TopCenter | Center | BottomCenter => across / 2,
            TopEnd | CenterEnd | BottomEnd => across,
        };
        let y = match self.alignment {
            TopStart | TopCenter | TopEnd => Px::ZERO,
            CenterStart | Center | CenterEnd => down / 2,
            BottomStart | BottomCenter | BottomEnd => down,
        };
        PxPosition::new(anchor_bounds.x + x, anchor_bounds.y + y) + self.offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_lies_within_its_anchor_and_goes_past_the_window() {
        let anchor = PxRect {
            x: Px(10),
            y: Px(20),
            width: Px(12),
            height: Px(100),
        };
        let size = PxSize::new(Px(40), Px(20));
        let at =
            |alignment| {
                AlignedPopup::new(alignment, PxPosition::from_f32_xy(-18.0, 5.0))
                    .calculate_position(anchor, PxSize::new(Px(100), Px(100)), size)
            };
        assert_eq!(at(Alignment::TopEnd), PxPosition::from_f32_xy(-36.0, 25.0));
        assert_eq!(at(Alignment::Center), PxPosition::from_f32_xy(-22.0, 65.0));
    }
}
