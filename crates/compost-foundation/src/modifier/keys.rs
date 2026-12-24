//! Key events, one at a time.
//!
//! ## Usage
//!
//! Hear the keys of a control that has the keyboard, or of anything within it.

use compost_ui::{
    KeyboardEvent, KeyboardInput, KeyboardInputModifierNode, Modifier,
    modifier::ModifierCapabilityExt as _,
    winit::{
        event::ElementState,
        keyboard::{Key, ModifiersState, NamedKey},
    },
};

/// One key as it goes down or comes up.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent<'a> {
    event: &'a KeyboardEvent,
    modifiers: ModifiersState,
}

impl<'a> KeyEvent<'a> {
    /// A key of `event` with `modifiers` held.
    pub fn new(event: &'a KeyboardEvent, modifiers: ModifiersState) -> Self {
        Self { event, modifiers }
    }

    /// Whether it goes down, and doesn't come up.
    pub fn is_key_down(&self) -> bool {
        self.event.state == ElementState::Pressed
    }

    /// The key, where it has a name and writes nothing.
    pub fn named(&self) -> Option<NamedKey> {
        match self.event.logical_key {
            Key::Named(key) => Some(key),
            _ => None,
        }
    }

    /// Whether it is `key`.
    pub fn is(&self, key: NamedKey) -> bool {
        self.named() == Some(key)
    }

    /// The first character that the key writes on this keyboard's layout.
    pub fn character(&self) -> Option<char> {
        match &self.event.logical_key {
            Key::Character(written) => written.chars().next(),
            _ => None,
        }
    }

    /// Whether Alt is held.
    pub fn is_alt_pressed(&self) -> bool {
        self.modifiers.alt_key()
    }

    /// Whether Ctrl is held.
    pub fn is_ctrl_pressed(&self) -> bool {
        self.modifiers.control_key()
    }

    /// Whether the Command or Windows key is held.
    pub fn is_meta_pressed(&self) -> bool {
        self.modifiers.super_key()
    }

    /// Whether Shift is held.
    pub fn is_shift_pressed(&self) -> bool {
        self.modifiers.shift_key()
    }

    /// The keys held with it.
    pub fn modifiers(&self) -> ModifiersState {
        self.modifiers
    }

    /// The whole sample.
    pub fn event(&self) -> &'a KeyboardEvent {
        self.event
    }
}

struct Hears<F>(F);

impl<F: Fn(&KeyEvent<'_>) -> bool + 'static> KeyboardInputModifierNode for Hears<F> {
    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        let modifiers = input.key_modifiers;
        input
            .keyboard_events
            .retain(|event| !(self.0)(&KeyEvent { event, modifiers }));
    }
}

pub(super) fn on_key_event(
    base: Modifier,
    handler: impl Fn(&KeyEvent<'_>) -> bool + 'static,
) -> Modifier {
    base.push_keyboard_input(Hears(handler))
}

pub(super) fn on_preview_key_event(
    base: Modifier,
    handler: impl Fn(&KeyEvent<'_>) -> bool + 'static,
) -> Modifier {
    base.push_keyboard_preview_input(Hears(handler))
}
