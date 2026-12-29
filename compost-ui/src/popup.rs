//! Popups render content above the window from the component that owns it.
//!
//! ## Usage
//!
//! Show menus, tooltips, dialogs, and sheets above main content and earlier popups.

use crate::{
    Callback, CallbackWith, FloatRect, LayoutCoordinates, Modifier, Px, PxPosition, PxRect, PxSize,
    RenderSlot, component_tree::NodeRole, layout::Stack, runtime::CompostRuntime,
    system_back::SystemBackEvent,
};

/// Geometry available to a [`PopupPositionPolicy`], in window coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PopupPositionInput {
    /// The layout node enclosing the popup call, in local units and window
    /// placement.
    pub anchor: LayoutCoordinates,
    /// The part of the anchor left visible by its ancestors' clipping, or
    /// `None` when it is fully clipped.
    pub visible_anchor: Option<FloatRect>,
    /// The area the popup may occupy. Keep the popup inside it; it may differ
    /// from the window.
    pub bounds: FloatRect,
    /// The measured popup content size.
    pub popup_size: PxSize,
}

/// Positions a popup in window coordinates.
///
/// Popup content is measured against the size of
/// [`PopupPositionInput::bounds`] regardless of the anchor, so positioning
/// only moves the measured content.
pub trait PopupPositionPolicy: Clone + PartialEq + 'static {
    /// Returns the window position of the popup's top-left corner.
    fn position(&self, input: &PopupPositionInput) -> PxPosition;
}

/// Positions a popup by whole pixels from the corner of the window it opens in.
///
/// Every provider is a [`PopupPositionPolicy`]. Implement the policy instead for a position that
/// depends on how its anchor is transformed or clipped.
pub trait PopupPositionProvider: Clone + PartialEq + 'static {
    /// Returns where the popup's top-left corner goes. `anchor_bounds` is the layout node
    /// enclosing the popup call.
    fn calculate_position(
        &self,
        anchor_bounds: PxRect,
        window_size: PxSize,
        popup_content_size: PxSize,
    ) -> PxPosition;
}

impl<P: PopupPositionProvider> PopupPositionPolicy for P {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let (anchor, room) = (input.anchor.window_bounds(), input.bounds);
        let whole = |value: f32| Px(value.round() as i32);
        let (left, top) = (whole(anchor.x - room.x), whole(anchor.y - room.y));
        let anchor = PxRect::new(
            left,
            top,
            whole(anchor.x + anchor.width - room.x) - left,
            whole(anchor.y + anchor.height - room.y) - top,
        );
        let window = PxSize::new(whole(room.width), whole(room.height));
        let at = self.calculate_position(anchor, window, input.popup_size);
        PxPosition::from_f32_xy(room.x + at.x, room.y + at.y)
    }
}

/// Places a popup at the window origin, for content that covers the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WindowOrigin;

impl PopupPositionPolicy for WindowOrigin {
    fn position(&self, _input: &PopupPositionInput) -> PxPosition {
        PxPosition::ZERO
    }
}

pub(crate) trait ErasedPopupPosition {
    fn position(&self, input: &PopupPositionInput) -> PxPosition;
}

impl<P: PopupPositionPolicy> ErasedPopupPosition for P {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        PopupPositionPolicy::position(self, input)
    }
}

pub(crate) struct PopupConfig {
    pub(crate) position: Box<dyn ErasedPopupPosition>,
    pub(crate) modal: bool,
    pub(crate) menu: bool,
    pub(crate) isolate_keyboard_input: bool,
    pub(crate) preserve_focus_on_pointer_press: bool,
    pub(crate) dismiss_on_outside_press: bool,
    pub(crate) dismiss_on_escape: bool,
    pub(crate) dismiss_on_back: bool,
    pub(crate) on_dismiss_request: Option<Callback>,
    pub(crate) on_back_preview: Option<CallbackWith<SystemBackEvent>>,
    /// Opening order among popups; later popups stack above earlier siblings.
    pub(crate) sequence: u64,
}

struct MenuTrigger(bool);

impl crate::SemanticsModifierNode for MenuTrigger {
    fn apply(
        &self,
        node: &mut crate::AccessibilityNode,
        _: &mut Option<crate::AccessibilityActionHandler>,
    ) {
        node.has_popup = Some(accesskit::HasPopup::Menu);
        node.expanded = Some(self.0);
    }
}

/// Marks the clickable node opening a [menu](PopupNode::menu).
///
/// Pass the actual open state. A closed trigger can switch menus in one
/// click. Pressing the open trigger only dismisses its menu.
pub fn menu_trigger(under: Modifier, expanded: bool) -> Modifier {
    under.push_semantics(MenuTrigger(expanded))
}

impl PopupConfig {
    pub(crate) fn isolates_keyboard_input(&self) -> bool {
        self.modal || self.isolate_keyboard_input
    }

    pub(crate) fn dismisses_on_outside_press(&self) -> bool {
        self.dismiss_on_outside_press && self.on_dismiss_request.is_some()
    }

    pub(crate) fn dismisses_on_escape(&self) -> bool {
        self.dismiss_on_escape && self.on_dismiss_request.is_some()
    }

    pub(crate) fn dismisses_on_back(&self) -> bool {
        self.dismiss_on_back && self.on_dismiss_request.is_some()
    }
}

