//! What a component reads and moves of something that scrolls.

use compost_ui::{PxPosition, State, remember_saveable};

use super::ScrollableController;

/// Where something is scrolled to along the one axis it scrolls by.
///
/// Reading it follows it. It is a handle: every copy moves the same viewport.
#[derive(Clone, Copy, PartialEq)]
pub struct ScrollState(State<ScrollableController>);

/// Keeps a [`ScrollState`] that starts at the top, or where it was left in a page
/// that shows again (see [`SaveableStateHolder`](compost_ui::SaveableStateHolder)).
pub fn remember_scroll_state() -> ScrollState {
    ScrollState(remember_saveable(ScrollableController::new))
}

impl ScrollState {
    /// The state of a viewport that `controller` drives.
    pub fn new(controller: State<ScrollableController>) -> Self {
        Self(controller)
    }

    /// What drives the viewport.
    pub fn controller(self) -> State<ScrollableController> {
        self.0
    }

    fn along<R>(self, read: impl FnOnce(&ScrollableController, bool) -> R) -> R {
        self.0.with(|now| {
            let vertical = now.viewport_axes.is_none_or(|(vertical, _)| vertical);
            read(now, vertical)
        })
    }

    /// How far it is scrolled, in pixels.
    pub fn value(self) -> f32 {
        self.along(|now, vertical| {
            let at = now.child_position();
            0.0 - if vertical { at.y } else { at.x }
        })
    }

    /// How far it can scroll, in pixels.
    pub fn max_value(self) -> f32 {
        self.along(|now, vertical| {
            let extent = now.scroll_extent();
            (if vertical {
                extent.height
            } else {
                extent.width
            })
            .to_f32()
        })
    }

    /// How much of the content shows, in pixels.
    pub fn viewport_size(self) -> f32 {
        self.along(|now, vertical| {
            let size = now.visible_size();
            (if vertical { size.height } else { size.width }).to_f32()
        })
    }

    /// How much of the content there is room for, in pixels, though there may be less of it.
    pub(crate) fn offered_size(self) -> f32 {
        self.along(|now, vertical| {
            let size = now.offered_size();
            (if vertical { size.height } else { size.width }).to_f32()
        })
    }

    /// Whether there is more before what shows.
    pub fn can_scroll_backward(self) -> bool {
        self.value() > 0.5
    }

    /// Whether there is more after what shows.
    pub fn can_scroll_forward(self) -> bool {
        self.value() < self.max_value() - 0.5
    }

    /// Whether it is still on its way: gliding somewhere, or carried on after a finger let go.
    pub fn is_scroll_in_progress(self) -> bool {
        self.0
            .with(ScrollableController::has_pending_animation_frame)
    }

    fn position(self, value: f32) -> PxPosition {
        let at = -value.clamp(0.0, self.max_value());
        if self.along(|_, vertical| vertical) {
            PxPosition::from_f32_xy(0.0, at)
        } else {
            PxPosition::from_f32_xy(at, 0.0)
        }
    }

    /// Goes to `value` pixels at once, within what there is.
    pub fn scroll_to(self, value: f32) {
        let to = self.position(value);
        if to != self.0.with(ScrollableController::child_position) {
            self.0.with_mut(|now| now.set_scroll_position(to));
        }
    }

    /// Goes `delta` pixels on at once, within what there is.
    pub fn scroll_by(self, delta: f32) {
        self.scroll_to(self.value() + delta);
    }

    /// Glides to `value` pixels, within what there is.
    pub fn animate_scroll_to(self, value: f32) {
        let to = self.position(value);
        self.0.with_mut(|now| now.animate_scroll_to(to));
    }

    /// Glides `delta` pixels on, within what there is.
    pub fn animate_scroll_by(self, delta: f32) {
        self.animate_scroll_to(self.value() + delta);
    }

    /// Scrolls no more than it takes for what lies from `start` to `end`, in pixels from
    /// the start of what shows, to be seen whole, or from its start where it is longer.
    pub fn bring_into_view(self, start: f32, end: f32) {
        let over = end - self.viewport_size();
        if (start >= 0.0 && over <= 0.0) || (start < 0.0 && over > 0.0) {
            return;
        }
        self.animate_scroll_by(if start.abs() < over.abs() {
            start
        } else {
            over
        });
    }
}
