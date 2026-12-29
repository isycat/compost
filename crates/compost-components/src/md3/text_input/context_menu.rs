//! The menu of a plain text field: Cut, Copy, Paste and Select all under a right press.

use compost_foundation::modifier::{ClickableArgs, ModifierExt as _, SemanticsArgs};
use compost_platform::clipboard;
use compost_ui::{
    Callback, CallbackWith, Color, DownRequirement, Dp, FocusProperties, Modifier,
    PointerEventPass, PressKeyEventType, Px, PxPosition, PxRect, PxSize, State,
    accesskit::Role,
    compost,
    modifier::FocusModifierExt as _,
    popup::{PopupPositionProvider, WindowOrigin, popup},
    use_context,
    winit::keyboard::NamedKey,
};

use crate::{
    alignment::Alignment,
    boxed::boxed,
    column::column,
    md3::{
        modifier::{ModifierExt as _, ShadowArgs},
        text::text,
        theme::MaterialColorScheme,
    },
    modifier::ModifierExt as _,
    res::I18N,
};

use super::{TextInputController, TextInputValue, observing_value_change, paste_text};

/// The colors of the menu a right press opens in a
/// [`basic_text_field`](super::basic_text_field). Provide another with
/// [`provide_context`](compost_ui::provide_context); without one it is [`LIGHT`](Self::LIGHT).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextContextMenuColors {
    /// Behind the menu.
    pub background: Color,
    /// The text of what can be done.
    pub text: Color,
    /// The text of what cannot be done now.
    pub disabled_text: Color,
    /// Behind the entry that is pointed at.
    pub hover: Color,
}

impl TextContextMenuColors {
    /// Black on white.
    pub const LIGHT: Self = Self {
        background: Color::WHITE,
        text: Color::BLACK,
        disabled_text: Color::new(0.0, 0.0, 0.0, 0.38),
        hover: Color::new(0.0, 0.0, 0.0, 0.04),
    };

    /// White on nearly black.
    pub const DARK: Self = Self {
        background: Color::from_rgb(0.006_05, 0.006_05, 0.006_05),
        text: Color::WHITE,
        disabled_text: Color::new(1.0, 1.0, 1.0, 0.38),
        hover: Color::new(1.0, 1.0, 1.0, 0.04),
    };
}

impl Default for TextContextMenuColors {
    fn default() -> Self {
        Self::LIGHT
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl Act {
    const ALL: [Self; 4] = [Self::Cut, Self::Copy, Self::Paste, Self::SelectAll];

    fn name(self) -> &'static str {
        match self {
            Self::Cut => "md3-cut",
            Self::Copy => "md3-copy",
            Self::Paste => "md3-paste",
            Self::SelectAll => "md3-select-all",
        }
    }
}

/// A field's menu while it is open.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Open {
    /// Where in the window it was asked for.
    at: PxPosition,
    /// Whether there is something to paste, as it was opened.
    pastes: bool,
}

/// The menu of one field. The field keeps the focus while it is open, so that its caller neither
/// keeps what was typed nor chooses anew, and hands its keys to the menu.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ContextMenu {
    pub open: State<Option<Open>>,
    /// The entry that is pointed at, or that the arrow keys came to.
    pub lit: State<Option<usize>>,
    pub editor: State<TextInputController>,
    pub on_value_change: CallbackWith<TextInputValue>,
    pub read_only: bool,
    pub secure: bool,
}

impl ContextMenu {
    /// Opens it under a right press on what this lies on.
    pub(super) fn opened_by(self, field: Modifier) -> Modifier {
        field.pointer_input(self, move |mut scope| async move {
            let right = Some(PressKeyEventType::Right);
            while let Some(mut down) = scope
                .await_first_down(PointerEventPass::Main, right, DownRequirement::Unconsumed)
                .await
            {
                down.consume();
                self.lit.set(None);
                self.open.set(down.position.map(|at| Open {
                    at,
                    pastes: !self.read_only && clipboard::may_have_text(),
                }));
            }
        })
    }

    /// Gives it the keys of the field while it is open, before the field and its caller hear them.
    pub(super) fn keyed(self) -> Modifier {
        Modifier::new().on_preview_key_event(move |event| {
            let Some(open) = self.open.get() else {
                return false;
            };
            if !event.is_key_down() {
                return true;
            }
            match event.named() {
                Some(NamedKey::ArrowDown) => self.step(open, 1),
                Some(NamedKey::ArrowUp) => self.step(open, Act::ALL.len() - 1),
                Some(NamedKey::Tab) if event.is_shift_pressed() => {
                    self.step(open, Act::ALL.len() - 1);
                }
                Some(NamedKey::Tab) => self.step(open, 1),
                Some(NamedKey::Enter | NamedKey::Space) => {
                    if let Some(lit) = self.lit.get() {
                        self.run(Act::ALL[lit]);
                    }
                }
                Some(NamedKey::Escape) => self.close(),
                _ => {}
            }
            true
        })
    }

    fn close(self) {
        self.open.set_if_changed(None);
    }

    /// Lights the next entry that can be done, `by` further.
    fn step(self, open: Open, by: usize) {
        let count = Act::ALL.len();
        let first = if by == 1 { count - 1 } else { 0 };
        let from = self.lit.get().unwrap_or(first);
        let next = (1..=count)
            .map(|on| (from + on * by) % count)
            .find(|&at| self.can(Act::ALL[at], open));
        self.lit.set_if_changed(next);
    }

