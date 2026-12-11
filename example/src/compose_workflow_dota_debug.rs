use compost_components::{
    boxed::box_with_constraints,
    column::column,
    md3::{
        divider::{horizontal_divider, vertical_divider},
        lazy_list::{LazyListController, lazy_column},
        scrollable::ScrollBarBehavior,
        text::text,
    },
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    Color, Constraint, Dp, FocusRequester, KeyboardInput, KeyboardInputModifierNode, Modifier, Px,
    State, compost, launch, remember,
    winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey},
};

use super::{MaterialTheme, srgb};

#[derive(Clone, Copy)]
pub(super) struct DotaShortcuts {
    pub selected_tab: State<usize>,
    pub tab_before_debug: State<Option<usize>>,
    pub fallback_focus: FocusRequester,
}

impl KeyboardInputModifierNode for DotaShortcuts {
    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        let modifiers = input.key_modifiers;
        input.keyboard_events.retain(|event| {
            let pressed = event.state.is_pressed();
            if pressed && event.logical_key == Key::Named(NamedKey::Escape) {
                compost_ui::focus::clear_focus(true);
                self.fallback_focus.request_focus();
                return false;
            }
            if pressed
                && (event.logical_key == Key::Named(NamedKey::F12)
                    || event.physical_key == PhysicalKey::Code(KeyCode::Backquote)
                    || matches!(&event.logical_key, Key::Character(key) if key.as_str() == "`"))
            {
                if let Some(tab) = self.tab_before_debug.get() {
                    self.selected_tab.set(tab);
                    self.tab_before_debug.set(None);
                } else {
                    self.tab_before_debug.set(Some(self.selected_tab.get()));
                    self.selected_tab.set(3);
                }
                self.fallback_focus.request_focus();
                return false;
            }
            if pressed
                && self.tab_before_debug.get().is_none()
                && modifiers.control_key()
                && modifiers.alt_key()
                && let Some(delta) = letter_tab_delta(event)
            {
                cycle_tab(self.selected_tab, delta);
                return false;
            }
            true
        });
    }
}

#[derive(Clone, Copy)]
pub(super) struct DotaTabCycle {
    pub selected_tab: State<usize>,
    pub tab_before_debug: State<Option<usize>>,
}

impl KeyboardInputModifierNode for DotaTabCycle {
    fn is_window_shortcut_handler(&self) -> bool {
        true
    }

    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        if self.tab_before_debug.get().is_some() {
            return;
        }
        let modifiers = input.key_modifiers;
        input.keyboard_events.retain(|event| {
            match compost_compose_lib::tab_cycle_shortcut(event, modifiers) {
                Some(compost_compose_lib::TabCycleShortcut::Step(delta)) => {
                    cycle_tab(self.selected_tab, delta);
                    false
                }
                Some(compost_compose_lib::TabCycleShortcut::Release) => false,
                None => true,
            }
        });
    }
}

fn letter_tab_delta(event: &compost_ui::KeyboardEvent) -> Option<isize> {
    match &event.logical_key {
        Key::Character(letter) if letter.eq_ignore_ascii_case("l") => Some(-1),
        Key::Character(letter) if letter.eq_ignore_ascii_case("r") => Some(1),
        _ => match event.physical_key {
            PhysicalKey::Code(KeyCode::KeyL) => Some(-1),
            PhysicalKey::Code(KeyCode::KeyR) => Some(1),
            _ => None,
        },
    }
}

fn cycle_tab(selected: State<usize>, delta: isize) {
    selected.with_mut(|tab| *tab = (*tab as isize + delta).rem_euclid(4) as usize);
}

#[compost]
pub(super) fn dota_debug_overlay(logs: Vec<String>, context: Option<String>) {
    box_with_constraints(move |constraints: Constraint| {
        let width = constraints
            .width
            .resolve_max()
            .map_or(f32::INFINITY, Px::to_f32);
        let height = constraints
            .height
            .resolve_max()
            .map_or(f32::INFINITY, Px::to_f32);
        let json = context
            .clone()
            .unwrap_or_else(|| "No GameContext available".into());
        let logs = logs.clone();
        if height >= width * 1.2 {
            column()
                .modifier(Modifier::new().fill_max_size())
                .children(move || {
                    debug_log(logs.clone()).modifier(Modifier::new().weight(1.0));
                    horizontal_divider()
                        .color(srgb(136, 136, 136))
                        .thickness(Dp(1.0));
                    debug_context(json.clone()).modifier(Modifier::new().weight(1.0));
                });
        } else {
            row()
                .modifier(Modifier::new().fill_max_size())
                .children(move || {
                    debug_log(logs.clone()).modifier(Modifier::new().weight(1.0));
                    vertical_divider()
                        .color(srgb(136, 136, 136))
                        .thickness(Dp(1.0));
                    debug_context(json.clone()).modifier(Modifier::new().weight(1.0));
                });
        }
    })
    .modifier(
        Modifier::new()
            .fill_max_size()
            .background(Color::BLACK.with_alpha(221.0 / 255.0))
            .padding_all(Dp(8.0)),
    );
}

#[compost]
fn debug_log(logs: Vec<String>, modifier: Option<Modifier>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let controller = remember(LazyListController::new);
    let count = logs.len();
    launch(count, async move {
        if let Some(last) = count.checked_sub(1) {
            controller.with_mut(|list| list.animate_scroll_to_item(last, Dp::ZERO));
        }
    });
    column()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_height()
                .padding_all(Dp(4.0)),
        )
        .children(move || {
            text("Console Logs")
                .style(material.with(|theme| theme.typography.title_small.clone()))
                .color(srgb(255, 255, 0));
            spacer().modifier(Modifier::new().height(Dp(4.0)));
            let logs = logs.clone();
            lazy_column()
                .modifier(Modifier::new().fill_max_size())
                .controller(controller)
                .scrollbar_behavior(ScrollBarBehavior::Hidden)
                .items(logs.len(), move |index| {
                    let mut style = material.with(|theme| theme.typography.body_large.clone());
                    style.font_size = Dp(12.0);
                    style.font_family = Some("monospace");
                    text(logs[index].clone())
                        .style(style)
                        .color(Color::WHITE)
                        .modifier(Modifier::new().padding_symmetric(Dp::ZERO, Dp(1.0)));
                });
        });
}

#[compost]
fn debug_context(json: String, modifier: Option<Modifier>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    column()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_height()
                .padding_all(Dp(4.0)),
        )
        .children(move || {
            text("GameContext (JSON)")
                .style(material.with(|theme| theme.typography.title_small.clone()))
                .color(srgb(0, 255, 255));
            spacer().modifier(Modifier::new().height(Dp(4.0)));
            let json = json.clone();
            lazy_column()
                .modifier(Modifier::new().fill_max_size())
                .scrollbar_behavior(ScrollBarBehavior::Hidden)
                .items(1, move |_| {
                    let mut style = material.with(|theme| theme.typography.body_large.clone());
                    style.font_size = Dp(12.0);
                    style.font_family = Some("monospace");
                    text(json.clone()).style(style).color(srgb(204, 204, 204));
                });
        });
}
