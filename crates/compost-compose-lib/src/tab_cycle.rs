use compost_ui::{
    KeyboardEvent,
    winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
};

/// A recognized keyboard sample for cycling application tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabCycleShortcut {
    /// Move to the next or previous tab.
    Step(isize),
    /// Consume the release without changing the tab.
    Release,
}

/// Matches Ctrl/Cmd+Tab and Ctrl+Alt+Left/Right or L/R.
pub fn tab_cycle_shortcut(
    event: &KeyboardEvent,
    modifiers: ModifiersState,
) -> Option<TabCycleShortcut> {
    let step = if (modifiers.control_key() || modifiers.super_key())
        && event.logical_key == Key::Named(NamedKey::Tab)
    {
        if modifiers.shift_key() { -1 } else { 1 }
    } else if modifiers.control_key() && modifiers.alt_key() && !modifiers.shift_key() {
        match &event.logical_key {
            Key::Named(NamedKey::ArrowLeft) => -1,
            Key::Named(NamedKey::ArrowRight) => 1,
            Key::Character(letter) if letter.eq_ignore_ascii_case("l") => -1,
            Key::Character(letter) if letter.eq_ignore_ascii_case("r") => 1,
            _ => match event.physical_key {
                PhysicalKey::Code(KeyCode::KeyL) => -1,
                PhysicalKey::Code(KeyCode::KeyR) => 1,
                _ => return None,
            },
        }
    } else {
        return None;
    };
    Some(if event.state.is_pressed() {
        TabCycleShortcut::Step(step)
    } else {
        TabCycleShortcut::Release
    })
}

#[cfg(test)]
mod tests {
    use compost_ui::winit::event::ElementState;

    use super::*;

    #[test]
    fn tab_cycle_recognizes_pressed_and_released_chords_without_cycling_on_release() {
        let tab = |state| KeyboardEvent::named(NamedKey::Tab, state);
        assert_eq!(
            tab_cycle_shortcut(
                &tab(ElementState::Pressed),
                ModifiersState::SUPER | ModifiersState::SHIFT
            ),
            Some(TabCycleShortcut::Step(-1)),
        );
        assert_eq!(
            tab_cycle_shortcut(&tab(ElementState::Released), ModifiersState::CONTROL),
            Some(TabCycleShortcut::Release),
        );
        let right = KeyboardEvent::named(NamedKey::ArrowRight, ElementState::Pressed);
        let ctrl_alt = ModifiersState::CONTROL | ModifiersState::ALT;
        assert_eq!(
            tab_cycle_shortcut(&right, ctrl_alt),
            Some(TabCycleShortcut::Step(1))
        );
        assert_eq!(
            tab_cycle_shortcut(&right, ctrl_alt | ModifiersState::SHIFT),
            None
        );
        assert_eq!(
            tab_cycle_shortcut(&tab(ElementState::Pressed), ModifiersState::empty()),
            None
        );
    }
}