    fn can(self, act: Act, open: Open) -> bool {
        let (chosen, all) = self.editor.with(|editor| {
            let selected = editor.selected_text().unwrap_or_default().len();
            (selected > 0, selected == editor.text().len())
        });
        match act {
            Act::Cut => chosen && !self.secure && !self.read_only,
            Act::Copy => chosen && !self.secure,
            Act::Paste => open.pastes,
            Act::SelectAll => !all,
        }
    }

    /// Does it, closes the menu, and leaves the field with the focus.
    fn run(self, act: Act) {
        self.close();
        let (editor, notify) = (self.editor, Some(self.on_value_change));
        let as_typed = CallbackWith::identity();
        match act {
            Act::Cut => observing_value_change(editor, notify, || {
                editor.with_mut(|editor| editor.cut_selection_with_pipeline(as_typed, None));
            }),
            Act::Copy => {
                editor.with(TextInputController::copy_selection_to_clipboard);
            }
            Act::Paste => paste_text(editor, notify, as_typed, None),
            Act::SelectAll => observing_value_change(editor, notify, || {
                editor.with_mut(TextInputController::select_all);
            }),
        }
        let focus = editor.with(|editor| *editor.focus_handler());
        if !focus.is_focused() {
            focus.request_focus();
        }
    }
}

/// Puts the menu's corner where it was asked for, and on the other side of that where the window
/// has no room.
#[derive(Clone, Copy, PartialEq)]
struct At(PxPosition);

impl PopupPositionProvider for At {
    fn calculate_position(&self, _: PxRect, window: PxSize, menu: PxSize) -> PxPosition {
        let margin = Dp(4.0).to_px();
        let along = |at: Px, length: Px, room: Px| {
            let turned = if at + length > room - margin {
                at - length
            } else {
                at
            };
            turned.max(margin)
        };
        PxPosition::new(
            along(self.0.x_px(), menu.width, window.width),
            along(self.0.y_px(), menu.height, window.height),
        )
    }
}

/// The menu itself, over all of the window, which only closes it when pressed elsewhere.
#[compost]
pub(super) fn text_context_menu(menu: ContextMenu) {
    let Some(open) = menu.open.get() else {
        return;
    };
    popup(WindowOrigin)
        .preserve_focus_on_pointer_press(true)
        .dismiss_on_outside_press(false)
        .dismiss_on_escape(false)
        .child(move || {
            boxed()
                .modifier(Modifier::new().fill_max_size().pointer_input_once(
                    move |mut scope| async move {
                        loop {
                            let mut event = scope.await_pointer_event(PointerEventPass::Main).await;
                            if event.is_cancelled() {
                                return;
                            }
                            if event.is_press() {
                                menu.close();
                            }
                            event.consume();
                        }
                    },
                ))
                .children(|| {});
        });
    text_context_menu_entries(menu, open);
}

#[compost]
fn text_context_menu_entries(menu: ContextMenu, open: Open) {
    let colors = use_context::<TextContextMenuColors>()
        .map(|colors| colors.get())
        .unwrap_or_default();
    popup(At(open.at))
        .preserve_focus_on_pointer_press(true)
        .dismiss_on_outside_press(false)
        // Where the field has no focus, no key comes by it.
        .on_dismiss_request(move || menu.close())
        .child(move || {
            let shadow = ShadowArgs {
                elevation: Dp(8.0),
                ..ShadowArgs::default()
            };
            column()
                .modifier(
                    Modifier::new()
                        .shadow(&MaterialColorScheme::default(), &shadow)
                        .background(colors.background)
                        .focus_properties(FocusProperties::new().can_focus(false))
                        .semantics(SemanticsArgs {
                            role: Some(Role::Menu),
                            ..SemanticsArgs::default()
                        })
                        .padding_symmetric(Dp::ZERO, Dp(4.0))
                        .max_intrinsic_width(),
                )
                .children(move || {
                    for (at, act) in Act::ALL.into_iter().enumerate() {
                        text_context_menu_entry(menu, open, at, act, colors);
                    }
                });
        });
}

#[compost]
fn text_context_menu_entry(
    menu: ContextMenu,
    open: Open,
    at: usize,
    act: Act,
    colors: TextContextMenuColors,
) {
    let enabled = menu.can(act, open);
    let name = I18N.text(act.name());
    let lit = enabled && menu.lit.get() == Some(at);
    let modifier = Modifier::new()
        .fill_max_width()
        .pointer_input(menu, move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Main).await;
                if event.is_cancelled() {
                    return;
                }
                if event.is_enter() {
                    menu.lit.set_if_changed(Some(at));
                } else if event.is_exit() && menu.lit.get() == Some(at) {
                    menu.lit.set(None);
                }
            }
        })
        .clickable(ClickableArgs {
            on_click: Callback::new(move || menu.run(act)),
            enabled,
            role: Some(Role::MenuItem),
            label: Some(name.to_string()),
            ..ClickableArgs::default()
        })
        .background(if lit {
            colors.hover
        } else {
            Color::TRANSPARENT
        })
        .size_in(Some(Dp(112.0)), Some(Dp(280.0)), Some(Dp(32.0)), None)
        .padding_symmetric(Dp(16.0), Dp::ZERO);
    boxed()
        .modifier(modifier)
        .alignment(Alignment::CenterStart)
        .children(move || {
            text(name.to_string()).color(if enabled {
                colors.text
            } else {
                colors.disabled_text
            });
        });
}
