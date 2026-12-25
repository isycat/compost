//! Material modifier extensions for scrolling and elevation.
//!
//! ## Usage
//!
//! Make content scrollable with Material scrollbars or cast Material elevation shadows.

mod ripple;
mod shadow;

use compost_foundation::modifier::InteractionState;
use compost_ui::{Color, Modifier, State, modifier::ModifierCapabilityExt as _};

use crate::md3::{
    ripple_state::RippleState, scrollable::ScrollableController, theme::MaterialColorScheme,
};

use self::ripple::RippleIndication;

pub use shadow::ShadowArgs;

/// Material extensions for scrolling and elevation around component subtrees.
pub trait ModifierExt {
    /// Makes this node a vertical scroll viewport driven by `controller`.
    fn vertical_scroll(self, controller: State<ScrollableController>) -> Modifier;

    /// Makes this node a horizontal scroll viewport driven by `controller`.
    fn horizontal_scroll(self, controller: State<ScrollableController>) -> Modifier;

    /// Makes this node a scroll viewport on the selected axes.
    fn scroll(
        self,
        controller: State<ScrollableController>,
        vertical: bool,
        horizontal: bool,
    ) -> Modifier;

    /// Has scrolling over this node drive `controller` on the selected axes, and leaves it to
    /// the content to show where it is scrolled to.
    ///
    /// The content says how long it is with
    /// [`override_child_size`](ScrollableController::override_child_size).
    fn scrollable(
        self,
        controller: State<ScrollableController>,
        vertical: bool,
        horizontal: bool,
    ) -> Modifier;

    /// Paints Material interaction feedback in this modifier's bounds.
    ///
    /// Share the interaction state with the input modifier. Start and release
    /// the ripple from that modifier's pointer callbacks. An outer clip
    /// constrains the indication to the control's shape.
    fn ripple_indication(
        self,
        interaction: State<InteractionState>,
        ripple: State<RippleState>,
        color: Color,
    ) -> Modifier;

    /// Adds a Material elevation shadow.
    fn shadow(self, scheme: &MaterialColorScheme, args: &ShadowArgs) -> Modifier;
}

impl ModifierExt for Modifier {
    fn ripple_indication(
        self,
        interaction: State<InteractionState>,
        ripple: State<RippleState>,
        color: Color,
    ) -> Modifier {
        self.push_build(RippleIndication {
            interaction,
            ripple,
            color,
        })
    }

    fn vertical_scroll(self, controller: State<ScrollableController>) -> Modifier {
        crate::md3::scrollable::apply_scroll_modifier(self, controller, true, false, true)
    }

    fn horizontal_scroll(self, controller: State<ScrollableController>) -> Modifier {
        crate::md3::scrollable::apply_scroll_modifier(self, controller, false, true, true)
    }

    fn scroll(
        self,
        controller: State<ScrollableController>,
        vertical: bool,
        horizontal: bool,
    ) -> Modifier {
        crate::md3::scrollable::apply_scroll_modifier(self, controller, vertical, horizontal, true)
    }

    fn scrollable(
        self,
        controller: State<ScrollableController>,
        vertical: bool,
        horizontal: bool,
    ) -> Modifier {
        crate::md3::scrollable::apply_scroll_modifier(self, controller, vertical, horizontal, false)
    }

    fn shadow(self, scheme: &MaterialColorScheme, args: &ShadowArgs) -> Modifier {
        shadow::apply_shadow_modifier(self, scheme, args.clone())
    }
}