/// Emits the current component's node as the root of a popup layer.
///
/// The popup stays logically owned by its call site: contexts, remembered
/// state and focus restoration follow the enclosing component. Non-modal
/// popups also inherit keyboard routing unless they isolate keyboard input.
/// `position` places its content relative to the enclosing layout
/// node, which is the anchor, within its padding. The
/// popup ignores the anchor's ancestors' clipping, scaling, and opacity, draws
/// above the main content, and receives pointer input first. A popup is hidden
/// while its anchor is not placed.
///
/// Popups stack above the layer that declares them. Among popups declared in
/// the same layer, modal popups stack above non-modal ones, and otherwise a
/// popup opened later stacks above an earlier one.
///
/// A popup never closes itself: dismissal requests invoke
/// [`PopupNode::on_dismiss_request`], and the owner removes the popup by no
/// longer calling it. Like [`layout`](crate::layout::layout), it emits the
/// current component's single node.
///
/// # Examples
///
/// ```
/// use compost_ui::{
///     Modifier, remember, compost,
///     popup::{WindowOrigin, popup},
/// };
///
/// #[compost]
/// fn confirmation() {
///     let open = remember(|| true);
///     if open.get() {
///         popup(WindowOrigin)
///             .modal(true)
///             .on_dismiss_request(move || open.set(false))
///             .child(|| {});
///     }
/// }
/// ```
pub fn popup<P: PopupPositionPolicy>(position: P) -> PopupNode {
    crate::runtime::emit_node(NodeRole::Layout, &Stack);
    CompostRuntime::with_mut(|runtime| {
        runtime.component_tree.set_emitted_popup(Box::new(position))
    });
    PopupNode { _private: () }
}

/// The node emitted by [`popup`].
pub struct PopupNode {
    _private: (),
}

impl PopupNode {
    fn configure(self, update: impl FnOnce(&mut PopupConfig)) -> Self {
        CompostRuntime::with_mut(|runtime| runtime.component_tree.configure_emitted_popup(update));
        self
    }

    /// Blocks pointer input, keyboard focus, and accessibility for everything
    /// beneath the popup while it is shown. Defaults to `false`.
    ///
    /// Focus moves into a modal popup when it opens unless its content
    /// requests focus, and returns to the previous target when the popup
    /// closes while it holds focus.
    pub fn modal(self, modal: bool) -> Self {
        self.configure(|config| {
            config.modal = modal;
            config.menu = false;
        })
    }

    /// Makes this popup modal except for pointer input on other
    /// [menu triggers](menu_trigger). Keyboard focus and accessibility
    /// stay in the menu until dismissal, as with [`Self::modal`].
    /// Passing `false` restores non-modal behaviour.
    pub fn menu(self, menu: bool) -> Self {
        self.configure(|config| {
            config.modal = menu;
            config.menu = menu;
        })
    }

    /// Keeps ordinary keyboard input inside this popup while it owns focus.
    ///
    /// Use for non-modal popups that act as their own keyboard surface, such
    /// as focus-taking menus. Modal popups always isolate keyboard input.
    pub fn isolate_keyboard_input(self, isolate: bool) -> Self {
        self.configure(|config| config.isolate_keyboard_input = isolate)
    }

    /// Keeps the current focus when pressing inside this non-modal popup, even
    /// if the focused control normally clears focus on an outside press.
    ///
    /// A popup child can still request focus explicitly. Defaults to `false`.
    pub fn preserve_focus_on_pointer_press(self, preserve: bool) -> Self {
        self.configure(|config| config.preserve_focus_on_pointer_press = preserve)
    }

    /// Requests dismissal when a press lands outside the popup and the popups
    /// it declares. Defaults to `true`. Modal popups consume that press
    /// except when [switching menus](Self::menu).
    pub fn dismiss_on_outside_press(self, dismiss: bool) -> Self {
        self.configure(|config| config.dismiss_on_outside_press = dismiss)
    }

    /// Requests dismissal when Escape is not handled by the focused content.
    /// The active isolated popup receives it. Otherwise the topmost
    /// dismissible non-isolated popup receives it. Defaults to `true`.
    pub fn dismiss_on_escape(self, dismiss: bool) -> Self {
        self.configure(|config| config.dismiss_on_escape = dismiss)
    }

    /// Requests dismissal on system back. Defaults to `true`.
    ///
    /// The topmost dismissible popup receives system back. A predictive
    /// gesture stays with the popup where it started.
    pub fn dismiss_on_back(self, dismiss: bool) -> Self {
        self.configure(|config| config.dismiss_on_back = dismiss)
    }

    /// Follows each phase of a predictive back gesture that may dismiss the
    /// popup, so its content can preview the dismissal. The committed phase
    /// arrives just before [`PopupNode::on_dismiss_request`].
    pub fn on_back_preview(
        self,
        on_back_preview: impl Into<CallbackWith<SystemBackEvent>>,
    ) -> Self {
        let callback = on_back_preview.into();
        self.configure(|config| config.on_back_preview = Some(callback))
    }

    /// Sets the action that dismisses the popup. Without it the popup
    /// ignores dismissal requests.
    pub fn on_dismiss_request(self, on_dismiss_request: impl Into<Callback>) -> Self {
        let callback = on_dismiss_request.into();
        self.configure(|config| config.on_dismiss_request = Some(callback))
    }

    /// Attaches a node-local modifier chain to the popup root.
    pub fn modifier(self, modifier: Modifier) -> Self {
        modifier.attach();
        self
    }

    /// Expands the popup content.
    pub fn child(self, child: impl Into<RenderSlot>) {
        let depth = popup_depth() + 1;
        crate::context::provide_context(PopupDepth(depth), || child.into().render());
    }
}

#[derive(Clone, Copy, PartialEq)]
struct PopupDepth(usize);

/// How many popups the calling component lies in, 0 in the window itself. A popup's content is
/// drawn above whatever lies in fewer.
pub fn popup_depth() -> usize {
    crate::context::use_context::<PopupDepth>().map_or(0, |depth| depth.get().0)
}
