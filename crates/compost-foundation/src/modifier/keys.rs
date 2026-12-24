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
        keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
    },
};

/// One key as it goes down or comes up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    event: KeyboardEvent,
    modifiers: ModifiersState,
}

impl KeyEvent {
    /// A key of `event` with `modifiers` held.
    pub fn new(event: KeyboardEvent, modifiers: ModifiersState) -> Self {
        Self { event, modifiers }
    }

    /// Whether it goes down, and doesn't come up.
    pub fn is_key_down(&self) -> bool {
        self.event.state == ElementState::Pressed
    }

    /// The key itself, by what the keyboard's layout has on it: a letter wherever that
    /// layout puts it, and the number pad's keys as keys of their own.
    pub fn key(&self) -> Option<KeyCode> {
        let placed = match self.event.physical_key {
            PhysicalKey::Code(code) => Some(code),
            PhysicalKey::Unidentified(_) => None,
        };
        if let Some(code) = placed.filter(|code| is_on_number_pad(*code)) {
            return Some(code);
        }
        match &self.event.logical_key {
            Key::Named(key) => named_code(*key).or(placed),
            Key::Character(written) => {
                let code = written.chars().next().and_then(written_code);
                match placed {
                    // Shift and the layout change what a digit or a sign writes, not which key it is.
                    Some(placed) if !code.is_some_and(is_letter) && !is_letter(placed) => {
                        Some(placed)
                    }
                    _ => code.or(placed),
                }
            }
            _ => placed,
        }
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
    pub fn event(&self) -> &KeyboardEvent {
        &self.event
    }
}

const fn is_on_number_pad(code: KeyCode) -> bool {
    use KeyCode as K;
    matches!(
        code,
        K::Numpad0
            | K::Numpad1
            | K::Numpad2
            | K::Numpad3
            | K::Numpad4
            | K::Numpad5
            | K::Numpad6
            | K::Numpad7
            | K::Numpad8
            | K::Numpad9
            | K::NumpadAdd
            | K::NumpadSubtract
            | K::NumpadMultiply
            | K::NumpadDivide
            | K::NumpadDecimal
            | K::NumpadEnter
    )
}

const LETTERS: [KeyCode; 26] = {
    use KeyCode as K;
    [
        K::KeyA,
        K::KeyB,
        K::KeyC,
        K::KeyD,
        K::KeyE,
        K::KeyF,
        K::KeyG,
        K::KeyH,
        K::KeyI,
        K::KeyJ,
        K::KeyK,
        K::KeyL,
        K::KeyM,
        K::KeyN,
        K::KeyO,
        K::KeyP,
        K::KeyQ,
        K::KeyR,
        K::KeyS,
        K::KeyT,
        K::KeyU,
        K::KeyV,
        K::KeyW,
        K::KeyX,
        K::KeyY,
        K::KeyZ,
    ]
};

fn is_letter(code: KeyCode) -> bool {
    LETTERS.contains(&code)
}

fn written_code(written: char) -> Option<KeyCode> {
    use KeyCode as K;
    let written = written.to_ascii_lowercase();
    if written.is_ascii_lowercase() {
        return Some(LETTERS[usize::from(written as u8 - b'a')]);
    }
    Some(match written {
        '0' => K::Digit0,
        '1' => K::Digit1,
        '2' => K::Digit2,
        '3' => K::Digit3,
        '4' => K::Digit4,
        '5' => K::Digit5,
        '6' => K::Digit6,
        '7' => K::Digit7,
        '8' => K::Digit8,
        '9' => K::Digit9,
        '-' => K::Minus,
        '=' => K::Equal,
        ',' => K::Comma,
        '.' => K::Period,
        '/' => K::Slash,
        '\\' => K::Backslash,
        ';' => K::Semicolon,
        '\'' => K::Quote,
        '[' => K::BracketLeft,
        ']' => K::BracketRight,
        '`' => K::Backquote,
        _ => return None,
    })
}

const fn named_code(key: NamedKey) -> Option<KeyCode> {
    use KeyCode as K;
    Some(match key {
        NamedKey::ArrowUp => K::ArrowUp,
        NamedKey::ArrowDown => K::ArrowDown,
        NamedKey::ArrowLeft => K::ArrowLeft,
        NamedKey::ArrowRight => K::ArrowRight,
        NamedKey::Enter => K::Enter,
        NamedKey::Space => K::Space,
        NamedKey::Tab => K::Tab,
        NamedKey::Escape => K::Escape,
        NamedKey::Backspace => K::Backspace,
        NamedKey::Delete => K::Delete,
        NamedKey::Insert => K::Insert,
        NamedKey::Home => K::Home,
        NamedKey::End => K::End,
        NamedKey::PageUp => K::PageUp,
        NamedKey::PageDown => K::PageDown,
        NamedKey::F1 => K::F1,
        NamedKey::F2 => K::F2,
        NamedKey::F3 => K::F3,
        NamedKey::F4 => K::F4,
        NamedKey::F5 => K::F5,
        NamedKey::F6 => K::F6,
        NamedKey::F7 => K::F7,
        NamedKey::F8 => K::F8,
        NamedKey::F9 => K::F9,
        NamedKey::F10 => K::F10,
        NamedKey::F11 => K::F11,
        NamedKey::F12 => K::F12,
        _ => return None,
    })
}

struct Hears<F>(F);

impl<F: Fn(&KeyEvent) -> bool + 'static> KeyboardInputModifierNode for Hears<F> {
    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        let modifiers = input.key_modifiers;
        input
            .keyboard_events
            .retain(|event| !(self.0)(&KeyEvent::new(event.clone(), modifiers)));
    }
}

pub(super) fn on_key_event(
    base: Modifier,
    handler: impl Fn(&KeyEvent) -> bool + 'static,
) -> Modifier {
    base.push_keyboard_input(Hears(handler))
}

pub(super) fn on_preview_key_event(
    base: Modifier,
    handler: impl Fn(&KeyEvent) -> bool + 'static,
) -> Modifier {
    base.push_keyboard_preview_input(Hears(handler))
}

#[cfg(test)]
mod tests {
    use compost_ui::winit::keyboard::KeyLocation;

    use super::*;

    fn key(physical: KeyCode, logical: Key) -> Option<KeyCode> {
        let event = KeyboardEvent {
            physical_key: PhysicalKey::Code(physical),
            logical_key: logical,
            text: None,
            location: KeyLocation::Standard,
            state: ElementState::Pressed,
            repeat: false,
        };
        KeyEvent::new(event, ModifiersState::empty()).key()
    }

    #[test]
    fn a_key_is_what_the_layout_has_on_it() {
        let writes = |written: &str| Key::Character(written.into());
        // AZERTY has an A where QWERTY has a Q, and its M where the semicolon is.
        assert_eq!(key(KeyCode::KeyQ, writes("A")), Some(KeyCode::KeyA));
        assert_eq!(key(KeyCode::Semicolon, writes("m")), Some(KeyCode::KeyM));
        // Shift writes another sign with the same key.
        assert_eq!(key(KeyCode::Digit1, writes("!")), Some(KeyCode::Digit1));
        assert_eq!(key(KeyCode::Slash, writes("?")), Some(KeyCode::Slash));
        assert_eq!(
            key(KeyCode::NumpadEnter, Key::Named(NamedKey::Enter)),
            Some(KeyCode::NumpadEnter)
        );
        assert_eq!(key(KeyCode::Numpad4, writes("4")), Some(KeyCode::Numpad4));
    }
}
