//! Compost screens exercising workflows from the Compose reference apps.

use std::sync::LazyLock;

use compost_components::{
    alignment::{Alignment, CrossAxisAlignment, MainAxisAlignment},
    boxed::boxed,
    column::column,
    flow_row::flow_row,
    image::image,
    md3::{
        button::button,
        checkbox::checkbox,
        divider::horizontal_divider,
        icon::icon,
        icon_button::icon_button,
        lazy_list::{LazyListController, lazy_column},
        material_icons::filled,
        modifier::ModifierExt as _,
        ripple_state::{RippleSpec, RippleState},
        scrollable::ScrollableController,
        slider::slider,
        surface::surface,
        switch::switch,
        tabs::{tab, tabs},
        text::{TextAlign, TextOverflow, text},
        text_field::text_field,
        theme::{MaterialColorScheme, MaterialTheme, material_theme},
    },
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::{
    ClickableArgs, InteractionState, ModifierExt as _, PointerEventContext,
};
use compost_ui::{Color, Dp, Modifier, RenderSlot, RenderSlotWith, State, compost, remember};

#[path = "compose_workflow_images.rs"]
mod images;
use images::HERO_GROUPS;
#[path = "compose_workflow_sprite.rs"]
mod sprite;
#[path = "compose_workflow_team_preferences.rs"]
mod team_preferences;

#[path = "compose_workflow_badges.rs"]
mod badges;
#[cfg(feature = "workflow-comparisons")]
#[path = "compose_workflow_dota_debug.rs"]
mod dota_debug;
#[cfg(feature = "workflow-comparisons")]
#[path = "compose_workflow_dota_suggestion.rs"]
mod dota_suggestion;
#[cfg(feature = "workflow-comparisons")]
#[path = "compose_workflow_poke_search.rs"]
mod poke_search;
#[cfg(feature = "workflow-comparisons")]
#[path = "compose_workflow_poke_windows.rs"]
pub(crate) mod poke_windows;
#[cfg(feature = "workflow-comparisons")]
#[path = "compose_workflow_pokemon_usage.rs"]
mod pokemon_usage;
#[cfg(all(test, feature = "workflow-comparisons"))]
#[path = "compose_workflow_window_tests.rs"]
mod window_tests;
use badges::{move_pill, type_badges, type_icon_group};

pub(crate) use badges::PILL_FONTS;

fn srgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_srgba8(r, g, b, 255)
}

fn poke_theme() -> MaterialTheme {
    static THEME: LazyLock<MaterialTheme> = LazyLock::new(|| {
        let mut theme = MaterialTheme::from_color_scheme(MaterialColorScheme::dark());
        let scheme = &mut theme.color_scheme;
        scheme.primary = srgb(0x8e, 0x7b, 0xf5);
        scheme.surface_tint = scheme.primary;
        scheme.on_primary = srgb(255, 255, 255);
        scheme.primary_container = srgb(0x2b, 0x26, 0x60);
        scheme.on_primary_container = srgb(0xe0, 0xdb, 0xff);
        scheme.secondary = srgb(0x9d, 0x90, 0xff);
        scheme.on_secondary = srgb(0x1a, 0x16, 0x33);
        scheme.secondary_container = srgb(0x2c, 0x2a, 0x5e);
        scheme.on_secondary_container = srgb(0xd6, 0xcf, 0xff);
        scheme.tertiary = srgb(0x8e, 0x84, 0xe0);
        scheme.on_tertiary = Color::WHITE;
        scheme.tertiary_container = srgb(0x3a, 0x35, 0x70);
        scheme.on_tertiary_container = srgb(0xe5, 0xe1, 0xff);
        scheme.background = srgb(0x0c, 0x0f, 0x1d);
        scheme.on_background = srgb(0xe9, 0xea, 0xf4);
        scheme.surface_variant = srgb(0x20, 0x24, 0x3a);
        scheme.surface = srgb(0x14, 0x18, 0x29);
        scheme.on_surface = srgb(0xe9, 0xea, 0xf4);
        scheme.on_surface_variant = srgb(0x9b, 0x98, 0xc6);
        scheme.error = srgb(0xff, 0xb4, 0xab);
        scheme.on_error = srgb(0x69, 0x00, 0x05);
        scheme.error_container = srgb(0x93, 0x00, 0x0a);
        scheme.on_error_container = srgb(0xff, 0xda, 0xd6);
        scheme.outline = srgb(0x3b, 0x3f, 0x5e);
        scheme.outline_variant = srgb(0x26, 0x2a, 0x41);
        theme
    });
    THEME.clone()
}

fn dota_theme() -> MaterialTheme {
    static THEME: LazyLock<MaterialTheme> = LazyLock::new(|| {
        let mut theme = MaterialTheme::from_color_scheme(MaterialColorScheme::dark());
        let scheme = &mut theme.color_scheme;
        scheme.primary = srgb(0xbf, 0x1f, 0x1f);
        scheme.surface_tint = scheme.primary;
        scheme.on_primary = srgb(255, 255, 255);
        scheme.primary_container = srgb(0x8b, 0x16, 0x16);
        scheme.on_primary_container = srgb(0xff, 0xda, 0xd6);
        scheme.secondary = srgb(0x7f, 0x7f, 0x7f);
        scheme.on_secondary = Color::WHITE;
        scheme.secondary_container = srgb(0x5f, 0x5f, 0x5f);
        scheme.on_secondary_container = srgb(0xe0, 0xe0, 0xe0);
        scheme.tertiary = srgb(0x6f, 0x6f, 0x6f);
        scheme.on_tertiary = Color::WHITE;
        scheme.tertiary_container = srgb(0x4f, 0x4f, 0x4f);
        scheme.on_tertiary_container = srgb(0xd0, 0xd0, 0xd0);
        scheme.background = srgb(0x1c, 0x1c, 0x1e);
        scheme.on_background = srgb(0xe5, 0xe5, 0xea);
        scheme.surface_variant = srgb(0x3a, 0x3a, 0x3c);
        scheme.surface = srgb(0x2c, 0x2c, 0x2e);
        scheme.on_surface = srgb(0xe5, 0xe5, 0xea);
        scheme.on_surface_variant = srgb(0xae, 0xae, 0xb2);
        scheme.error = srgb(0xff, 0xb4, 0xab);
        scheme.on_error = srgb(0x69, 0x00, 0x05);
        scheme.error_container = srgb(0x93, 0x00, 0x0a);
        scheme.on_error_container = srgb(0xff, 0xda, 0xd6);
        scheme.outline = srgb(0x93, 0x8f, 0x99);
        scheme.outline_variant = srgb(0x49, 0x45, 0x4f);
        theme
    });
    THEME.clone()
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
pub(crate) fn poke_window() {
    poke_app_window(false);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
pub(crate) fn poke_tv_window() {
    poke_app_window(true);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_app_window(is_tv: bool) {
    let fixture = compost_ui::use_context::<PokeCrashFixture>().map(|fixture| fixture.get());
    let error = match fixture.map(|fixture| fixture.error) {
        Some(error) => error,
        None => remember(|| None::<PokeFatalError>),
    };
    material_theme().theme(poke_theme).child(move || {
        poke_ui_alive_probe().on_paint_optional(fixture.and_then(|fixture| fixture.on_paint));
        if let Some(fatal) = error.get() {
            poke_fatal_error_screen(fatal, move || error.set(None));
        } else {
            poke_halp().initial_tv(is_tv);
        }
    });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PokeFatalError {
    pub(crate) message: String,
    pub(crate) trace: String,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct PokeCrashFixture {
    pub(crate) error: State<Option<PokeFatalError>>,
    pub(crate) on_paint: Option<compost_ui::Callback>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, PartialEq)]
struct PokeHeartbeat {
    pulse: State<u64>,
    on_paint: Option<compost_ui::Callback>,
}

#[cfg(feature = "workflow-comparisons")]
impl compost_ui::DrawModifierNode for PokeHeartbeat {
    fn draw(
        &self,
        context: &mut compost_ui::DrawModifierContext<'_, '_>,
        content: &mut dyn compost_ui::DrawModifierContent,
    ) {
        self.pulse.get();
        if let Some(record) = self.on_paint {
            record.call();
        }
        content.draw(context.render_input);
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_ui_alive_probe(on_paint: Option<compost_ui::Callback>) {
    use compost_ui::modifier::ModifierCapabilityExt as _;

    let pulse = remember(|| 0u64);
    compost_ui::launch_once(async move {
        loop {
            compost_ui::time::delay(std::time::Duration::from_secs(1)).await;
            pulse.with_mut(|value| *value = value.wrapping_add(1));
        }
    });
    boxed().modifier(
        Modifier::new()
            .size(Dp(1.0), Dp(1.0))
            .push_draw(PokeHeartbeat { pulse, on_paint }),
    );
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_fatal_error_screen(error: PokeFatalError, on_dismiss: compost_ui::Callback) {
    use compost_components::md3::selection_container::selection_container;

    let typography = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.typography);
    let mut title_style = typography.title_large;
    title_style.font_weight = 700;
    let mut trace_style = compost_ui::use_context::<compost_components::md3::theme::TextStyle>()
        .map_or(typography.body_large, |style| style.get());
    trace_style.font_family = Some("monospace");
    trace_style.font_size = Dp(12.0);
    trace_style.line_height = Some(Dp(16.0));
    let scroll = remember(ScrollableController::new);
    boxed()
        .modifier(
            Modifier::new()
                .fill_max_size()
                .background(srgb(0x17, 0x0d, 0x10))
                .padding_all(Dp(20.0)),
        )
        .children(move || {
            let on_dismiss = on_dismiss.clone();
            let message = error.message.clone();
            let trace = error.trace.clone();
            column()
                .modifier(Modifier::new().fill_max_size())
                .children(move || {
                    text("⚠  Something crashed")
                        .style(title_style)
                        .color(srgb(0xff, 0x5c, 0x7a));
                    text(message.clone())
                        .style(typography.body_medium)
                        .color(srgb(0xff, 0xb3, 0xc1))
                        .modifier(Modifier::new().padding(compost_ui::Insets::new(
                            Dp::ZERO,
                            Dp(4.0),
                            Dp::ZERO,
                            Dp(12.0),
                        )));
                    selection_container({
                        let trace = trace.clone();
                        move || {
                            text(trace.clone())
                                .style(trace_style)
                                .color(srgb(0xd0, 0xd0, 0xd0))
                                .modifier(Modifier::new().vertical_scroll(scroll));
                        }
                    })
                    .scroll_controller(scroll)
                    .modifier(
                        Modifier::new()
                            .weight(1.0)
                            .fill_max_width()
                            .background_with_shape(srgb(0x0e, 0x0a, 0x0c), badges::rounded(8.0))
                            .padding_all(Dp(12.0)),
                    );
                    let on_dismiss = on_dismiss.clone();
                    let trace = trace.clone();
                    row()
                        .modifier(Modifier::new().padding(compost_ui::Insets::new(
                            Dp::ZERO,
                            Dp(12.0),
                            Dp::ZERO,
                            Dp::ZERO,
                        )))
                        .item_spacing(Dp(8.0))
                        .children(move || {
                            let trace = trace.clone();
                            button()
                                .on_click(move || compost_platform::clipboard::set_text(&trace))
                                .child(|| {
                                    text("Copy");
                                });
                            button().on_click_shared(on_dismiss.clone()).child(|| {
                                text("Dismiss");
                            });
                            text("logged to ~/.pokehalp/crash.log")
                                .style(typography.body_small)
                                .modifier(Modifier::new().align(Alignment::CenterStart))
                                .color(srgb(0x8a, 0x8a, 0x8a));
                        });
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
pub(crate) fn dota_window() {
    material_theme().theme(dota_theme).child(|| {
        dota_halp();
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
pub(crate) fn comparisons() {
    let selection = remember(|| 0);
    material_theme().theme(poke_theme).child(move || {
        column()
            .modifier(Modifier::new().fill_max_size())
            .children(move || {
                tabs(selection.get())
                    .modifier(Modifier::new().fill_max_width())
                    .container_color(srgb(0x20, 0x20, 0x20))
                    .min_tab_height(Dp(29.0))
                    .tab_padding(Dp::ZERO)
                    .on_select(move |index| selection.set(index))
                    .content(move |row| {
                        tab(row).label("PokéHALP!");
                        tab(row).label("DotaHALP!");
                    });
                boxed()
                    .modifier(Modifier::new().weight(1.0).fill_max_size())
                    .children(move || {
                        if selection.get() == 0 {
                            poke_window();
                        } else {
                            dota_window();
                        }
                    });
            });
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_halp(
    navigation_request: Option<State<Option<PokeNavigationDirection>>>,
    startup_error: Option<State<Option<String>>>,
    index_status: Option<PokeIndexStatus>,
    initial_tv: Option<bool>,
    tv_capture: Option<PokeTvCapture>,
    tv_draft: Option<PokeTvDraft>,
    video_settings: Option<PokeTvSettings>,
    save_screenshot: Option<compost_ui::CallbackWith<(), Option<String>>>,
) {
    use compost_ui::modifier::ModifierCapabilityExt as _;
    use compost_ui::{CursorEventContent, PointerEventPass, PressKeyEventType};

    let selected = remember(|| 0);
    let show_number = remember(|| false);
    let initial_tv = initial_tv.unwrap_or(false);
    let tv_open = remember(|| initial_tv);
    let inbox = remember(Vec::<poke_windows::WindowAction>::new);
    let companion = remember(|| poke_windows::WindowLink::new(initial_tv, inbox));
    let replay = PokeReplaySettings {
        paused: remember(|| false),
        cutoff: remember(String::new),
        rebuilding: remember(|| false),
    };
    complete_poke_fixture_action(replay.rebuilding);
    let teams_query = remember(|| None::<String>);
    let tv_settings = if let Some(settings) = video_settings {
        settings
    } else {
        PokeTvSettings {
            capture_devices: remember(Vec::new),
            selected_capture_device: remember(|| None),
            saved_capture_device: None,
            max_fps: remember(|| 0),
            detection_interval: remember(|| 200.0),
            audio_enabled: remember(|| true),
            audio_devices: remember(Vec::new),
            selected_audio_device: remember(|| None),
            audio_level: remember(|| 0.0),
            audio_volume: remember(|| 1.0),
            overlay_enabled: remember(|| true),
            refreshing_data: remember(|| false),
            actions: None,
        }
    };
    complete_poke_fixture_action(tv_settings.refreshing_data);
    let search_style = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.typography.body_medium);
    let database = PokeDatabaseState {
        history: remember(Vec::new),
        table_scroll: remember(ScrollableController::new),
        list_scroll: remember(ScrollableController::new),
        table_list: remember(LazyListController::new),
        result_list: remember(LazyListController::new),
        detail_scroll: remember(ScrollableController::new),
        filter: remember(String::new),
        search_value: remember(compost_components::md3::text_input::TextInputValue::default),
        search_controller: remember(|| {
            compost_components::md3::text_input::TextInputController::new(
                search_style.font_size,
                search_style.line_height,
            )
        }),
        focus: remember(compost_ui::FocusRequester::new).get(),
        order: remember(|| (1_usize, true)),
        shown_table_order: remember(|| None),
        category: remember(|| 0_usize),
        generation: remember(compost_compose_lib::FilterSelection::default),
        regulation: remember(compost_compose_lib::FilterSelection::default),
    };
    #[cfg(test)]
    if let Some(probe) = compost_ui::use_context::<window_tests::DatabaseScrollProbe>() {
        probe.with(|probe| probe.set(Some(database.list_scroll)));
    }
    let history = remember(PokeNavigationHistory::default);
    if inbox.with(|actions| !actions.is_empty()) {
        let actions = inbox.with_mut(std::mem::take);
        for action in actions {
            match action {
                poke_windows::WindowAction::Pokemon(name) => {
                    if let Some(entry) = find_entry(1, &name) {
                        database.category.set(entry.kind);
                        database.select(Some(entry));
                        selected.set(0);
                        tv_open.set(false);
                    }
                }
                poke_windows::WindowAction::Team(query) => {
                    teams_query.set(Some(query));
                    selected.set(1);
                    tv_open.set(false);
                }
                poke_windows::WindowAction::Focus => {}
            }
        }
    }
    let tab = selected.get();
    let location = PokeLocation {
        tab,
        entry: if tab == 0 { database.current() } else { None },
    };
    compost_ui::launch(location, async move {
        history.with_mut(|history| history.record(location));
    });
    if let Some(request) = navigation_request {
        compost_ui::launch(request.get(), async move {
            if let Some(direction) = request.get() {
                travel_poke_history(history, selected, database, direction);
                request.set(None);
            }
        });
    }
    let items = vec![
        compost_compose_lib::AppTab {
            title: None,
            icon: Some(RenderSlot::new(|| {
                icon()
                    .painter(filled::STORAGE_SVG)
                    .content_description("Database");
            })),
        },
        compost_compose_lib::AppTab {
            title: None,
            icon: Some(RenderSlot::new(|| {
                icon()
                    .painter(filled::GROUPS_SVG)
                    .content_description("Teams");
            })),
        },
        compost_compose_lib::AppTab {
            title: None,
            icon: Some(RenderSlot::new(|| {
                icon()
                    .painter(filled::SETTINGS_SVG)
                    .content_description("Settings");
            })),
        },
    ];
    if tv_open.get() {
        poke_tv_window_content(tv_settings, move || {
            if !initial_tv || !companion.with(|link| link.send(poke_windows::WindowAction::Focus)) {
                tv_open.set(false);
            }
        })
        .capture_optional(tv_capture)
        .draft_optional(tv_draft)
        .save_screenshot_optional(save_screenshot)
        .on_navigate(move |destination| {
            if initial_tv {
                let action = match &destination {
                    PokeTvNavigation::Pokemon(entry) => {
                        poke_windows::WindowAction::Pokemon(entry.name.to_owned())
                    }
                    PokeTvNavigation::Team(query) => {
                        poke_windows::WindowAction::Team(query.clone())
                    }
                };
                if companion.with(|link| link.send(action)) {
                    return;
                }
            }
            match destination {
                PokeTvNavigation::Pokemon(entry) => {
                    database.category.set(entry.kind);
                    database.select(Some(entry));
                    selected.set(0);
                }
                PokeTvNavigation::Team(query) => {
                    teams_query.set(Some(query));
                    selected.set(1);
                }
            }
            tv_open.set(false);
        });
        return;
    }
    boxed()
        .modifier(
            Modifier::new()
                .fill_max_size()
                .pointer_input_once(move |mut scope| async move {
                    loop {
                        let event = scope.await_pointer_event(PointerEventPass::Main).await;
                        if event.is_cancelled() {
                            break;
                        }
                        for change in event.changes {
                            let direction = match change.content {
                                CursorEventContent::Pressed(PressKeyEventType::Back) => {
                                    PokeNavigationDirection::Back
                                }
                                CursorEventContent::Pressed(PressKeyEventType::Forward) => {
                                    PokeNavigationDirection::Forward
                                }
                                _ => continue,
                            };
                            travel_poke_history(history, selected, database, direction);
                        }
                    }
                })
                .push_keyboard_preview_input(PokeTabShortcuts(selected)),
        )
        .children(move || {
            let scheme = compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .with(|theme| theme.color_scheme.clone());
            compost_compose_lib::app_layout(
                items.clone(),
                selected.get(),
                move |index| selected.set(index),
                move |index| match index {
                    0 => {
                        poke_database(show_number, database).index_status_optional(index_status);
                    }
                    1 => {
                        teams_screen(false)
                            .pending_query(teams_query)
                            .navigate(move |entry| {
                                database.select(Some(entry));
                                selected.set(0);
                            });
                    }
                    _ => {
                        poke_settings(
                            show_number,
                            replay,
                            tv_settings.refreshing_data,
                            move || {
                                if initial_tv
                                    || !companion
                                        .with(|link| link.send(poke_windows::WindowAction::Focus))
                                {
                                    tv_open.set(true);
                                }
                            },
                        )
                        .index_status_optional(index_status);
                    }
                },
            )
            .container(scheme.background)
            .accent(scheme.primary);
            if let Some(error) = startup_error
                && let Some(message) = error.get()
            {
                halp_alert("Startup error", message, move || error.set(None));
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct PokeLocation {
    tab: usize,
    entry: Option<DatabaseEntry>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
enum PokeNavigationDirection {
    Back,
    Forward,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Default)]
struct PokeNavigationHistory {
    current: Option<PokeLocation>,
    back: Vec<PokeLocation>,
    forward: Vec<PokeLocation>,
}

#[cfg(feature = "workflow-comparisons")]
impl PokeNavigationHistory {
    fn record(&mut self, location: PokeLocation) {
        if self.current != Some(location) {
            self.back.extend(self.current.replace(location));
            self.forward.clear();
        }
    }

    fn travel(&mut self, direction: PokeNavigationDirection) -> Option<PokeLocation> {
        let (previous, next) = match direction {
            PokeNavigationDirection::Back => (&mut self.back, &mut self.forward),
            PokeNavigationDirection::Forward => (&mut self.forward, &mut self.back),
        };
        let location = previous.pop()?;
        next.extend(self.current.replace(location));
        Some(location)
    }
}

#[cfg(feature = "workflow-comparisons")]
fn travel_poke_history(
    history: State<PokeNavigationHistory>,
    selected: State<usize>,
    database: PokeDatabaseState,
    direction: PokeNavigationDirection,
) -> bool {
    let Some(location) = history.with_mut(|history| history.travel(direction)) else {
        return false;
    };
    selected.set(location.tab);
    if location.tab == 0 && database.current() != location.entry {
        database.select(location.entry);
    }
    true
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy)]
struct PokeTabShortcuts(State<usize>);

#[cfg(feature = "workflow-comparisons")]
impl compost_ui::KeyboardInputModifierNode for PokeTabShortcuts {
    fn on_keyboard_input(&self, input: compost_ui::KeyboardInput<'_>) {
        use compost_ui::winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

        let modifiers = input.key_modifiers;
        input.keyboard_events.retain(|event| {
            if !event.state.is_pressed() {
                return true;
            }
            if event.logical_key == Key::Named(NamedKey::Escape) {
                compost_ui::focus::clear_focus(true);
                return false;
            }
            let step = if (modifiers.control_key() || modifiers.super_key())
                && event.logical_key == Key::Named(NamedKey::Tab)
            {
                if modifiers.shift_key() { -1 } else { 1 }
            } else if modifiers.control_key() && modifiers.alt_key() {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyL) => -1,
                    PhysicalKey::Code(KeyCode::KeyR) => 1,
                    _ => return true,
                }
            } else {
                return true;
            };
            self.0
                .with_mut(|tab| *tab = (*tab as isize + step).rem_euclid(3) as usize);
            false
        });
    }
}

#[cfg(feature = "workflow-comparisons")]
const DATABASE_COLUMNS: [(&str, f32); 11] = [
    ("#", 0.6),
    ("Name", 2.4),
    ("Type", 1.0),
    ("Usage", 1.0),
    ("HP", 0.8),
    ("Atk", 0.8),
    ("Def", 0.8),
    ("SpA", 0.8),
    ("SpD", 0.8),
    ("Spe", 0.8),
    ("BST", 0.8),
];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct DatabaseEntry {
    kind: usize,
    in_search_index: bool,
    has_dex_metadata: bool,
    sort_name: &'static str,
    damage_class: &'static str,
    effect: &'static str,
    id: u16,
    dex_number: u32,
    name: &'static str,
    affinity: &'static str,
    usage_percent_bits: Option<u64>,
    stats: [u16; 6],
    weight_hectograms: u16,
    generation: usize,
}

#[cfg(feature = "workflow-comparisons")]
impl DatabaseEntry {
    fn usage_pct(self) -> Option<f64> {
        self.usage_percent_bits.map(f64::from_bits)
    }

    fn total(self) -> u16 {
        self.stats.into_iter().sum()
    }
}

impl DatabaseEntry {
    fn allowed_in_format(self, label: &str, species: &[u16]) -> bool {
        if species.binary_search(&self.id).is_err() {
            return false;
        }
        let slug = POKEMON_FORMS
            .slug_by_name
            .get(self.name)
            .copied()
            .unwrap_or_default();
        if !(slug.contains("-mega") || slug.contains("-primal")) {
            return true;
        }
        if slug.ends_with("-mega-z") {
            return matches!(label, "M-C" | "M-D") && M_D_Z_MEGAS.contains(&self.id);
        }
        match label {
            "M-A" => M_A_MEGAS.contains(&self.id),
            "M-B" => M_A_MEGAS.contains(&self.id) || M_B_ADDITIONS.contains(&self.id),
            "M-C" => {
                M_A_MEGAS.contains(&self.id)
                    || M_B_ADDITIONS.contains(&self.id)
                    || M_C_ADDITIONS.contains(&self.id)
            }
            "M-D" => M_D_MEGAS.contains(&self.id),
            _ => false,
        }
    }

    fn reference(kind: usize, name: &'static str) -> Self {
        find_entry(kind, name).unwrap_or(Self {
            kind,
            in_search_index: false,
            has_dex_metadata: false,
            name,
            sort_name: name,
            id: 0,
            dex_number: 0,
            affinity: "",
            usage_percent_bits: None,
            stats: [0; 6],
            weight_hectograms: 0,
            generation: 0,
            damage_class: "",
            effect: "",
        })
    }
}

const FORMATS: &[(&str, &[u16])] = include!("../assets/halp/regulation-pools.rs");
const FORMAT_IDS: &[&str] = &["reg-m-a", "reg-m-b", "reg-m-c", "reg-m-d", "reg-i", "reg-h"];
const M_A_MEGAS: &[u16] = &[
    3, 6, 9, 15, 18, 36, 65, 71, 80, 94, 115, 121, 127, 130, 142, 149, 154, 160, 181, 208, 212,
    214, 227, 229, 248, 282, 302, 306, 308, 310, 319, 323, 334, 354, 358, 359, 362, 428, 445, 448,
    460, 475, 478, 500, 530, 531, 609, 623, 652, 655, 658, 670, 678, 701, 740, 780, 952, 970,
];
const M_B_ADDITIONS: &[u16] = &[
    26, 254, 257, 260, 303, 376, 398, 545, 560, 604, 668, 687, 689, 691, 870,
];
const M_C_ADDITIONS: &[u16] = &[373, 768, 998];
const M_D_MEGAS: &[u16] = &[
    3, 6, 9, 15, 18, 26, 36, 65, 71, 80, 94, 115, 121, 127, 130, 142, 149, 154, 160, 181, 208, 212,
    214, 227, 229, 248, 254, 257, 260, 282, 302, 303, 306, 308, 310, 319, 323, 334, 354, 358, 359,
    362, 373, 376, 380, 381, 398, 428, 445, 448, 460, 475, 478, 485, 500, 530, 531, 545, 560, 604,
    609, 623, 652, 655, 658, 668, 670, 678, 687, 689, 691, 701, 740, 768, 780, 870, 952, 970, 978,
    998,
];
const M_D_Z_MEGAS: &[u16] = &[359, 445, 448];
static DATABASE_ENTRIES: std::sync::LazyLock<Vec<DatabaseEntry>> = std::sync::LazyLock::new(|| {
    include_str!("../assets/halp/database.tsv")
        .lines()
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            let number = |i: usize| fields[i].parse::<u16>().expect("bundled Pokédex number");
            DatabaseEntry {
                kind: usize::from(number(0)),
                name: fields[1],
                in_search_index: fields.get(16) != Some(&"dex-only"),
                has_dex_metadata: fields.get(16) != Some(&"index-only"),
                sort_name: fields[2],
                id: number(3),
                dex_number: fields[15].parse().expect("bundled Pokédex form number"),
                affinity: fields[4],
                usage_percent_bits: (!fields[5].is_empty()).then(|| {
                    fields[5]
                        .parse::<f64>()
                        .expect("bundled usage percentage")
                        .to_bits()
                }),
                generation: usize::from(number(6)),
                stats: std::array::from_fn(|i| number(7 + i)),
                weight_hectograms: 0,
                damage_class: fields[13],
                effect: fields[14],
            }
        })
        .collect()
});

#[cfg(feature = "workflow-comparisons")]
static DATABASE_GENERATIONS: LazyLock<Vec<usize>> = LazyLock::new(|| {
    let mut generations: Vec<_> = DATABASE_ENTRIES
        .iter()
        .filter(|entry| entry.kind == 1 && entry.generation > 0)
        .map(|entry| entry.generation)
        .collect();
    generations.sort_unstable();
    generations.dedup();
    generations
});

fn find_entry(kind: usize, name: &str) -> Option<DatabaseEntry> {
    static BY_NAME: LazyLock<[std::collections::HashMap<String, usize>; 3]> = LazyLock::new(|| {
        let mut index: [_; 3] = std::array::from_fn(|_| std::collections::HashMap::new());
        for (row, entry) in DATABASE_ENTRIES.iter().enumerate() {
            let group = &mut index[entry.kind - 1];
            group.entry(entry.name.to_ascii_lowercase()).or_insert(row);
            if entry.sort_name != entry.name {
                group
                    .entry(entry.sort_name.to_ascii_lowercase())
                    .or_insert(row);
            }
        }
        index
    });
    let group = BY_NAME.get(kind.checked_sub(1)?)?;
    group
        .get(&name.to_ascii_lowercase())
        .map(|&row| DATABASE_ENTRIES[row])
}

#[compost]
fn entry_tooltip(
    entry: DatabaseEntry,
    content: compost_ui::RenderSlot,
    modifier: Option<Modifier>,
) {
    use compost_components::modifier::Brush;

    compost_compose_lib::hover_tooltip(
        move || {
            let scheme = compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .with(|theme| theme.color_scheme.clone());
            let shape = badges::rounded(12.0);
            let mut types = entry.affinity.split('/').filter(|kind| {
                entry.kind != 3
                    && badges::TYPES
                        .iter()
                        .any(|known| known.eq_ignore_ascii_case(kind))
            });
            let gradient = match (types.next(), types.next()) {
                (Some(first), Some(second)) => [
                    (0.0, badges::type_color(first).with_alpha(0.38)),
                    (1.0, badges::type_color(second).with_alpha(0.38)),
                ],
                (Some(first), None) => [
                    (0.0, badges::type_color(first).with_alpha(0.30)),
                    (1.0, scheme.surface),
                ],
                _ => [(0.0, scheme.surface), (1.0, scheme.surface)],
            };
            surface()
                .shape(shape)
                .style(scheme.surface.into())
                .content_color(scheme.on_surface)
                .elevation(Dp(8.0))
                .child(move || {
                    column()
                        .modifier(
                            Modifier::new()
                                .clip_shape(shape)
                                .background(Brush::linear_gradient(
                                    [0.0; 2],
                                    [f32::INFINITY; 2],
                                    gradient,
                                ))
                                .size_in(None, Some(Dp(320.0)), None, None)
                                .padding_all(Dp(12.0)),
                        )
                        .children(move || match entry.kind {
                            1 => {
                                pokemon_mini(entry);
                            }
                            2 => {
                                move_mini(entry).stats_optional(
                                    find_entry(2, entry.name).and_then(move_detail_fixture),
                                );
                            }
                            _ => {
                                ability_mini(entry);
                            }
                        });
                });
        },
        move || content.render(),
    )
    .delay(std::time::Duration::from_millis(350))
    .modifier_optional(modifier);
}

#[compost]
fn pokemon_mini(entry: DatabaseEntry) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut title = theme.typography.title_small;
    title.font_weight = 700;
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if entry.id != 0 {
                database_sprite(entry, Dp(64.0));
            }
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            column().children(move || {
                text(entry.name).style(title);
                if entry.id != 0 {
                    text(format!("#{}", entry.dex_number))
                        .style(theme.typography.body_small)
                        .color(theme.color_scheme.on_surface_variant);
                    spacer().modifier(Modifier::new().height(Dp(4.0)));
                    type_badges(entry.affinity);
                }
            });
        });
    if entry.id == 0 {
        return;
    }
    spacer().modifier(Modifier::new().height(Dp(8.0)));
    column().item_spacing(Dp(3.0)).children(move || {
        for (label, value) in ["HP", "Atk", "Def", "SpA", "SpD", "Spe"]
            .into_iter()
            .zip(entry.stats)
        {
            mini_stat_bar(label, value);
        }
    });
    spacer().modifier(Modifier::new().height(Dp(6.0)));
    for (label, types) in [
        "Weak ×4",
        "Weak ×2",
        "Resists ×½",
        "Resists ×¼",
        "Immune ×0",
    ]
    .into_iter()
    .zip(badges::defensive_matchups(entry.affinity))
    {
        if types.is_empty() {
            continue;
        }
        spacer().modifier(Modifier::new().height(Dp(4.0)));
        row()
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                text(label)
                    .style(
                        compost_ui::use_context::<MaterialTheme>()
                            .expect("Poké Material theme")
                            .with(|theme| theme.typography.label_small),
                    )
                    .color(
                        compost_ui::use_context::<MaterialTheme>()
                            .expect("Poké Material theme")
                            .with(|theme| theme.color_scheme.on_surface_variant),
                    )
                    .modifier(Modifier::new().width(Dp(66.0)));
                spacer().modifier(Modifier::new().width(Dp(6.0)));
                let types = types.clone();
                flow_row()
                    .item_spacing(Dp(3.0))
                    .line_spacing(Dp(3.0))
                    .children(move || {
                        for &kind in &types {
                            badges::type_icon(kind).size(Dp(18.0));
                        }
                    });
            });
    }
}

#[compost]
fn mini_stat_bar(#[prop(into)] label: String, value: u16) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let style = theme.typography.label_small;
    let mut bold = style;
    bold.font_weight = 700;
    let scheme = theme.color_scheme;
    let shape = badges::rounded(4.0);
    let color = poke_stat_color(value);
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(label.clone())
                .modifier(Modifier::new().width(Dp(30.0)))
                .text_align(TextAlign::End)
                .style(style)
                .color(scheme.on_surface_variant);
            spacer().modifier(Modifier::new().width(Dp(6.0)));
            text(value.to_string())
                .style(bold)
                .modifier(Modifier::new().width(Dp(24.0)))
                .text_align(TextAlign::Start);
            spacer().modifier(Modifier::new().width(Dp(6.0)));
            boxed()
                .alignment(Alignment::CenterStart)
                .modifier(
                    Modifier::new()
                        .size(Dp(150.0), Dp(7.0))
                        .clip_shape(shape)
                        .background(scheme.surface_variant),
                )
                .children(move || {
                    boxed().modifier(
                        Modifier::new()
                            .fill_max_width_fraction((f32::from(value) / 200.0).min(1.0))
                            .fill_max_height()
                            .clip_shape(shape)
                            .background(color),
                    );
                });
        });
}

#[compost]
fn move_mini(entry: DatabaseEntry, stats: Option<MoveDetailStats>) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut title = theme.typography.title_small;
    title.font_weight = 700;
    text(entry.name).style(title);
    let Some(stats) = stats else {
        return;
    };
    spacer().modifier(Modifier::new().height(Dp(6.0)));
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item_spacing(Dp(6.0))
        .children(move || {
            if !entry.affinity.is_empty() {
                badges::type_badge(entry.affinity);
            }
            badges::category_pill(entry.damage_class);
        });
    spacer().modifier(Modifier::new().height(Dp(8.0)));
    database_move_stats_row(stats, Dp(20.0), true);
    if let Some(range) = stats.range_label() {
        spacer().modifier(Modifier::new().height(Dp(6.0)));
        database_inline_stat("Range", range).compact(true);
    }
    let classifications = stats.classification_labels();
    if !classifications.is_empty() {
        spacer().modifier(Modifier::new().height(Dp(8.0)));
        flow_row()
            .item_spacing(Dp(5.0))
            .line_spacing(Dp(5.0))
            .children(move || {
                for label in &classifications {
                    database_classification_pill(*label);
                }
            });
    }
    if !entry.effect.is_empty() {
        spacer().modifier(Modifier::new().height(Dp(8.0)));
        text(entry.effect)
            .style(theme.typography.body_small)
            .color(theme.color_scheme.on_surface_variant);
    }
}

#[compost]
fn ability_mini(entry: DatabaseEntry) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut title = theme.typography.title_small;
    title.font_weight = 700;
    text(entry.name).style(title);
    if !entry.effect.is_empty() {
        spacer().modifier(Modifier::new().height(Dp(6.0)));
        text(entry.effect)
            .style(theme.typography.body_small)
            .color(theme.color_scheme.on_surface_variant);
    }
}

fn entry_click(
    entry: DatabaseEntry,
    navigate: Option<compost_ui::CallbackWith<DatabaseEntry>>,
    interaction: State<InteractionState>,
    ripple: State<RippleState>,
    indication_color: Color,
) -> Modifier {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    if let Some(navigate) = navigate {
        Modifier::new()
            .clickable(material_click_args(
                compost_ui::Callback::new(move || navigate.call(entry)),
                interaction,
                ripple,
            ))
            .ripple_indication(interaction, ripple, indication_color)
            .hover_cursor_icon(CursorIcon::Pointer)
    } else {
        Modifier::new()
    }
}

fn material_click_args(
    on_click: compost_ui::Callback,
    interaction: State<InteractionState>,
    ripple: State<RippleState>,
) -> ClickableArgs {
    ClickableArgs {
        on_click,
        interaction_state: Some(interaction),
        on_press: Some(compost_ui::CallbackWith::new(
            move |event: PointerEventContext| {
                ripple.with_mut(|state| {
                    state.start_animation_with_spec(
                        event.normalized_pos,
                        event.size,
                        RippleSpec::default(),
                        event.timestamp,
                    )
                });
            },
        )),
        on_release: Some(compost_ui::CallbackWith::new(move |_| {
            ripple.with_mut(RippleState::release)
        })),
        ..Default::default()
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct PokeDatabaseState {
    history: State<Vec<DatabaseEntry>>,
    table_scroll: State<ScrollableController>,
    list_scroll: State<ScrollableController>,
    table_list: State<LazyListController>,
    result_list: State<LazyListController>,
    detail_scroll: State<ScrollableController>,
    filter: State<String>,
    search_value: State<compost_components::md3::text_input::TextInputValue>,
    search_controller: State<compost_components::md3::text_input::TextInputController>,
    focus: compost_ui::FocusRequester,
    order: State<(usize, bool)>,
    shown_table_order: State<Option<(usize, bool)>>,
    category: State<usize>,
    generation: State<compost_compose_lib::FilterSelection>,
    regulation: State<compost_compose_lib::FilterSelection>,
}

#[cfg(feature = "workflow-comparisons")]
impl PokeDatabaseState {
    fn current(self) -> Option<DatabaseEntry> {
        self.history.with(|history| history.last().copied())
    }

    fn select(self, entry: Option<DatabaseEntry>) {
        self.history.with_mut(|history| {
            history.clear();
            history.extend(entry);
        });
        self.focus.request_focus();
    }

    fn navigate_to(self, entry: DatabaseEntry) {
        let previous = self.current();
        if !previous.is_some_and(|current| {
            current.kind == entry.kind && current.name.eq_ignore_ascii_case(entry.name)
        }) {
            self.history.with_mut(|history| history.push(entry));
        }
        self.focus.request_focus();
    }

    fn stamp_for(self, entry: DatabaseEntry) -> Option<&'static str> {
        if entry.kind != 1 {
            return None;
        }
        let filters = self.regulation.get();
        let legal_regulations = FORMATS.iter().enumerate().filter(|(_, (label, pokemon))| {
            label.starts_with("M-") && entry.allowed_in_format(label, pokemon)
        });
        if let Some(selected) = legal_regulations
            .clone()
            .filter(|(index, _)| filters.included().contains(index))
            .map(|(_, (label, _))| *label)
            .max()
        {
            return Some(selected);
        }
        legal_regulations.map(|(_, (label, _))| *label).max()
    }
}

#[cfg(feature = "workflow-comparisons")]
fn database_results(
    query: &str,
    category: usize,
    show_table: bool,
    generation: &compost_compose_lib::FilterSelection,
    regulation: &compost_compose_lib::FilterSelection,
    format_pool: &[std::collections::HashSet<&'static str>; 2],
) -> std::rc::Rc<[DatabaseEntry]> {
    let (mut terms, mut free_text) = poke_search::partition_query(query);
    if matches!(category, 2 | 3)
        && !free_text.is_empty()
        && !terms.iter().any(|term| term.starts_with("by:"))
        && poke_search::pokemon_by_query_name(&free_text).is_some()
    {
        terms.push(format!("by:{free_text}"));
        free_text.clear();
    }
    let learners = poke_search::ResolvedLearners::new(&terms);
    let filtered = DATABASE_ENTRIES.iter().copied().filter(|entry| {
        if !show_table && !entry.in_search_index {
            return false;
        }
        if category != 0 && entry.kind != category {
            return false;
        }
        poke_search::entry_matches_terms(*entry, &terms, category, &learners)
            && match entry.kind {
                1 => pokemon_passes_dropdown(*entry, generation, regulation),
                2 => format_pool[0].is_empty() || format_pool[0].contains(entry.name),
                3 => format_pool[1].is_empty() || format_pool[1].contains(entry.name),
                _ => false,
            }
    });
    if free_text.is_empty() {
        let mut results: Vec<_> = filtered.collect();
        results.sort_by_key(|entry| (entry.kind, entry.sort_name));
        return results.into();
    }
    let mut results: Vec<_> = filtered
        .filter_map(|entry| {
            let affinity = if entry.kind == 3 { "" } else { entry.affinity };
            let keys = std::iter::once(entry.name)
                .chain(affinity.split('/').filter(|kind| !kind.is_empty()));
            keys.filter_map(|key| compost_compose_lib::fuzzy_score(&free_text, key))
                .max()
                .map(|score| (entry, score, entry.name.to_lowercase()))
        })
        .collect();
    results.sort_by(
        |(left, left_score, left_name), (right, right_score, right_name)| {
            left.kind
                .cmp(&right.kind)
                .then_with(|| right_score.cmp(left_score))
                .then_with(|| left_name.cmp(right_name))
        },
    );
    results.into_iter().map(|(entry, _, _)| entry).collect()
}

#[cfg(feature = "workflow-comparisons")]
fn pokemon_passes_dropdown(
    entry: DatabaseEntry,
    generation: &compost_compose_lib::FilterSelection,
    regulation: &compost_compose_lib::FilterSelection,
) -> bool {
    let generation_allowed = match DATABASE_GENERATIONS.binary_search(&entry.generation) {
        Ok(index) => generation.matches(index),
        Err(_) => generation.included().is_empty() && generation.excluded().is_empty(),
    };
    generation_allowed && pokemon_passes_regulation(entry, regulation)
}

#[cfg(feature = "workflow-comparisons")]
fn pokemon_passes_regulation(
    entry: DatabaseEntry,
    regulation: &compost_compose_lib::FilterSelection,
) -> bool {
    let in_format = |index: &usize| {
        FORMATS
            .get(*index)
            .is_some_and(|(label, ids)| entry.allowed_in_format(label, ids))
    };
    (regulation.included().is_empty() || regulation.included().iter().any(in_format))
        && !regulation.excluded().iter().any(in_format)
}

#[cfg(feature = "workflow-comparisons")]
fn database_format_pool(
    regulation: &compost_compose_lib::FilterSelection,
) -> [std::collections::HashSet<&'static str>; 2] {
    let mut pool = std::array::from_fn(|_| std::collections::HashSet::new());
    if regulation.included().is_empty() && regulation.excluded().is_empty() {
        return pool;
    }
    for &entry in DATABASE_ENTRIES.iter().filter(|entry| entry.kind == 1) {
        if pokemon_passes_regulation(entry, regulation) {
            for (kind, names) in pool.iter_mut().enumerate() {
                names.extend(indexed_pokemon_relations(entry, kind + 2).iter().copied());
            }
        }
    }
    pool
}

#[cfg(feature = "workflow-comparisons")]
fn sorted_database_table(
    filtered: std::rc::Rc<[DatabaseEntry]>,
    (column, ascending): (usize, bool),
) -> std::rc::Rc<[DatabaseEntry]> {
    if (column, ascending) == (1, true) && filtered.is_sorted_by_key(|entry| entry.sort_name) {
        return filtered;
    }
    let first_type_order = |entry: &DatabaseEntry| {
        let first = entry.affinity.split('/').next().unwrap_or_default();
        badges::TYPES
            .iter()
            .position(|&kind| kind == first)
            .unwrap_or(usize::MAX)
    };
    let mut results = filtered.to_vec();
    results.sort_by(|left, right| match column {
        1 => left.sort_name.cmp(right.sort_name),
        2 => first_type_order(left)
            .cmp(&first_type_order(right))
            .then_with(|| left.sort_name.cmp(right.sort_name)),
        3 => left
            .usage_pct()
            .unwrap_or(-1.0)
            .total_cmp(&right.usage_pct().unwrap_or(-1.0)),
        4..=9 => left.stats[column - 4].cmp(&right.stats[column - 4]),
        10 => left.total().cmp(&right.total()),
        _ => left.dex_number.cmp(&right.dex_number),
    });
    if !ascending {
        results.reverse();
    }
    results.into()
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy)]
struct DatabaseKeyboard {
    database: PokeDatabaseState,
    pending_search_focus: State<bool>,
}

#[cfg(feature = "workflow-comparisons")]
impl compost_ui::modifier::KeyboardInputModifierNode for DatabaseKeyboard {
    fn on_keyboard_input(&self, input: compost_ui::KeyboardInput<'_>) {
        use compost_ui::winit::keyboard::{Key, NamedKey};

        let database = self.database;
        if database
            .search_controller
            .with(|editor| editor.is_focused())
        {
            return;
        }
        input.keyboard_events.retain(|event| {
            if !event.state.is_pressed() {
                return true;
            }
            if event.logical_key == Key::Named(NamedKey::Escape) && database.current().is_some() {
                database.select(None);
                return false;
            }
            if let Key::Named(
                key @ (NamedKey::PageDown | NamedKey::PageUp | NamedKey::Home | NamedKey::End),
            ) = event.logical_key
            {
                let detail = database.current().is_some();
                if !detail && matches!(key, NamedKey::Home | NamedKey::End) {
                    let list = if database.category.get() == 1 {
                        database.table_list
                    } else {
                        database.result_list
                    };
                    list.with_mut(|list| {
                        let index = if key == NamedKey::End {
                            list.item_count().saturating_sub(1)
                        } else {
                            0
                        };
                        list.animate_scroll_to_item(index, Dp::ZERO);
                    });
                    return false;
                }
                let viewport = if detail {
                    database.detail_scroll
                } else if database.category.get() == 1 {
                    database.table_scroll
                } else {
                    database.list_scroll
                };
                viewport.with_mut(|scroll| {
                    let position = scroll.child_position();
                    let measured = scroll.visible_size().height.to_f32();
                    let page = if detail {
                        if measured > 0.0 { measured } else { 500.0 }
                    } else {
                        measured.max(200.0)
                    } * 0.9;
                    let y = match key {
                        NamedKey::PageDown => position.y - page,
                        NamedKey::PageUp => position.y + page,
                        NamedKey::Home => 0.0,
                        NamedKey::End => -scroll.scroll_extent().height.to_f32(),
                        _ => unreachable!(),
                    };
                    scroll.animate_scroll_to(compost_ui::PxPosition::from_f32_xy(position.x, y));
                });
                return false;
            }
            let Some(ch) = event
                .text
                .as_deref()
                .and_then(|text| text.chars().next())
                .filter(|ch| ch.is_alphanumeric())
            else {
                return true;
            };
            let query = ch.to_string();
            database
                .search_value
                .set(compost_components::md3::text_input::TextInputValue {
                    text: query.clone(),
                    anchor: query.len(),
                    caret: query.len(),
                    composition: None,
                });
            database.filter.set(query);
            self.pending_search_focus.set(true);
            compost_ui::focus::defer_keyboard_until_layout();
            false
        });
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_database(
    show_number: State<bool>,
    database: PokeDatabaseState,
    index_status: Option<PokeIndexStatus>,
) {
    use compost_ui::modifier::{FocusModifierExt as _, ModifierCapabilityExt as _};

    let applied_filter = remember(|| database.filter.get());
    let pending_search_focus = remember(|| false);
    let focus_search = pending_search_focus.get();
    compost_ui::launch(focus_search, async move {
        if focus_search {
            database
                .search_controller
                .with(|editor| editor.request_focus());
            pending_search_focus.set(false);
        }
    });
    compost_ui::launch_once(async move {
        let query = database.filter.get();
        let length = query.len();
        database
            .search_value
            .set(compost_components::md3::text_input::TextInputValue {
                text: query,
                anchor: 0,
                caret: length,
                composition: None,
            });
        database.focus.request_focus();
    });
    let typed = database.filter.get();
    compost_ui::launch(typed.clone(), async move {
        compost_ui::time::delay(std::time::Duration::from_millis(200)).await;
        applied_filter.set_if_changed(typed);
    });
    column()
        .modifier(
            Modifier::new()
                .fill_max_size()
                .padding(compost_ui::Insets::new(
                    Dp(12.0),
                    Dp(12.0),
                    Dp::ZERO,
                    Dp::ZERO,
                ))
                .push_keyboard_preview_input(DatabaseKeyboard {
                    database,
                    pending_search_focus,
                })
                .focus_requester(database.focus)
                .focusable(),
        )
        .children(move || {
            let end_gutter = compost_ui::Insets::new(Dp::ZERO, Dp::ZERO, Dp(12.0), Dp::ZERO);
            poke_search::database_search_field(database.search_value, database.filter)
                .modifier(Modifier::new().fill_max_width().padding(end_gutter))
                .controller(database.search_controller);
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            database_filters_row(database, Modifier::new().padding(end_gutter));
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            boxed()
                .modifier(Modifier::new().fill_max_size())
                .children(move || {
                    if matches!(
                        index_status,
                        Some(PokeIndexStatus::Loading | PokeIndexStatus::Idle)
                    ) {
                        database_loading_box("Loading data…");
                    } else {
                        let query = applied_filter.get();
                        let category = database.category.get();
                        let generation = database.generation.get();
                        let regulation = database.regulation.get();
                        let show_table = category == 1 && database.current().is_none();
                        let format_pool = compost_ui::remember_with_key(
                            (regulation.included(), regulation.excluded()),
                            || database_format_pool(&regulation),
                        );
                        let results = compost_ui::remember_with_key(
                            (
                                &query,
                                category,
                                show_table,
                                generation.included(),
                                generation.excluded(),
                                regulation.included(),
                                regulation.excluded(),
                            ),
                            || {
                                format_pool.with(|pool| {
                                    database_results(
                                        &query,
                                        category,
                                        show_table,
                                        &generation,
                                        &regulation,
                                        pool,
                                    )
                                })
                            },
                        );
                        if show_table {
                            let order = database.order.get();
                            let rows = compost_ui::remember_with_key((results, order), || {
                                sorted_database_table(results.get(), order)
                            });
                            database_pokemon_table(rows.get(), database, show_number.get());
                        } else {
                            database_split(results.get(), database, show_number.get());
                        }
                    }
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_pokemon_table(
    results: std::rc::Rc<[DatabaseEntry]>,
    database: PokeDatabaseState,
    show_number: bool,
) {
    let order = database.order.get();
    compost_ui::launch(order, async move {
        if database
            .shown_table_order
            .get()
            .is_some_and(|shown| shown != order)
        {
            database
                .table_list
                .with_mut(|list| list.scroll_to_item(0, Dp::ZERO));
        }
        database.shown_table_order.set_if_changed(Some(order));
    });
    let rows = compost_ui::remember_with_key(results.clone(), || {
        keyed_database_rows(&results, |entry| entry.name.to_owned())
    })
    .get();
    column()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            let theme = compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .get();
            text(format!("{} Pokémon", rows.len()))
                .style(theme.typography.label_medium)
                .color(theme.color_scheme.on_surface_variant)
                .modifier(Modifier::new().padding(compost_ui::Insets::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp(4.0),
                )));
            database_table_header(database, show_number);
            horizontal_divider().color(theme.color_scheme.outline_variant.with_alpha(0.4));
            let rows = rows.clone();
            boxed()
                .modifier(Modifier::new().fill_max_size())
                .alignment(Alignment::CenterEnd)
                .children(move || {
                    let items = rows.clone();
                    let keys = rows.clone();
                    lazy_column()
                        .modifier(compost_compose_lib::middle_click_auto_scroll(
                            Modifier::new()
                                .fill_max_size()
                                .padding(compost_ui::Insets::new(
                                    Dp::ZERO,
                                    Dp::ZERO,
                                    Dp(12.0),
                                    Dp::ZERO,
                                )),
                            database.table_scroll,
                        ))
                        .scrollbar_behavior(
                            compost_components::md3::scrollable::ScrollBarBehavior::Hidden,
                        )
                        .viewport_controller(database.table_scroll)
                        .controller(database.table_list)
                        .estimated_item_size(Dp(41.0))
                        .items_with_key_shared(
                            items.len(),
                            move |i| keys[i].0.clone(),
                            move |i: usize| {
                                let entry = items[i].1;
                                column().children(move || {
                                    entry_tooltip(entry, move || {
                                        database_entry(entry, show_number)
                                            .on_open(move || database.select(Some(entry)));
                                    });
                                    horizontal_divider().color(
                                        compost_ui::use_context::<MaterialTheme>()
                                            .expect("Poké Material theme")
                                            .with(|theme| theme.color_scheme.outline_variant)
                                            .with_alpha(0.2),
                                    );
                                });
                            },
                        );
                    database_scrollbar(database.table_scroll);
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_table_header(database: PokeDatabaseState, show_number: bool) {
    let (column_index, ascending) = database.order.get();
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding(compost_ui::Insets::new(Dp(8.0), Dp(8.0), Dp(20.0), Dp(8.0))),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            for (index, (label, weight)) in DATABASE_COLUMNS.into_iter().enumerate() {
                if index == 0 && !show_number {
                    continue;
                }
                database_header_cell(
                    label,
                    weight,
                    column_index == index,
                    ascending,
                    index != 1 && index != 2,
                    move || {
                        let (current, ascending) = database.order.get();
                        let next = match index {
                            0 => true,
                            _ if current == index => !ascending,
                            _ => index <= 2,
                        };
                        database.order.set_if_changed((index, next));
                    },
                );
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_filters_row(database: PokeDatabaseState, modifier: Modifier) {
    let PokeDatabaseState {
        category,
        generation,
        regulation,
        ..
    } = database;
    let selected = category.get();
    const ROMAN_GENERATIONS: [&str; 9] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    row()
        .modifier(modifier.fill_max_width())
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let options = ["All", "Pokémon", "Move", "Ability"]
                .map(compost_compose_lib::SelectOption::new)
                .to_vec();
            compost_compose_lib::multi_select(options, selected, move |index| {
                if category.get() == index {
                    database.history.with_mut(Vec::clear);
                }
                category.set_if_changed(index);
            })
            .accent(
                compost_ui::use_context::<MaterialTheme>()
                    .expect("Poké Material theme")
                    .with(|theme| theme.color_scheme.primary),
            );
            let generations: Vec<_> = DATABASE_GENERATIONS
                .iter()
                .map(|&generation| {
                    ROMAN_GENERATIONS
                        .get(generation - 1)
                        .map_or_else(|| generation.to_string(), |roman| (*roman).to_owned())
                })
                .collect();
            compost_compose_lib::multi_select_dropdown(
                generations
                    .iter()
                    .map(|roman| format!("Gen {roman}"))
                    .collect(),
                generation,
            )
            .short_labels(generations)
            .all_label("All gens".to_owned())
            .allow_exclusion(true)
            .enabled(selected <= 1)
            .modifier(Modifier::new().weight(1.0));
            let formats: Vec<_> = FORMATS
                .iter()
                .map(|(label, _)| (*label).to_owned())
                .collect();
            if !formats.is_empty() {
                compost_compose_lib::multi_select_dropdown(formats, regulation)
                    .all_label("All formats".to_owned())
                    .allow_exclusion(true)
                    .modifier(Modifier::new().weight(1.0));
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_header_cell(
    #[prop(into)] label: String,
    weight: f32,
    active: bool,
    ascending: bool,
    center: bool,
    on_sort: compost_ui::Callback,
) {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let ink = if active {
        theme.color_scheme.primary
    } else {
        theme.color_scheme.on_surface
    };
    let mut style = theme.typography.label_medium;
    style.font_weight = if active { 700 } else { 600 };
    row()
        .modifier(
            Modifier::new()
                .weight(weight)
                .clickable(material_click_args(on_sort, interaction, ripple))
                .ripple_indication(interaction, ripple, theme.color_scheme.on_surface)
                .hover_cursor_icon(CursorIcon::Pointer),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .main_axis_alignment(if center {
            MainAxisAlignment::Center
        } else {
            MainAxisAlignment::Start
        })
        .children(move || {
            text(label.clone()).style(style).color(ink).max_lines(1);
            if active {
                icon().size(Dp(16.0)).tint(ink).painter(if ascending {
                    filled::ARROW_DROP_UP_SVG
                } else {
                    filled::ARROW_DROP_DOWN_SVG
                });
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_entry(entry: DatabaseEntry, show_number: bool, on_open: Option<compost_ui::Callback>) {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let mut frame = Modifier::new().fill_max_width();
    if let Some(on_open) = on_open {
        frame = frame
            .clickable(material_click_args(on_open, interaction, ripple))
            .ripple_indication(
                interaction,
                ripple,
                compost_ui::use_context::<MaterialTheme>()
                    .expect("Poké Material theme")
                    .with(|theme| theme.color_scheme.on_surface),
            )
            .hover_cursor_icon(CursorIcon::Pointer);
    }
    row()
        .modifier(frame.padding_symmetric(Dp(8.0), Dp(6.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let values = [
                entry.dex_number.to_string(),
                entry.name.into(),
                entry.affinity.into(),
                entry
                    .usage_pct()
                    .map_or_else(|| "—".into(), |pct| format!("{pct:.1}%")),
                entry.stats[0].to_string(),
                entry.stats[1].to_string(),
                entry.stats[2].to_string(),
                entry.stats[3].to_string(),
                entry.stats[4].to_string(),
                entry.stats[5].to_string(),
                entry.total().to_string(),
            ];
            for (index, (value, (_, weight))) in
                values.into_iter().zip(DATABASE_COLUMNS).enumerate()
            {
                if index == 0 && !show_number {
                    continue;
                }
                if index == 1 {
                    row()
                        .modifier(Modifier::new().weight(weight))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .item_spacing(Dp(6.0))
                        .children(move || {
                            database_sprite(entry, Dp(28.0));
                            text(value.clone())
                                .style(
                                    compost_ui::use_context::<MaterialTheme>()
                                        .expect("Poké Material theme")
                                        .with(|theme| theme.typography.body_medium),
                                )
                                .max_lines(1)
                                .overflow(TextOverflow::Ellipsis);
                        });
                } else if index == 2 {
                    row()
                        .modifier(Modifier::new().weight(weight))
                        .children(move || {
                            type_icon_group(value.clone()).size(Dp(20.0));
                        });
                } else {
                    let theme = compost_ui::use_context::<MaterialTheme>()
                        .expect("Poké Material theme")
                        .get();
                    let mut style = theme.typography.body_small;
                    if index == 10 {
                        style.font_weight = 600;
                    }
                    let cell = text(value)
                        .modifier(Modifier::new().weight(weight))
                        .text_align(TextAlign::Center)
                        .style(style)
                        .max_lines(1);
                    if index == 0 || (index == 3 && entry.usage_pct().is_none()) {
                        cell.color(theme.color_scheme.on_surface_variant);
                    } else if index == 3 {
                        cell.color(theme.color_scheme.on_surface);
                    }
                }
            }
        });
}

#[compost]
fn database_sprite(entry: DatabaseEntry, size: Dp, art: Option<bool>) {
    let bitmap = if art.unwrap_or(false) {
        images::artwork(entry.dex_number)
    } else {
        images::cdn_sprite(entry.dex_number)
    };
    poke_fixture_sprite(size)
        .champion_optional(images::champion_sprite(entry.name))
        .bitmap_optional(bitmap)
        .fallback_optional(images::artwork(u32::from(entry.id)))
        .content_description(entry.name);
}

#[compost]
fn poke_fixture_sprite(
    size: Dp,
    bitmap: Option<images::PokeSpriteBitmap>,
    champion: Option<images::PokeSpriteBitmap>,
    fallback: Option<images::PokeSpriteBitmap>,
    content_description: Option<&'static str>,
) {
    boxed()
        .modifier(Modifier::new().size(size, size))
        .alignment(Alignment::Center)
        .children(move || {
            if let Some(bitmap) = champion
                .and_then(sprite::load)
                .or_else(|| bitmap.and_then(sprite::load))
                .or_else(|| fallback.and_then(sprite::load))
            {
                let (painter, fill) = bitmap;
                let mut modifier = if fill {
                    Modifier::new().fill_max_size()
                } else {
                    Modifier::new()
                };
                if let Some(description) = content_description {
                    modifier = modifier.semantics(compost_foundation::modifier::SemanticsArgs {
                        role: Some(compost_ui::accesskit::Role::Image),
                        label: Some(description.into()),
                        ..Default::default()
                    });
                }
                let picture = image().painter(painter).modifier(modifier);
                if fill {
                    picture.filter_quality(compost_components::image::FilterQuality::Medium);
                }
            } else {
                spacer().modifier(
                    Modifier::new()
                        .fill_max_size_fraction(0.6)
                        .background_with_shape(
                            compost_ui::use_context::<MaterialTheme>()
                                .expect("Poké Material theme")
                                .with(|theme| theme.color_scheme.on_surface)
                                .with_alpha(0.10),
                            compost_foundation::shape_def::Shape::Ellipse,
                        ),
                );
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_result_row(entry: DatabaseEntry, database: PokeDatabaseState, compact: bool) {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    entry_tooltip(entry, move || {
        let theme = compost_ui::use_context::<MaterialTheme>()
            .expect("Poké Material theme")
            .get();
        let scheme = theme.color_scheme;
        let interaction = remember(InteractionState::new);
        let ripple = remember(RippleState::new);
        let mut frame = Modifier::new()
            .fill_max_width()
            .padding_symmetric(Dp(4.0), Dp(2.0))
            .clip_shape(badges::rounded(10.0));
        if database.current() == Some(entry) {
            frame = frame.background(scheme.secondary_container);
        }
        let frame = frame
            .clickable(material_click_args(
                compost_ui::Callback::new(move || database.select(Some(entry))),
                interaction,
                ripple,
            ))
            .ripple_indication(interaction, ripple, scheme.on_surface)
            .hover_cursor_icon(CursorIcon::Pointer)
            .padding_all(Dp(8.0));
        row()
            .modifier(frame)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .item_spacing(Dp(8.0))
            .children(move || match entry.kind {
                1 => {
                    database_sprite(entry, Dp(36.0));
                    text(entry.name)
                        .style(theme.typography.body_large)
                        .max_lines(1)
                        .overflow(TextOverflow::Ellipsis)
                        .modifier(Modifier::new().weight(1.0));
                    if compact {
                        type_icon_group(entry.affinity).size(Dp(24.0));
                    } else {
                        affinity_badge(entry.affinity);
                    }
                }
                2 => {
                    move_pill(entry.name, entry.affinity, entry.damage_class)
                        .stretch(true)
                        .height(Dp(30.0))
                        .modifier(Modifier::new().weight(1.0));
                }
                _ => {
                    text(entry.name)
                        .style(theme.typography.body_large)
                        .max_lines(1)
                        .overflow(TextOverflow::Ellipsis)
                        .modifier(Modifier::new().weight(1.0));
                    text("Ability")
                        .style(theme.typography.label_small)
                        .color(srgb(0x80, 0x86, 0x9b));
                }
            });
    });
}

#[compost]
fn database_scrollbar(controller: State<ScrollableController>) {
    compost_components::md3::scrollable::scrollbar_v()
        .modifier(
            Modifier::new()
                .align(Alignment::CenterEnd)
                .fill_max_height(),
        )
        .controller(controller)
        .thickness(Dp(8.0))
        .thumb_color(Color::BLACK.with_alpha(0.12))
        .thumb_hover_color(Color::BLACK.with_alpha(0.50));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_split(
    entries: std::rc::Rc<[DatabaseEntry]>,
    database: PokeDatabaseState,
    show_number: bool,
) {
    row()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            let entries = entries.clone();
            boxed()
                .modifier(Modifier::new().weight(0.28).fill_max_height())
                .children(move || {
                    database_result_list(entries.clone(), database);
                });
            spacer().modifier(Modifier::new().width(Dp(12.0)));
            boxed()
                .modifier(Modifier::new().weight(0.72).fill_max_height())
                .children(move || {
                    database_detail_right_pane(database, show_number);
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_result_list(entries: std::rc::Rc<[DatabaseEntry]>, database: PokeDatabaseState) {
    let list_scroll = database.list_scroll;
    let count = entries.len();
    let rows = compost_ui::remember_with_key(entries.clone(), || {
        keyed_database_rows(&entries, |entry| format!("{}:{}", entry.kind, entry.name))
    })
    .get();
    column()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            let theme = compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .get();
            let suffix = if count == 1 { "" } else { "s" };
            text(format!("{count} result{suffix}"))
                .style(theme.typography.label_medium)
                .color(theme.color_scheme.on_surface_variant)
                .modifier(Modifier::new().padding(compost_ui::Insets::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp(4.0),
                )));
            let items = rows.clone();
            compost_components::boxed::box_with_constraints(
                move |constraints: compost_ui::Constraint| {
                    let compact = constraints
                        .width
                        .resolve_max()
                        .is_some_and(|width| Dp::from(width) < Dp(300.0));
                    let items = items.clone();
                    let keys = items.clone();
                    lazy_column()
                        .modifier(compost_compose_lib::middle_click_auto_scroll(
                            Modifier::new()
                                .fill_max_size()
                                .padding(compost_ui::Insets::new(
                                    Dp::ZERO,
                                    Dp::ZERO,
                                    Dp(12.0),
                                    Dp::ZERO,
                                )),
                            list_scroll,
                        ))
                        .scrollbar_behavior(
                            compost_components::md3::scrollable::ScrollBarBehavior::Hidden,
                        )
                        .viewport_controller(list_scroll)
                        .controller(database.result_list)
                        .estimated_item_size(Dp(57.0))
                        .items_with_key_shared(
                            items.len(),
                            move |i| keys[i].0.clone(),
                            move |i: usize| {
                                let entry = items[i].1;
                                column().children(move || {
                                    database_result_row(entry, database, compact);
                                    horizontal_divider().color(
                                        compost_ui::use_context::<MaterialTheme>()
                                            .expect("Poké Material theme")
                                            .with(|theme| theme.color_scheme.outline_variant)
                                            .with_alpha(0.3),
                                    );
                                });
                            },
                        );
                    database_scrollbar(list_scroll);
                },
            )
            .modifier(Modifier::new().fill_max_size());
        });
}

#[cfg(feature = "workflow-comparisons")]
fn keyed_database_rows(
    entries: &[DatabaseEntry],
    key_of: impl Fn(DatabaseEntry) -> String,
) -> std::rc::Rc<[(String, DatabaseEntry)]> {
    let mut used = std::collections::HashSet::with_capacity(entries.len());
    entries
        .iter()
        .copied()
        .map(|entry| {
            let base = key_of(entry);
            let mut key = base.clone();
            let mut occurrence = 1;
            while !used.insert(key.clone()) {
                occurrence += 1;
                key = format!("{base}#{occurrence}");
            }
            (key, entry)
        })
        .collect()
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_detail_right_pane(database: PokeDatabaseState, show_number: bool) {
    if let Some(entry) = database.current() {
        boxed()
            .modifier(Modifier::new().fill_max_size())
            .children(move || {
                database_detail_content(entry, database, show_number);
            });
    } else {
        boxed()
            .modifier(Modifier::new().fill_max_size())
            .alignment(Alignment::Center)
            .children(|| {
                text("Select an entry to see details.").color(
                    compost_ui::use_context::<MaterialTheme>()
                        .expect("Poké Material theme")
                        .with(|theme| theme.color_scheme.on_surface_variant),
                );
            });
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
enum DatabaseDetailState {
    Loading,
    Loaded(DatabaseEntry),
    Failed(&'static str),
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_detail_content(entry: DatabaseEntry, database: PokeDatabaseState, show_number: bool) {
    let key = (entry.kind, entry.name);
    let detail = compost_ui::remember_with_key(key, || DatabaseDetailState::Loading);
    compost_ui::launch(key, async move {
        database
            .detail_scroll
            .with_mut(|scroll| scroll.set_scroll_position(compost_ui::PxPosition::ZERO));
        detail.set(match find_entry(entry.kind, entry.name) {
            Some(entry) => DatabaseDetailState::Loaded(entry),
            None => DatabaseDetailState::Failed("Entry is unavailable."),
        });
    });
    let stamp = database.stamp_for(entry);
    boxed()
        .modifier(Modifier::new().fill_max_size().clip_to_bounds())
        .children(move || {
            if let Some(label) = stamp {
                regulation_stamp(label.to_ascii_lowercase()).modifier(
                    Modifier::new()
                        .align(Alignment::TopEnd)
                        .offset(Dp(70.0), Dp(-30.0))
                        .size(Dp(360.0), Dp(360.0))
                        .alpha(0.09),
                );
            }
            column()
                .modifier(compost_compose_lib::middle_click_auto_scroll(
                    Modifier::new()
                        .fill_max_size()
                        .vertical_scroll(database.detail_scroll)
                        .padding(compost_ui::Insets::new(
                            Dp::ZERO,
                            Dp::ZERO,
                            Dp(12.0),
                            Dp::ZERO,
                        )),
                    database.detail_scroll,
                ))
                .children(move || match detail.get() {
                    DatabaseDetailState::Loading => {
                        database_loading_box("Loading…");
                    }
                    DatabaseDetailState::Failed(message) => {
                        text(format!("Failed to load: {message}")).color(
                            compost_ui::use_context::<MaterialTheme>()
                                .expect("Poké Material theme")
                                .with(|theme| theme.color_scheme.error),
                        );
                    }
                    DatabaseDetailState::Loaded(loaded) => {
                        compost_ui::key(key, || {
                            database_detail(loaded, database, show_number)
                                .pokemon_optional(pokemon_detail_fixture(loaded))
                                .referenced_pokemon_optional(referenced_pokemon_fixture(loaded))
                                .move_stats_optional(move_detail_fixture(loaded));
                        });
                    }
                });
            database_scrollbar(database.detail_scroll);
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_loading_box(#[prop(into)] label: String) {
    row()
        .modifier(Modifier::new().padding_all(Dp(8.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            compost_components::md3::progress::circular_progress_indicator()
                .diameter(Dp(16.0))
                .stroke_width(Dp(2.0));
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            text(label.clone()).style(
                compost_ui::use_context::<MaterialTheme>()
                    .expect("Poké Material theme")
                    .with(|theme| theme.typography.body_small),
            );
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn regulation_stamp(label: String, modifier: Option<Modifier>, ink: Option<Color>) {
    use compost_components::canvas::{DrawScope, TextMeasurer, canvas};
    use compost_foundation::modifier::SemanticsArgs;

    let artwork = include_bytes!("../assets/halp/stamp/regulation-stamp.png").as_slice();
    let description = format!("Legal in Regulation {label}");
    let label = label.to_uppercase();
    let ink = ink.unwrap_or(Color::WHITE);
    let measurer = remember(TextMeasurer::default);
    compost_ui::geometry::rotated_box(-9.0)
        .modifier(modifier.unwrap_or_default())
        .child(move || {
            image()
                .painter(artwork)
                .modifier(Modifier::new().fill_max_size().semantics(SemanticsArgs {
                    role: Some(compost_ui::accesskit::Role::Image),
                    label: Some(description.clone()),
                    ..Default::default()
                }));
            let label = label.clone();
            canvas(move |scope: DrawScope| {
                let probe = measurer
                    .with(|measurer| measurer.measure(&label, Dp(100.0), 900))
                    .metrics();
                let by_width = 0.72 * scope.width / probe.size[0] as f32;
                let by_height = 0.95 * scope.height / probe.size[1] as f32;
                let size = Dp(100.0 * f64::from(by_width.min(by_height)));
                let text = measurer.with(|measurer| measurer.measure(&label, size, 900));
                let metrics = text.metrics();
                let center = [scope.width * 0.5, scope.height * 0.543];
                scope.scaled(1.0, 1.5, center).draw_text(
                    &text,
                    [
                        center[0] - metrics.size[0] as f32 * 0.5,
                        center[1] + size.to_pixels_f32() * 0.35 - metrics.first_baseline,
                    ],
                    ink,
                );
            })
            .modifier(Modifier::new().fill_max_size());
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn affinity_badge(#[prop(into)] affinity: String) {
    type_badges(affinity);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn detail_section_title(#[prop(into)] label: String) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut style = theme.typography.title_medium;
    style.font_weight = 600;
    text(label)
        .style(style)
        .color(theme.color_scheme.primary)
        .modifier(Modifier::new().padding(compost_ui::Insets::new(
            Dp::ZERO,
            Dp(14.0),
            Dp::ZERO,
            Dp(6.0),
        )));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn usage_percent(percent: f64) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    text(format!("{:.0}%", percent.round()))
        .style(theme.typography.label_small)
        .color(theme.color_scheme.on_surface_variant);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_usage_headline(
    percent: f64,
    #[prop(into)] format: String,
    #[prop(into)] month: String,
) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut style = theme.typography.label_medium;
    style.font_weight = 600;
    let usage = if percent > 0.0 && percent < 0.05 {
        "<0.1% usage".to_owned()
    } else {
        format!("{:.1}% usage", (percent * 10.0).round() / 10.0)
    };
    let label = format
        .match_indices("reg")
        .find_map(|(index, _)| {
            let suffix = &format[index + 3..];
            (!suffix.is_empty()
                && suffix
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
            .then(|| {
                suffix
                    .to_ascii_uppercase()
                    .chars()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join("-")
            })
        })
        .map_or_else(|| format.clone(), |reg| format!("Reg {reg}"));
    text(format!("{usage} · {label} {month}"))
        .style(style)
        .color(theme.color_scheme.primary);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn alternate_form_button(alternate: DatabaseEntry, database: PokeDatabaseState) {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    row()
        .modifier(
            Modifier::new()
                .clip_shape(badges::rounded(8.0))
                .background(theme.color_scheme.surface_variant)
                .clickable(material_click_args(
                    compost_ui::Callback::new(move || database.navigate_to(alternate)),
                    interaction,
                    ripple,
                ))
                .ripple_indication(interaction, ripple, theme.color_scheme.on_surface)
                .hover_cursor_icon(CursorIcon::Pointer)
                .padding_symmetric(Dp(8.0), Dp(2.0)),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            database_sprite(alternate, Dp(22.0));
            spacer().modifier(Modifier::new().width(Dp(6.0)));
            text(alternate.name).style(theme.typography.label_large);
            spacer().modifier(Modifier::new().width(Dp(6.0)));
            type_icon_group(alternate.affinity).size(Dp(14.0));
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_stats(entry: DatabaseEntry) {
    let expanded = compost_ui::remember_with_key(entry.name, || false);
    let open = expanded.get();
    database_collapsible_section_header("Stats", open, move || {
        expanded.with_mut(|value| *value = !*value);
    });
    if open {
        database_stat_bars(entry);
    } else {
        database_stats_peek(entry, move || expanded.set(true));
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_collapsible_section_header(
    #[prop(into)] title: String,
    expanded: bool,
    on_toggle: compost_ui::Callback,
) {
    use compost_foundation::modifier::ClickableArgs;
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let accent = theme.color_scheme.primary;
    let mut title_style = theme.typography.title_medium;
    title_style.font_weight = 600;
    let action = if expanded { "Collapse" } else { "Expand" };
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .modifier(
            Modifier::new()
                .clickable(ClickableArgs {
                    on_click: on_toggle,
                    ..Default::default()
                })
                .hover_cursor_icon(CursorIcon::Pointer)
                .padding(compost_ui::Insets::new(
                    Dp::ZERO,
                    Dp(14.0),
                    Dp::ZERO,
                    Dp(6.0),
                )),
        )
        .children(move || {
            text(title.clone()).style(title_style).color(accent);
            icon()
                .tint(accent)
                .content_description(format!("{action} {title}"))
                .painter(if expanded {
                    filled::ARROW_DROP_UP_SVG
                } else {
                    filled::ARROW_DROP_DOWN_SVG
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_stat_bars(entry: DatabaseEntry) {
    column().item_spacing(Dp(4.0)).children(move || {
        for (label, stat) in ["HP", "Atk", "Def", "Sp.Atk", "Sp.Def", "Speed"]
            .into_iter()
            .zip(entry.stats)
        {
            database_stat_row(label, stat);
        }
        spacer().modifier(Modifier::new().height(Dp(2.0)));
        database_stat_total(entry.total());
        database_stat_weight(entry.weight_hectograms);
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_stats_peek(entry: DatabaseEntry, on_expand: compost_ui::Callback) {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    boxed()
        .alignment(Alignment::Center)
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(Dp(44.0))
                .clip_to_bounds()
                .vertical_alpha_mask(0.2, 0.9)
                .clickable(material_click_args(on_expand, interaction, ripple))
                .ripple_indication(
                    interaction,
                    ripple,
                    compost_ui::use_context::<MaterialTheme>()
                        .expect("Poké Material theme")
                        .with(|theme| theme.color_scheme.on_surface),
                )
                .hover_cursor_icon(CursorIcon::Pointer),
        )
        .children(move || {
            column()
                .modifier(
                    Modifier::new()
                        .wrap_content_height(Alignment::Center, true)
                        .offset(Dp::ZERO, Dp(-2.0)),
                )
                .item_spacing(Dp(4.0))
                .children(move || {
                    database_stat_row("Sp.Def", entry.stats[4]);
                    database_stat_row("Speed", entry.stats[5]);
                    database_stat_total(entry.total());
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_stat_total(total: u16) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut bold = theme.typography.body_medium;
    bold.font_weight = 700;
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text("Total")
                .modifier(Modifier::new().width(Dp(56.0)))
                .text_align(TextAlign::End)
                .style(bold);
            spacer().modifier(Modifier::new().width(Dp(10.0)));
            text(total.to_string()).style(bold.clone());
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_stat_weight(hectograms: u16) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let style = theme.typography.body_medium;
    let color = theme.color_scheme.on_surface_variant;
    let pounds = f64::from(hectograms) / 10.0 * 2.20462;
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text("Weight")
                .modifier(Modifier::new().width(Dp(56.0)))
                .text_align(TextAlign::End)
                .style(style)
                .color(color);
            spacer().modifier(Modifier::new().width(Dp(10.0)));
            text(format!("{pounds:.1} lbs."))
                .style(style.clone())
                .color(color);
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_stat_row(#[prop(into)] label: String, value: u16) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let body = theme.typography.body_medium;
    let mut bold = body.clone();
    bold.font_weight = 700;
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(label.clone())
                .modifier(Modifier::new().width(Dp(56.0)))
                .text_align(TextAlign::End)
                .style(body)
                .color(theme.color_scheme.on_surface_variant);
            spacer().modifier(Modifier::new().width(Dp(10.0)));
            text(value.to_string())
                .style(bold.clone())
                .text_align(TextAlign::Start)
                .color(theme.color_scheme.on_surface)
                .modifier(Modifier::new().width(Dp(36.0)));
            let shape = badges::rounded(5.0);
            let fraction = (f32::from(value) / 200.0).min(1.0);
            let fill = poke_stat_color(value);
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            boxed()
                .modifier(
                    Modifier::new()
                        .weight(1.0)
                        .height(Dp(10.0))
                        .clip_shape(shape)
                        .background(theme.color_scheme.surface_variant.with_alpha(0.4)),
                )
                .children(move || {
                    boxed().modifier(
                        Modifier::new()
                            .fill_max_width_fraction(fraction)
                            .fill_max_height()
                            .clip_shape(shape)
                            .background(fill),
                    );
                });
        });
}

fn poke_stat_color(value: u16) -> Color {
    match value {
        140.. => srgb(0x26, 0xc2, 0xa6),
        110.. => srgb(0x63, 0xc1, 0x3c),
        70.. => srgb(0xf0, 0xa8, 0x28),
        _ => srgb(0xe2, 0x53, 0x3b),
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_move_ref(entry: DatabaseEntry, on_navigate: compost_ui::CallbackWith<DatabaseEntry>) {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    entry_tooltip(entry, move || {
        let interaction = remember(InteractionState::new);
        let ripple = remember(RippleState::new);
        let navigate = on_navigate.clone();
        let args = material_click_args(
            compost_ui::Callback::new(move || navigate.call(entry)),
            interaction,
            ripple,
        );
        move_pill(entry.name, entry.affinity, entry.damage_class).modifier(
            Modifier::new()
                .clickable(args)
                .ripple_indication(
                    interaction,
                    ripple,
                    compost_ui::use_context::<MaterialTheme>()
                        .expect("Poké Material theme")
                        .with(|theme| theme.color_scheme.on_surface),
                )
                .hover_cursor_icon(CursorIcon::Pointer),
        );
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_pokemon_ref_chip(
    entry: DatabaseEntry,
    on_navigate: compost_ui::CallbackWith<DatabaseEntry>,
) {
    database_reference_row(entry, on_navigate, move || {
        let theme = compost_ui::use_context::<MaterialTheme>()
            .expect("Poké Material theme")
            .get();
        text(entry.name)
            .style(theme.typography.body_medium)
            .color(theme.color_scheme.primary);
        if !entry.affinity.is_empty() {
            spacer().modifier(Modifier::new().width(Dp(4.0)));
            type_icon_group(entry.affinity);
        }
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_ability_ref_chip(
    entry: DatabaseEntry,
    hidden: bool,
    on_navigate: compost_ui::CallbackWith<DatabaseEntry>,
) {
    database_reference_row(entry, on_navigate, move || {
        let theme = compost_ui::use_context::<MaterialTheme>()
            .expect("Poké Material theme")
            .get();
        text(entry.name)
            .style(theme.typography.body_medium)
            .color(theme.color_scheme.primary);
        if hidden {
            text(" (hidden)")
                .style(theme.typography.label_small)
                .color(srgb(0x80, 0x86, 0x9b));
        }
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_reference_row(
    entry: DatabaseEntry,
    on_navigate: compost_ui::CallbackWith<DatabaseEntry>,
    content: compost_ui::RenderSlot,
) {
    use compost_ui::{modifier::CursorModifierExt as _, winit::window::CursorIcon};

    let scheme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.color_scheme.clone());
    let shape = badges::rounded(8.0);
    entry_tooltip(entry, move || {
        let interaction = remember(InteractionState::new);
        let ripple = remember(RippleState::new);
        let navigate = on_navigate.clone();
        let args = material_click_args(
            compost_ui::Callback::new(move || navigate.call(entry)),
            interaction,
            ripple,
        );
        row()
            .modifier(
                Modifier::new()
                    .clip_shape(shape)
                    .background_with_shape(scheme.surface_variant, shape)
                    .clickable(args)
                    .ripple_indication(interaction, ripple, scheme.on_surface)
                    .hover_cursor_icon(CursorIcon::Pointer)
                    .border_with_shape(Dp(1.0), scheme.outline_variant, shape)
                    .padding_symmetric(Dp(8.0), Dp(4.0)),
            )
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children_shared(content.clone());
    });
}

#[cfg(feature = "workflow-comparisons")]
const ABOMASNOW_TOP_MOVES: [(&str, f64); 10] = [
    ("Blizzard", 95.0),
    ("Earth Power", 90.0),
    ("Protect", 89.0),
    ("Giga Drain", 39.0),
    ("Energy Ball", 31.0),
    ("Leaf Storm", 22.0),
    ("Aurora Veil", 8.0),
    ("Ice Shard", 8.0),
    ("Wood Hammer", 6.0),
    ("Ice Beam", 5.0),
];

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, Default, PartialEq)]
struct PokemonDetailReferences {
    abilities: &'static [(&'static str, bool, Option<f64>)],
    top_moves: &'static [(&'static str, f64)],
    remaining_usage_moves: &'static [&'static str],
    learned_moves: &'static [&'static str],
}

#[cfg(feature = "workflow-comparisons")]
const ABOMASNOW_REFERENCES: PokemonDetailReferences = PokemonDetailReferences {
    abilities: &[
        ("Snow Warning", false, Some(100.0)),
        ("Soundproof", true, None),
    ],
    top_moves: &ABOMASNOW_TOP_MOVES,
    remaining_usage_moves: badges::ABOMASNOW_OTHER_MOVES,
    learned_moves: &[],
};

#[cfg(feature = "workflow-comparisons")]
fn pokemon_fixture_relations(entry: DatabaseEntry, kind: usize) -> Vec<&'static str> {
    let Some(references) = cached_pokemon_references(entry) else {
        return Vec::new();
    };
    match kind {
        2 => references
            .top_moves
            .iter()
            .map(|(name, _)| *name)
            .chain(references.remaining_usage_moves.iter().copied())
            .chain(references.learned_moves.iter().copied())
            .collect(),
        3 => references
            .abilities
            .iter()
            .map(|(name, _, _)| *name)
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(feature = "workflow-comparisons")]
fn indexed_pokemon_relations(entry: DatabaseEntry, kind: usize) -> &'static [&'static str] {
    use std::collections::HashMap;

    static MOVES: LazyLock<HashMap<u16, Vec<&str>>> = LazyLock::new(|| {
        include_str!("../assets/halp/learnsets.tsv")
            .lines()
            .map(|line| {
                let (sid, moves) = line.split_once('\t').expect("bundled species learnset");
                (
                    sid.parse().expect("bundled species number"),
                    moves.split('|').filter(|v| !v.is_empty()).collect(),
                )
            })
            .collect()
    });
    static ABILITIES: LazyLock<HashMap<&str, Vec<&str>>> = LazyLock::new(|| {
        include_str!("../assets/halp/form-abilities.tsv")
            .lines()
            .map(|line| {
                let (form, abilities) = line.split_once('\t').expect("bundled form abilities");
                (
                    form,
                    abilities.split('|').filter(|v| !v.is_empty()).collect(),
                )
            })
            .collect()
    });
    match kind {
        2 => MOVES.get(&entry.id),
        3 => ABILITIES.get(entry.name),
        _ => None,
    }
    .map(Vec::as_slice)
    .unwrap_or_default()
}

#[cfg(feature = "workflow-comparisons")]
fn indexed_hidden_ability(name: &str) -> bool {
    static HIDDEN: LazyLock<std::collections::HashSet<&str>> = LazyLock::new(|| {
        include_str!("../assets/halp/hidden-abilities.txt")
            .lines()
            .collect()
    });
    HIDDEN.contains(name)
}

#[cfg(feature = "workflow-comparisons")]
fn referenced_pokemon_fixture(entry: DatabaseEntry) -> Option<Vec<DatabaseEntry>> {
    if entry.kind == 3 {
        static HOLDERS: LazyLock<std::collections::HashMap<&str, Vec<DatabaseEntry>>> =
            LazyLock::new(|| {
                let mut holders = std::collections::HashMap::<_, Vec<_>>::new();
                for pokemon in DATABASE_ENTRIES
                    .iter()
                    .copied()
                    .filter(|entry| entry.kind == 1)
                {
                    for &ability in indexed_pokemon_relations(pokemon, 3) {
                        holders.entry(ability).or_default().push(pokemon);
                    }
                }
                holders
            });
        return HOLDERS.get(entry.name).cloned();
    }
    if entry.kind != 2 {
        return None;
    }
    let name = poke_search::name_key(entry.name);
    let pokemon: Vec<_> = DATABASE_ENTRIES
        .iter()
        .copied()
        .filter(|pokemon| {
            pokemon.kind == 1
                && pokemon_fixture_relations(*pokemon, entry.kind)
                    .into_iter()
                    .any(|candidate| poke_search::name_key(candidate) == name)
        })
        .collect();
    (!pokemon.is_empty()).then_some(pokemon)
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct PokemonDetailPresentation {
    usage: Option<(f64, &'static str, &'static str)>,
    references: Option<PokemonDetailReferences>,
}

#[cfg(feature = "workflow-comparisons")]
fn cached_pokemon_references(entry: DatabaseEntry) -> Option<PokemonDetailReferences> {
    #[derive(Default)]
    struct References {
        abilities: Vec<(&'static str, bool, Option<f64>)>,
        moves: Vec<&'static str>,
    }
    static FIXTURES: LazyLock<std::collections::HashMap<&'static str, References>> =
        LazyLock::new(|| {
            let mut fixtures = std::collections::HashMap::<_, References>::new();
            let references = fixtures.entry("Abomasnow").or_default();
            references
                .moves
                .extend(ABOMASNOW_TOP_MOVES.iter().map(|(name, _)| *name));
            references
                .moves
                .extend_from_slice(badges::ABOMASNOW_OTHER_MOVES);
            for &(name, ability, _, _, moves) in WINNING_TEAM.iter().chain(&RUNNER_UP_TEAM) {
                let references = fixtures.entry(name).or_default();
                if let Some((_, ability)) = ability.split_once(" · ") {
                    let slot = (ability, false, None);
                    if !references.abilities.contains(&slot) {
                        references.abilities.push(slot);
                    }
                }
                for name in moves {
                    if !references.moves.contains(&name) {
                        references.moves.push(name);
                    }
                }
            }
            fixtures
        });
    let own = FIXTURES.get(entry.name);
    let base = entry
        .sort_name
        .split_once(" (")
        .filter(|(_, form)| form.starts_with("Mega") || form.starts_with("Primal"))
        .and_then(|(base, _)| FIXTURES.get(base));
    if entry.name == "Abomasnow" {
        Some(ABOMASNOW_REFERENCES)
    } else if own.is_some() || base.is_some() {
        Some(PokemonDetailReferences {
            abilities: own.map_or(&[][..], |references| references.abilities.as_slice()),
            learned_moves: base
                .filter(|references| !references.moves.is_empty())
                .or(own)
                .map_or(&[][..], |references| references.moves.as_slice()),
            ..Default::default()
        })
    } else {
        None
    }
}

#[cfg(feature = "workflow-comparisons")]
fn pokemon_detail_fixture(entry: DatabaseEntry) -> Option<PokemonDetailPresentation> {
    if entry.kind != 1 {
        return None;
    }
    Some(PokemonDetailPresentation {
        usage: entry
            .usage_pct()
            .map(|pct| (pct, "gen9championsvgc2026regmc", "2026-11")),
        references: Some(pokemon_usage::detail_references(entry)),
    })
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_pokemon_chip_list(
    #[prop(into)] title: String,
    pokemon: Vec<DatabaseEntry>,
    database: PokeDatabaseState,
) {
    if pokemon.is_empty() {
        return;
    }
    let generation = database.generation.get();
    let regulation = database.regulation.get();
    let sorted = compost_ui::remember_with_key(pokemon.clone(), || {
        let mut sorted = pokemon.clone();
        sorted.sort_by_key(|entry| entry.sort_name);
        sorted
    })
    .get();
    let in_scope = compost_ui::remember_with_key(
        (
            &sorted,
            generation.included(),
            generation.excluded(),
            regulation.included(),
            regulation.excluded(),
        ),
        || {
            sorted
                .iter()
                .copied()
                .filter(|entry| pokemon_passes_dropdown(*entry, &generation, &regulation))
                .collect::<Vec<_>>()
        },
    )
    .get();
    let expanded = compost_ui::remember_with_key(
        (
            &pokemon,
            generation.included(),
            generation.excluded(),
            regulation.included(),
            regulation.excluded(),
        ),
        || false,
    );
    let visible_count = in_scope.len();
    let remaining = sorted.len() - visible_count;
    let visible = if expanded.get() { sorted } else { in_scope };
    detail_section_title(format!("{title} ({visible_count})"));
    flow_row()
        .item_spacing(Dp(6.0))
        .line_spacing(Dp(6.0))
        .children(move || {
            for &entry in &visible {
                database_pokemon_ref_chip(entry, move |entry| database.navigate_to(entry));
            }
        });
    if remaining != 0 {
        spacer().modifier(Modifier::new().height(Dp(6.0)));
        let theme = compost_ui::use_context::<MaterialTheme>()
            .expect("Poké Material theme")
            .get();
        let label = if expanded.get() {
            "show less".to_owned()
        } else {
            format!("more ({remaining})…")
        };
        let interaction = remember(InteractionState::new);
        let ripple = remember(RippleState::new);
        text(label)
            .style(theme.typography.label_large)
            .color(theme.color_scheme.primary)
            .modifier(
                Modifier::new()
                    .clip_shape(badges::rounded(4.0))
                    .clickable(material_click_args(
                        compost_ui::Callback::new(move || {
                            expanded.with_mut(|value| *value = !*value)
                        }),
                        interaction,
                        ripple,
                    ))
                    .ripple_indication(interaction, ripple, theme.color_scheme.on_surface)
                    .padding_symmetric(Dp(4.0), Dp(2.0)),
            );
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_non_pokemon_detail(
    entry: DatabaseEntry,
    database: PokeDatabaseState,
    referenced_pokemon: Vec<DatabaseEntry>,
    move_stats: Option<MoveDetailStats>,
) {
    database_detail_title(entry.name);
    if entry.kind == 2 {
        database_move_detail(
            entry,
            move_stats.unwrap_or_default(),
            database,
            referenced_pokemon,
        );
    } else {
        database_ability_detail(entry, database, referenced_pokemon);
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_detail_title(#[prop(into)] name: String) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut title_style = theme.typography.headline_small;
    title_style.font_weight = 700;
    text(name)
        .style(title_style)
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding(compost_ui::Insets::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp(8.0),
                    Dp(4.0),
                )),
        );
}

#[derive(Clone, Copy, Default, PartialEq)]
struct MoveDetailStats {
    power: Option<u16>,
    accuracy: Option<u16>,
    pp: Option<u16>,
    priority: i16,
    target: Option<&'static str>,
    flags: &'static str,
    ailment: Option<&'static str>,
}

fn move_detail_fixture(entry: DatabaseEntry) -> Option<MoveDetailStats> {
    if entry.kind != 2 {
        return None;
    }
    static MOVES: std::sync::LazyLock<std::collections::HashMap<&str, MoveDetailStats>> =
        std::sync::LazyLock::new(|| {
            include_str!("../assets/halp/move-details.tsv")
                .lines()
                .map(|line| {
                    let mut fields = line.split('\t');
                    let mut next = || fields.next().expect("bundled move column");
                    let number = |value: &str| {
                        (!value.is_empty()).then(|| value.parse().expect("bundled move stat"))
                    };
                    let name = next();
                    let stats = MoveDetailStats {
                        power: number(next()),
                        accuracy: number(next()),
                        pp: number(next()),
                        priority: next().parse().expect("bundled move priority"),
                        target: Some(next()).filter(|value| !value.is_empty()),
                        ailment: Some(next()).filter(|value| !value.is_empty()),
                        flags: next(),
                    };
                    (name, stats)
                })
                .collect()
        });
    MOVES.get(entry.name).copied()
}

impl MoveDetailStats {
    fn range_label(&self) -> Option<&'static str> {
        Some(match self.target? {
            "normal" | "any" | "adjacentFoe" => "Single Target",
            "allAdjacentFoes" => "All Opponents",
            "allAdjacent" => "All Adjacent",
            "self" => "Self",
            "adjacentAlly" => "Single Ally",
            "adjacentAllyOrSelf" => "Self or Ally",
            "allies" => "All Allies",
            "allySide" => "Your Side",
            "foeSide" => "Opponents' Side",
            "allyTeam" => "Your Team",
            "all" => "Whole Field",
            "randomNormal" => "Random Opponent",
            _ => return None,
        })
    }

    fn classification_labels(&self) -> Vec<&'static str> {
        self.flags
            .split(',')
            .filter_map(|flag| {
                Some(match flag {
                    "contact" => "Contact",
                    "sound" => "Sound-Based",
                    "bullet" => "Ball & Bomb",
                    "punch" => "Punch",
                    "bite" => "Biting",
                    "pulse" => "Pulse",
                    "powder" => "Powder",
                    "dance" => "Dance",
                    "slicing" => "Slicing",
                    "wind" => "Wind",
                    _ => return None,
                })
            })
            .collect()
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_move_detail(
    entry: DatabaseEntry,
    stats: MoveDetailStats,
    database: PokeDatabaseState,
    learned_by: Vec<DatabaseEntry>,
) {
    spacer().modifier(Modifier::new().height(Dp(4.0)));
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item_spacing(Dp(8.0))
        .children(move || {
            if !entry.affinity.is_empty() {
                badges::type_badge(entry.affinity);
            }
            badges::category_pill(entry.damage_class);
        });
    spacer().modifier(Modifier::new().height(Dp(10.0)));
    database_move_stats_row(stats, Dp(24.0), false);
    if let Some(range) = stats.range_label() {
        spacer().modifier(Modifier::new().height(Dp(8.0)));
        database_inline_stat("Range", range);
    }
    let classifications = stats.classification_labels();
    if !classifications.is_empty() {
        spacer().modifier(Modifier::new().height(Dp(10.0)));
        flow_row()
            .item_spacing(Dp(6.0))
            .line_spacing(Dp(6.0))
            .children(move || {
                for label in &classifications {
                    database_classification_pill(*label);
                }
            });
    }
    if !entry.effect.is_empty() {
        spacer().modifier(Modifier::new().height(Dp(12.0)));
        text(entry.effect).style(
            compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .with(|theme| theme.typography.body_medium),
        );
    }
    database_pokemon_chip_list("Learned by", learned_by, database);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_ability_detail(
    entry: DatabaseEntry,
    database: PokeDatabaseState,
    pokemon: Vec<DatabaseEntry>,
) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    spacer().modifier(Modifier::new().height(Dp(4.0)));
    if entry.effect.is_empty() {
        text("No effect text available.").color(theme.color_scheme.on_surface_variant);
    } else {
        detail_section_title("Effect");
        text(entry.effect).style(theme.typography.body_medium);
    }
    database_pokemon_chip_list("Pokémon", pokemon, database);
}

#[compost]
fn database_move_stats_row(stats: MoveDetailStats, spacing: Dp, compact: bool) {
    row().item_spacing(spacing).children(move || {
        database_inline_stat(
            "Power",
            stats
                .power
                .map_or_else(|| "—".into(), |value| value.to_string()),
        )
        .compact(compact);
        database_inline_stat(
            "Accuracy",
            stats
                .accuracy
                .map_or_else(|| "—".into(), |value| format!("{value}%")),
        )
        .compact(compact);
        database_inline_stat(
            "PP",
            stats
                .pp
                .map_or_else(|| "—".into(), |value| value.to_string()),
        )
        .compact(compact);
        if stats.priority != 0 {
            database_inline_stat("Priority", format!("{:+}", stats.priority)).compact(compact);
        }
    });
}

#[compost]
fn database_inline_stat(
    #[prop(into)] label: String,
    #[prop(into)] value: String,
    compact: Option<bool>,
) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut value_style = if compact.unwrap_or(false) {
        theme.typography.body_medium
    } else {
        theme.typography.body_large
    };
    value_style.font_weight = 700;
    column().children(move || {
        text(label.clone())
            .style(theme.typography.label_small.clone())
            .color(theme.color_scheme.on_surface_variant);
        text(value.clone()).style(value_style.clone());
    });
}

#[compost]
fn database_classification_pill(#[prop(into)] label: String) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let color = theme.color_scheme.on_surface_variant;
    let shape = compost_foundation::shape_def::Shape::CAPSULE;
    boxed()
        .modifier(
            Modifier::new()
                .clip_shape(shape)
                .border_with_shape(Dp(1.0), color.with_alpha(0.5), shape)
                .padding_symmetric(Dp(10.0), Dp(3.0)),
        )
        .children(move || {
            text(label.clone())
                .style(theme.typography.label_medium.clone())
                .color(color);
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_detail(
    entry: DatabaseEntry,
    database: PokeDatabaseState,
    show_number: bool,
    pokemon: Option<PokemonDetailPresentation>,
    referenced_pokemon: Option<Vec<DatabaseEntry>>,
    move_stats: Option<MoveDetailStats>,
) {
    if entry.kind != 1 {
        database_non_pokemon_detail(entry, database, referenced_pokemon.unwrap_or_default())
            .move_stats_optional(move_stats);
        return;
    }
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding(compost_ui::Insets::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp(8.0),
                    Dp::ZERO,
                )),
        )
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .children(move || {
            poke_fixture_sprite(Dp(120.0)).bitmap_optional(images::artwork(entry.dex_number));
            spacer().modifier(Modifier::new().width(Dp(12.0)));
            column().children(move || {
                let mut style = compost_ui::use_context::<MaterialTheme>()
                    .unwrap()
                    .get()
                    .typography
                    .headline_small;
                style.font_weight = 700;
                text(entry.name).style(style);
                let theme = compost_ui::use_context::<MaterialTheme>()
                    .expect("Poké Material theme")
                    .get();
                if show_number {
                    text(format!("#{}", entry.dex_number))
                        .color(theme.color_scheme.on_surface_variant);
                }
                if let Some((percent, format, month)) = pokemon.and_then(|detail| detail.usage) {
                    database_usage_headline(percent, format, month);
                }
                spacer().modifier(Modifier::new().height(Dp(6.0)));
                affinity_badge(entry.affinity);
                let is_mega_or_primal =
                    |name: &str| name.starts_with("Mega ") || name.starts_with("Primal ");
                let current_is_mega = is_mega_or_primal(entry.name);
                let alternates: Vec<_> = DATABASE_ENTRIES
                    .iter()
                    .copied()
                    .filter(|other| {
                        other.kind == 1
                            && other.id == entry.id
                            && if current_is_mega {
                                other.dex_number == u32::from(other.id)
                                    && other.name == other.sort_name
                            } else {
                                is_mega_or_primal(other.name)
                            }
                    })
                    .collect();
                if !alternates.is_empty() {
                    spacer().modifier(Modifier::new().height(Dp(8.0)));
                    flow_row()
                        .item_spacing(Dp(8.0))
                        .line_spacing(Dp(8.0))
                        .children(move || {
                            for alternate in &alternates {
                                alternate_form_button(*alternate, database);
                            }
                        });
                }
            });
        });
    spacer().modifier(Modifier::new().height(Dp(4.0)));
    if !entry.affinity.is_empty() {
        detail_section_title("Weakness/Resistance");
        for (factor, types) in ["×4", "×2", "×½", "×¼", "×0"]
            .into_iter()
            .zip(badges::defensive_matchups(entry.affinity))
        {
            database_matchup_row(factor, types);
        }
    }
    database_stats(entry);
    pokemon_meta_teams(entry, move |entry| database.navigate_to(entry));
    if let Some(references) = pokemon.and_then(|detail| detail.references) {
        pokemon_detail_references(entry.name, references, move |entry| {
            database.navigate_to(entry)
        });
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_matchup_row(#[prop(into)] factor: String, types: Vec<&'static str>) {
    if types.is_empty() {
        return;
    }
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut style = theme.typography.title_small;
    style.font_weight = 700;
    let kinds = types.join("/");
    row()
        .modifier(Modifier::new().padding_symmetric(Dp::ZERO, Dp(3.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item_spacing(Dp(8.0))
        .children(move || {
            text(factor.clone())
                .style(style)
                .color(theme.color_scheme.on_surface_variant)
                .modifier(Modifier::new().width(Dp(36.0)));
            affinity_badge(kinds.clone());
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn pokemon_detail_references(
    #[prop(into)] pokemon: String,
    references: PokemonDetailReferences,
    navigate: compost_ui::CallbackWith<DatabaseEntry>,
) {
    if !references.abilities.is_empty() {
        detail_section_title("Abilities");
        let ability_navigate = navigate.clone();
        flow_row()
            .item_spacing(Dp(10.0))
            .line_spacing(Dp(6.0))
            .children(move || {
                for &(name, hidden, usage) in references.abilities {
                    let entry = DatabaseEntry::reference(3, name);
                    row()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children({
                            let navigate = ability_navigate.clone();
                            move || {
                                database_ability_ref_chip(entry, hidden, navigate.clone());
                                if let Some(usage) = usage {
                                    spacer().modifier(Modifier::new().width(Dp(3.0)));
                                    usage_percent(usage);
                                }
                            }
                        });
                }
            });
    }
    if !references.top_moves.is_empty() {
        detail_section_title("Top moves");
        let expanded = compost_ui::remember_with_key(pokemon, || false);
        let show_remaining = expanded.get();
        let rest = compost_ui::remember_with_key(
            (references.remaining_usage_moves, show_remaining),
            || {
                if show_remaining {
                    sorted_detail_moves(references.remaining_usage_moves)
                } else {
                    Vec::new()
                }
            },
        );
        let move_navigate = navigate.clone();
        flow_row()
            .item_spacing(Dp(6.0))
            .line_spacing(Dp(6.0))
            .children(move || {
                for &(label, usage) in references.top_moves {
                    row()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children({
                            let navigate = move_navigate.clone();
                            move || {
                                database_move_ref(
                                    DatabaseEntry::reference(2, label),
                                    navigate.clone(),
                                );
                                spacer().modifier(Modifier::new().width(Dp(3.0)));
                                usage_percent(usage);
                            }
                        });
                }
                for label in rest.get() {
                    database_move_ref(DatabaseEntry::reference(2, label), move_navigate.clone());
                }
            });
        if !show_remaining && !references.remaining_usage_moves.is_empty() {
            button()
                .text()
                .on_click(move || expanded.set(true))
                .child(move || {
                    text(format!(
                        "more… ({})",
                        references.remaining_usage_moves.len()
                    ));
                });
        }
        if show_remaining && !references.learned_moves.is_empty() {
            let others = {
                let shown: std::collections::HashSet<_> = references
                    .top_moves
                    .iter()
                    .map(|(name, _)| poke_search::name_key(name))
                    .chain(
                        references
                            .remaining_usage_moves
                            .iter()
                            .map(|name| poke_search::name_key(name)),
                    )
                    .collect();
                let others: Vec<_> = references
                    .learned_moves
                    .iter()
                    .copied()
                    .filter(|name| !shown.contains(&poke_search::name_key(name)))
                    .collect();
                sorted_detail_moves(&others)
            };
            if !others.is_empty() {
                database_detail_move_list(
                    format!("Other moves ({})", others.len()),
                    others,
                    navigate,
                );
            }
        }
    } else if !references.learned_moves.is_empty() {
        let moves = compost_ui::remember_with_key(references.learned_moves, || {
            sorted_detail_moves(references.learned_moves)
        })
        .get();
        database_detail_move_list(format!("Moves ({})", moves.len()), moves, navigate);
    }
}

#[cfg(feature = "workflow-comparisons")]
fn sorted_detail_moves(moves: &[&'static str]) -> Vec<&'static str> {
    let mut sorted = moves.to_vec();
    sorted.sort_by_cached_key(|name| {
        let kind = find_entry(2, name).map_or("", |entry| entry.affinity);
        let type_index = badges::TYPES
            .iter()
            .position(|&candidate| candidate == kind)
            .unwrap_or(usize::MAX);
        (type_index, name.to_ascii_lowercase().replace(' ', "-"))
    });
    sorted
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn database_detail_move_list(
    title: String,
    moves: Vec<&'static str>,
    navigate: compost_ui::CallbackWith<DatabaseEntry>,
) {
    detail_section_title(title);
    flow_row()
        .item_spacing(Dp(6.0))
        .line_spacing(Dp(6.0))
        .children(move || {
            for &name in &moves {
                database_move_ref(DatabaseEntry::reference(2, name), navigate.clone());
            }
        });
}

#[compost]
fn database_filter_menu(selected: State<usize>, labels: [String; 3]) {
    compost_compose_lib::dropdown(labels.to_vec(), move |index| selected.set(index))
        .selected(selected.get())
        .modifier(Modifier::new().weight(1.0));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn settings_section(#[prop(into)] title: String, content: compost_ui::RenderSlot) {
    use compost_components::md3::card::{CardDefaults, card};

    let theme = compost_ui::use_context::<MaterialTheme>().unwrap().get();
    let mut title_style = theme.typography.title_medium;
    title_style.font_weight = 600;
    let mut colors = CardDefaults::card_colors(&theme, theme.color_scheme.on_surface);
    colors.container_color = theme.color_scheme.surface;
    colors.content_color = theme.color_scheme.on_surface;
    card()
        .filled()
        .colors(colors)
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding(compost_ui::Insets::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp(16.0),
                )),
        )
        .content(move || {
            let title = title.clone();
            let content = content.clone();
            column()
                .modifier(Modifier::new().padding_all(Dp(16.0)))
                .children(move || {
                    text(title.clone()).style(title_style);
                    spacer().modifier(Modifier::new().height(Dp(10.0)));
                    content.render();
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn settings_action(
    #[prop(into)] label: String,
    #[prop(into)] image: compost_components::painter::Painter,
    on_click: compost_ui::Callback,
    enabled: Option<bool>,
) {
    button()
        .enabled(enabled.unwrap_or(true))
        .on_click_shared(on_click)
        .child(move || {
            icon().painter(image.clone());
            spacer().modifier(Modifier::new().width(Dp(6.0)));
            text(label.clone());
        });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct PokeReplaySettings {
    paused: State<bool>,
    cutoff: State<String>,
    rebuilding: State<bool>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct PokeReplayIndexStatus {
    count: u64,
    complete: bool,
    building: bool,
    catching_up: bool,
    backoff_ms: u64,
    concurrency: u32,
    oldest_month_day: Option<&'static str>,
    regulation_start: Option<&'static str>,
}

#[cfg(feature = "workflow-comparisons")]
impl Default for PokeReplayIndexStatus {
    fn default() -> Self {
        Self {
            count: 0,
            complete: false,
            building: false,
            catching_up: false,
            backoff_ms: 0,
            concurrency: 16,
            oldest_month_day: None,
            regulation_start: None,
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
impl PokeReplaySettings {
    fn reset(self) {
        self.paused.set(false);
        self.rebuilding.set(true);
    }

    fn toggle_pause(self) {
        let paused = !self.paused.get();
        self.paused.set(paused);
        if paused {
            self.rebuilding.set(false);
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_settings(
    show_number: State<bool>,
    replay: PokeReplaySettings,
    refreshing: State<bool>,
    on_launch_tv: compost_ui::Callback,
    replay_index: Option<PokeReplayIndexStatus>,
    index_status: Option<PokeIndexStatus>,
) {
    let scroll = remember(ScrollableController::new);
    let cutoff_draft = remember(|| {
        let cutoff = replay.cutoff.get();
        if cutoff.as_str() > "1970-01-01" {
            cutoff
        } else {
            String::new()
        }
    });
    let loading_index = remember(|| false);
    complete_poke_fixture_action(loading_index);
    let theme = compost_ui::use_context::<MaterialTheme>().unwrap().get();
    let mut heading = theme.typography.headline_medium;
    heading.font_weight = 700;
    let typography = theme.typography;
    let scheme = theme.color_scheme;
    let replay_index = replay_index.unwrap_or_default();
    let index_status = index_status.unwrap_or(PokeIndexStatus::Ready);
    let scroll_modifier = Modifier::new().fill_max_size().vertical_scroll(scroll);
    column().modifier(compost_compose_lib::middle_click_auto_scroll(scroll_modifier, scroll)
                .padding_all(Dp(24.0))).children(move || {
                text("Settings").style(heading);
                spacer().modifier(Modifier::new().height(Dp(16.0)));
                settings_section("PokéHALP! TV (live video)", move || {
                    text("The live capture-card view runs as a separate, lightweight window so the data app stays fast. Launch it here; it can navigate this app to detected Pokémon.").style(typography.body_small).color(scheme.on_surface_variant);
                    spacer().modifier(Modifier::new().height(Dp(10.0)));
                    settings_action("Launch PokéHALP! TV", filled::OPEN_IN_NEW_SVG, on_launch_tv.clone());
                });
                settings_section("Pokédex", move || {
                    settings_toggle("Show Pokédex number (detail view + table column)", show_number);
                });
                settings_section("Database", move || {
                    let status = if loading_index.get() { PokeIndexStatus::Loading } else { index_status };
                    text(match status {
                        PokeIndexStatus::Idle => "Index status: idle",
                        PokeIndexStatus::Loading => "Index status: loading",
                        PokeIndexStatus::Ready => "Index status: ready",
                        PokeIndexStatus::Error => "Index status: error",
                    }).style(typography.body_medium);
                    spacer().modifier(Modifier::new().height(Dp(8.0)));
                    settings_action("Refresh data", filled::REFRESH_SVG, move || {
                        if index_status != PokeIndexStatus::Ready {
                            loading_index.set(true);
                        }
                    });
                });
                settings_section("Game updates", move || {
                    text("Pokémon data is checked for updates automatically about once a week. After a known game/Champions update, use this to invalidate the caches and refresh everything now — Pokédex, new Mega forms + abilities — and the Champions sprites the next time PokéHALP! TV opens.").style(typography.body_small).color(scheme.on_surface_variant);
                    spacer().modifier(Modifier::new().height(Dp(10.0)));
                    refresh_poke_fixture_data(refreshing);
                });
                settings_section("Meta team index", move || {
                    text("The meta-teams section indexes real teams from the current regulation's public Showdown replays (win/loss + revealed sets). It builds in the background and grows as you reopen the app.").style(typography.body_small).color(scheme.on_surface_variant);
                    spacer().modifier(Modifier::new().height(Dp(8.)));
                    poke_replay_index_status(replay, replay_index);
                    spacer().modifier(Modifier::new().height(Dp(10.)));
                    row().item_spacing(Dp(8.0)).cross_axis_alignment(CrossAxisAlignment::Center).children(move || {
                        let paused = replay.paused.get();
                        settings_action(
                            if paused { "Resume download" } else { "Pause download" },
                            if paused { filled::PLAY_ARROW_SVG } else { filled::PAUSE_SVG },
                            move || replay.toggle_pause(),
                        );
                    });
                    spacer().modifier(Modifier::new().height(Dp(8.)));
                    row().item_spacing(Dp(8.0)).cross_axis_alignment(CrossAxisAlignment::Center).children(move || {
                        text_field().outlined()
                            .line_limit(compost_components::md3::text_field::TextFieldLineLimit::SingleLine)
                            .initial_text(cutoff_draft.get())
                            .label("Replay cutoff date (YYYY-MM-DD, blank = none)")
                            .modifier(Modifier::new().weight(1.0))
                            .on_change(move |next: String| { cutoff_draft.set(next.clone()); next });
                        button().on_click(move || {
                            replay.cutoff.set(cutoff_draft.with(|value| validated_replay_cutoff(value)));
                            replay.reset();
                        }).child(|| { text("Apply cutoff"); });
                    });
                    spacer().modifier(Modifier::new().height(Dp(8.)));
                    settings_action("Reset & rebuild replay data", filled::REFRESH_SVG, move || replay.reset());
                });
                settings_section("About", move || {
                    let mut style = typography.body_large;
                    style.font_weight = 600;
                    text("PokéHALP!").style(style);
                    text("Live capture-card viewer and Pokémon database.").style(typography.body_small).color(scheme.on_surface_variant);
                    spacer().modifier(Modifier::new().height(Dp(4.)));
                    text(format!("Preferences: {}", preferences_path(".pokehalp").display())).style(typography.body_small).color(scheme.on_surface_variant);
                    text("Data: PokéAPI (pokeapi.co)").style(typography.body_small).color(scheme.on_surface_variant);
                });
            });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
enum PokeIndexStatus {
    Idle,
    Loading,
    Ready,
    Error,
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_replay_index_status(replay: PokeReplaySettings, index: PokeReplayIndexStatus) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let typography = theme.typography;
    let scheme = theme.color_scheme;
    let paused = replay.paused.get();
    let rebuilding = replay.rebuilding.get();
    let indexing = !paused && (rebuilding || index.building);
    let digits = index.count.to_string();
    let mut count = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index != 0 && (digits.len() - index) % 3 == 0 {
            count.push(',');
        }
        count.push(digit);
    }
    let status = if paused {
        format!("Paused at {count} replays")
    } else if indexing && !rebuilding && index.catching_up {
        format!("Catching up… {count} processed")
    } else if indexing {
        format!("Indexing replays… {count} processed")
    } else if index.complete {
        format!("Built from {count} replays · up to date")
    } else if index.count > 0 {
        format!("{count} replays indexed so far — continues next open")
    } else {
        "Not built yet — opens to index on first launch".to_owned()
    };
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if indexing {
                compost_components::md3::progress::circular_progress_indicator()
                    .diameter(Dp(16.0))
                    .stroke_width(Dp(2.0));
                spacer().modifier(Modifier::new().width(Dp(8.0)));
            }
            text(status.clone())
                .style(typography.body_medium)
                .color(if indexing {
                    scheme.primary
                } else {
                    scheme.on_surface
                });
        });
    spacer().modifier(Modifier::new().height(Dp(4.0)));
    let mut parameters = format!("Parallel fetches: {}", index.concurrency);
    if let Some(oldest) = index.oldest_month_day {
        parameters.push_str(&format!("  ·  back to {oldest}"));
        if index.complete
            && let Some(regulation) = index.regulation_start
        {
            parameters.push_str(&format!(" (start of Reg {regulation} on Showdown)"));
        }
    }
    text(parameters)
        .style(typography.body_small)
        .color(scheme.on_surface_variant);
    if index.backoff_ms > 0 {
        let seconds = index.backoff_ms as f64 / 1000.0;
        text(format!(
            "Server rate-limiting — backing off {seconds:.1}s (auto-recovers)"
        ))
        .style(typography.body_small)
        .color(scheme.error);
    }
}

#[cfg(feature = "workflow-comparisons")]
fn preferences_path(directory: &str) -> std::path::PathBuf {
    std::env::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("~"))
        .join(directory)
        .join("preferences.properties")
}

fn validated_replay_cutoff(value: &str) -> String {
    let value = value.trim();
    let mut fields = value.split('-');
    let date = fields
        .next()
        .filter(|year| year.len() == 4)
        .and_then(|year| year.parse::<u32>().ok())
        .zip(
            fields
                .next()
                .filter(|month| month.len() == 2)
                .and_then(|month| month.parse::<u32>().ok()),
        )
        .zip(
            fields
                .next()
                .filter(|day| day.len() == 2)
                .and_then(|day| day.parse::<u32>().ok()),
        );
    let Some(((year, month), day)) = date.filter(|_| fields.next().is_none()) else {
        return String::new();
    };
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    };
    if (1..=days).contains(&day) {
        value.to_owned()
    } else {
        String::new()
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn complete_poke_fixture_action(active: State<bool>) {
    if active.get() {
        compost_ui::launch_once(async move {
            compost_ui::with_frame_time(|_| ()).await;
            active.set(false);
        });
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn refresh_poke_fixture_data(refreshing: State<bool>) {
    let pending = refreshing.get();
    settings_action(
        if pending {
            "Refreshing…"
        } else {
            "Refresh all data now"
        },
        filled::REFRESH_SVG,
        move || refreshing.set(true),
    )
    .enabled(!pending);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn settings_toggle(#[prop(into)] label: String, checked: State<bool>) {
    let style = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.typography.body_medium);
    row()
        .modifier(Modifier::new().fill_max_width())
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(label.clone()).style(style);
            switch(checked.get()).on_toggle(move |next| checked.set(next));
        });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, PartialEq)]
struct PokeTvCaptureDevice {
    index: i32,
    label: String,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct PokeTvSettings {
    capture_devices: State<Vec<PokeTvCaptureDevice>>,
    selected_capture_device: State<Option<i32>>,
    saved_capture_device:
        Option<compost_ui::CallbackWith<Vec<PokeTvCaptureDevice>, Option<PokeTvCaptureDevice>>>,
    max_fps: State<u32>,
    detection_interval: State<f32>,
    audio_enabled: State<bool>,
    audio_devices: State<Vec<String>>,
    selected_audio_device: State<Option<String>>,
    audio_level: State<f32>,
    audio_volume: State<f32>,
    overlay_enabled: State<bool>,
    refreshing_data: State<bool>,
    actions: Option<State<compost_ui::CallbackWith<PokeTvAction>>>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, PartialEq)]
enum PokeTvAction {
    RefreshCaptureDevices,
    RefreshAudioDevicesAndSync,
    SyncAudio,
    StartCapture(PokeTvCaptureDevice),
    ApplyDetectionInterval,
    SaveVolume,
}

#[cfg(feature = "workflow-comparisons")]
impl PokeTvSettings {
    fn notify(self, action: PokeTvAction) {
        if let Some(actions) = self.actions {
            actions.get().call(action);
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
const POKE_TV_FRAME_LIMITS: [(u32, &str); 3] = [(0, "Unlimited"), (60, "60"), (30, "30")];

#[cfg(feature = "workflow-comparisons")]
const POKE_TV_DETECTION_INTERVAL_MS: std::ops::RangeInclusive<u32> = 150..=1500;

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, Default, PartialEq)]
enum PokeTvCaptureStatus {
    Running,
    Starting,
    Error,
    #[default]
    Stopped,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, Default, PartialEq)]
struct PokeTvCapture {
    status: PokeTvCaptureStatus,
    current_device: Option<State<Option<PokeTvCaptureDevice>>>,
    has_frame: bool,
    fps: Option<State<u32>>,
    dimensions: Option<(u32, u32)>,
    frame: Option<State<Option<compost_components::canvas::CanvasBitmap>>>,
    error: Option<&'static str>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PokeTvDraftMember {
    entry: DatabaseEntry,
    display_name: &'static str,
    species_id: Option<u16>,
    champion_file: Option<&'static str>,
    speeds: &'static [u16],
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, Default, PartialEq)]
struct PokeTvDraft {
    opponents: &'static [PokeTvDraftMember],
    battle_dex: &'static [u16],
    knocked_out: &'static [u16],
    player_forms: &'static [&'static [DatabaseEntry]],
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone)]
enum PokeTvNavigation {
    Pokemon(DatabaseEntry),
    Team(String),
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_window_content(
    settings: PokeTvSettings,
    on_open_data: compost_ui::Callback,
    capture: Option<PokeTvCapture>,
    draft: Option<PokeTvDraft>,
    on_navigate: Option<compost_ui::CallbackWith<PokeTvNavigation>>,
    save_screenshot: Option<compost_ui::CallbackWith<(), Option<String>>>,
) {
    use compost_ui::winit::keyboard::{Key, NamedKey};
    let message = remember(|| None::<String>);
    let timers = remember(Vec::<compost_ui::Task>::new);
    compost_ui::window_key_handler(move |(event, _): (compost_ui::KeyboardEvent, _)| {
        if !event.state.is_pressed() || event.logical_key != Key::Named(NamedKey::F12) {
            return false;
        }
        let filename = save_screenshot.as_ref().and_then(|save| save.call(()));
        message.set(Some(filename.map_or_else(
            || "No live capture to save".to_owned(),
            |name| format!("Saved screenshot → {name}"),
        )));
        let task = compost_ui::spawn_local(async move {
            compost_ui::time::delay(std::time::Duration::from_millis(2500)).await;
            message.set(None);
        });
        timers.with_mut(|timers| {
            timers.retain(|timer| !timer.is_finished());
            timers.push(task);
        });
        true
    });
    boxed()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            poke_tv(settings, on_open_data.clone())
                .capture_optional(capture)
                .draft_optional(draft)
                .on_navigate_optional(on_navigate.clone());
            if let Some(message) = message.get() {
                let theme = compost_ui::use_context::<MaterialTheme>()
                    .expect("Poké Material theme")
                    .get();
                boxed()
                    .modifier(
                        Modifier::new()
                            .fill_max_size()
                            .padding(compost_ui::Insets::new(
                                Dp::ZERO,
                                Dp::ZERO,
                                Dp::ZERO,
                                Dp(28.0),
                            )),
                    )
                    .alignment(Alignment::BottomCenter)
                    .children(move || {
                        text(message.clone())
                            .color(theme.color_scheme.on_surface)
                            .style(theme.typography.label_large)
                            .modifier(
                                Modifier::new()
                                    .clip_shape(badges::rounded(8.0))
                                    .background(theme.color_scheme.surface.with_alpha(0.92))
                                    .padding_symmetric(Dp(14.0), Dp(8.0)),
                            );
                    });
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv(
    settings: PokeTvSettings,
    on_open_data: compost_ui::Callback,
    capture: Option<PokeTvCapture>,
    draft: Option<PokeTvDraft>,
    on_navigate: Option<compost_ui::CallbackWith<PokeTvNavigation>>,
) {
    use compost_components::animated_visibility::{VisibilityTransition, animated_visibility};
    use compost_ui::modifier::ModifierCapabilityExt as _;

    let show_settings = remember(|| false);
    let hovering = remember(|| true);
    let capture = capture.unwrap_or_default();
    let controls_visible = hovering.get() || show_settings.get() || !capture.has_frame;
    let selected = settings.selected_capture_device.get();
    let devices = settings.capture_devices.get();
    compost_ui::launch(
        (
            selected,
            devices.clone(),
            settings.audio_enabled.get(),
            settings.audio_devices.get(),
        ),
        async move { settings.notify(PokeTvAction::SyncAudio) },
    );
    compost_ui::launch((selected, devices.clone()), async move {
        if !devices.is_empty() {
            let device = if let Some(resolve) = settings.saved_capture_device {
                resolve.call(devices)
            } else {
                devices
                    .into_iter()
                    .find(|device| Some(device.index) == selected)
            };
            if let Some(device) = device
                && !capture.current_device.is_some_and(|current| {
                    current.with(|current| current.as_ref() == Some(&device))
                })
            {
                settings.notify(PokeTvAction::StartCapture(device));
            }
        }
    });
    let data_interaction = remember(InteractionState::new);
    let data_ripple = remember(RippleState::new);
    let bar_gradient =
        remember(|| compost_components::modifier::TintGradient::new(Color::BLACK, 0.0, 0.72));
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let scheme = theme.color_scheme;
    let typography = theme.typography;
    column()
        .modifier(
            Modifier::new()
                .fill_max_size()
                .background(scheme.background),
        )
        .children(move || {
            let on_open_data = on_open_data.clone();
            let viewport =
                poke_tv_pointer_activity(Modifier::new().fill_max_width().weight(1.0), hovering);
            compost_components::boxed::box_with_constraints(move |constraints: compost_ui::Constraint| {
                    let on_open_data = on_open_data.clone();
                    let stream = match (capture.dimensions, constraints.width.resolve_max(), constraints.height.resolve_max()) {
                        (Some((width, height)), Some(max_width), Some(max_height)) if width > 0 && height > 0 => {
                            let ratio = width as f32 / height as f32;
                            let max_width = Dp::from(max_width).0 as f32;
                            let max_height = Dp::from(max_height).0 as f32;
                            let (w, h) = if max_width / max_height > ratio {
                                (max_height * ratio, max_height)
                            } else {
                                (max_width, max_width / ratio)
                            };
                            Modifier::new().width(Dp(f64::from(w))).height(Dp(f64::from(h)))
                        }
                        _ => Modifier::new().fill_max_size(),
                    };
                    boxed().modifier(stream.align(Alignment::Center)).children(move || {
                    if capture.has_frame {
                        poke_tv_frame().frame_optional(capture.frame);
                        if settings.overlay_enabled.get() {
                            poke_tv_live_overlay();
                        }
                    } else {
                        poke_tv_placeholder(capture.status).error_optional(capture.error);
                    }
                    let on_open_data = on_open_data.clone();
                    animated_visibility(controls_visible, move || {
                        let on_open_data = on_open_data.clone();
                        row()
                            .modifier(
                                Modifier::new()
                                    .fill_max_width()
                                .push_draw(bar_gradient.get())
                                .padding(compost_ui::Insets::new(
                                    Dp(14.0),
                                    Dp(28.0),
                                    Dp(14.0),
                                    Dp(12.0),
                                )),
                        )
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .item_spacing(Dp(8.0))
                        .children(move || {
                            icon_button()
                                .icon(filled::SETTINGS_SVG)
                                .content_color(scheme.on_surface)
                                .accessibility_label("Video & audio settings")
                                .on_click(move || show_settings.set(true));
                            let open_data = material_click_args(
                                on_open_data.clone(), data_interaction, data_ripple,
                            );
                            row()
                                .modifier(
                                    Modifier::new()
                                        .clip_shape(compost_foundation::shape_def::Shape::CAPSULE)
                                        .clickable(open_data)
                                        .ripple_indication(data_interaction, data_ripple, scheme.on_surface)
                                        .padding_symmetric(Dp(8.0), Dp(6.0)),
                                )
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .item_spacing(Dp(6.0))
                                .children(move || {
                                    icon()
                                        .painter(filled::OPEN_IN_NEW_SVG)
                                        .size(Dp(18.0))
                                        .tint(scheme.on_surface);
                                    text("Data app")
                                        .style(typography.label_large)
                                        .color(scheme.on_surface);
                                });
                            spacer().modifier(Modifier::new().weight(1.0));
                            poke_tv_audio_control(settings);
                            spacer().modifier(Modifier::new().width(Dp(10.0)));
                            poke_tv_status(capture);
                        });
                    })
                        .modifier(Modifier::new().align(Alignment::BottomCenter).fill_max_width())
                        .enter(VisibilityTransition::fade().slide_vertically(1.0))
                        .exit(VisibilityTransition::fade().slide_vertically(1.0));
                    });
                }).modifier(viewport);
            poke_tv_summary(draft.unwrap_or_default()).on_navigate_optional(on_navigate.clone());
        });
    if show_settings.get() {
        compost_ui::owned_dialog::owned_dialog(
            "PokéHALP! TV — settings",
            Dp(520.0),
            Dp(620.0),
            move || show_settings.set(false),
            move || {
                material_theme().theme(poke_theme).child(move || {
                    poke_tv_settings(settings);
                })
            },
        )
        .fallback(move || {
            compost_components::md3::dialog::dialog(move || show_settings.set(false))
                .accessibility_label("PokéHALP! TV — settings")
                .content(move || {
                    boxed()
                        .modifier(Modifier::new().size(Dp(520.0), Dp(620.0)))
                        .children(move || {
                            poke_tv_settings(settings);
                        });
                });
        });
    }
}

#[cfg(feature = "workflow-comparisons")]
fn poke_tv_pointer_activity(modifier: Modifier, hovering: State<bool>) -> Modifier {
    use std::time::Duration;

    use compost_ui::{CursorEventContent, MOUSE_POINTER_ID, PointerEventPass};

    modifier.pointer_input_once(move |mut scope| async move {
        let period = Duration::from_millis(600);
        let timeout = Duration::from_millis(2500);
        let mut last_position = None;
        let mut last_move = compost_ui::time::frame_time();
        let mut next_check = last_move + period;
        loop {
            let event = if hovering.get() {
                scope
                    .await_pointer_event_until(PointerEventPass::Initial, next_check)
                    .await
            } else {
                Some(scope.await_pointer_event(PointerEventPass::Initial).await)
            };
            match event {
                None => {
                    let now = compost_ui::time::frame_time();
                    next_check = now + period;
                    if now.saturating_duration_since(last_move) > timeout {
                        hovering.set(false);
                    }
                }
                Some(event) => {
                    if event.is_cancelled() {
                        break;
                    }
                    if event.is_pointer_inside() {
                        for change in event.changes {
                            if change.pointer_id == MOUSE_POINTER_ID
                                && let CursorEventContent::Moved(position) = change.content
                                && last_position != Some(position)
                            {
                                last_position = Some(position);
                                last_move = change.timestamp;
                                hovering.set_if_changed(true);
                            }
                        }
                    }
                }
            }
        }
    })
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_summary(
    draft: PokeTvDraft,
    on_navigate: Option<compost_ui::CallbackWith<PokeTvNavigation>>,
) {
    use compost_components::md3::card::{CardDefaults, card};

    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut colors = CardDefaults::card_colors(&theme, theme.color_scheme.on_surface);
    let scheme = theme.color_scheme;
    colors.container_color = scheme.surface;
    let drafted_ids =
        compost_ui::remember_with_key((draft.opponents, draft.battle_dex), move || {
            draft
                .opponents
                .iter()
                .map(|member| member.entry.id)
                .filter(|id| draft.battle_dex.contains(id))
                .collect::<std::collections::BTreeSet<_>>()
        });
    let bench_others = drafted_ids.with(|ids| ids.len() >= 4);
    card()
        .filled()
        .colors(colors)
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(Dp(196.0))
                .padding_all(Dp(12.0)),
        )
        .content(move || {
            let on_navigate = on_navigate.clone();
            column()
                .modifier(Modifier::new().padding_all(Dp(12.0)))
                .children(move || {
                    let navigate = on_navigate.clone();
                    row()
                        .modifier(Modifier::new().fill_max_width())
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            let theme = compost_ui::use_context::<MaterialTheme>()
                                .expect("Poké Material theme")
                                .get();
                            text(format!(
                                "Opponent draft ({}/6) · click to open in data app",
                                draft.opponents.len()
                            ))
                            .style(theme.typography.label_medium)
                            .color(scheme.on_surface_variant);
                            if !draft.opponents.is_empty() {
                                spacer().modifier(Modifier::new().width(Dp(10.0)));
                                let navigate = navigate.clone();
                                let interaction = remember(InteractionState::new);
                                let ripple = remember(RippleState::new);
                                text("Find this team ↗")
                                    .style(theme.typography.label_medium)
                                    .color(scheme.primary)
                                    .modifier(
                                        Modifier::new()
                                            .clip_shape(badges::rounded(8.0))
                                            .background(scheme.primary.with_alpha(0.14))
                                            .clickable(material_click_args(
                                                compost_ui::Callback::new(move || {
                                                    if let Some(navigate) = &navigate {
                                                        let query = draft
                                                            .opponents
                                                            .iter()
                                                            .map(|member| member.entry.name)
                                                            .collect::<Vec<_>>()
                                                            .join(" ");
                                                        navigate
                                                            .call(PokeTvNavigation::Team(query));
                                                    }
                                                }),
                                                interaction,
                                                ripple,
                                            ))
                                            .ripple_indication(
                                                interaction,
                                                ripple,
                                                scheme.on_surface,
                                            )
                                            .padding_symmetric(Dp(8.0), Dp(3.0)),
                                    );
                            }
                            spacer().modifier(Modifier::new().weight(1.0));
                            poke_tv_player_speeds(draft);
                        });
                    spacer().modifier(Modifier::new().height(Dp(8.0)));
                    let navigate = on_navigate.clone();
                    row()
                        .modifier(Modifier::new().fill_max_width())
                        .item_spacing(Dp(8.0))
                        .children(move || {
                            for index in 0..6 {
                                if let Some(&member) = draft.opponents.get(index) {
                                    let navigate = navigate.clone();
                                    let drafted =
                                        drafted_ids.with(|ids| ids.contains(&member.entry.id));
                                    let ko = draft.knocked_out.contains(&member.entry.id)
                                        || member
                                            .species_id
                                            .is_some_and(|id| draft.knocked_out.contains(&id));
                                    poke_tv_draft_card(
                                        member,
                                        drafted,
                                        ko,
                                        bench_others && !drafted,
                                        move || {
                                            if let Some(navigate) = &navigate {
                                                navigate
                                                    .call(PokeTvNavigation::Pokemon(member.entry));
                                            }
                                        },
                                    );
                                } else {
                                    let shape = badges::rounded(12.0);
                                    boxed().modifier(
                                        Modifier::new()
                                            .weight(1.0)
                                            .height(Dp(132.0))
                                            .clip_shape(shape)
                                            .background(scheme.surface_variant.with_alpha(0.4))
                                            .border_with_shape(
                                                Dp(1.0),
                                                scheme.outline_variant.with_alpha(0.5),
                                                shape,
                                            ),
                                    );
                                }
                            }
                        });
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_player_speeds(draft: PokeTvDraft) {
    let mut sorted = draft.player_forms.to_vec();
    sorted.sort_by_cached_key(|forms| {
        std::cmp::Reverse(forms.iter().map(|form| form.stats[5]).max())
    });
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item_spacing(Dp(14.0))
        .children(move || {
            for &forms in &sorted {
                row()
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .item_spacing(Dp(4.0))
                    .children(move || {
                        for &form in forms {
                            row()
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .item_spacing(Dp(3.0))
                                .children(move || {
                                    let theme = compost_ui::use_context::<MaterialTheme>()
                                        .expect("Poké Material theme")
                                        .get();
                                    let mut style = theme.typography.label_medium;
                                    style.font_weight = 700;
                                    poke_tv_sprite(form, Dp(26.0))
                                        .champion_optional(images::champion_sprite(form.name));
                                    text(form.stats[5].to_string())
                                        .style(style)
                                        .color(theme.color_scheme.on_surface_variant);
                                });
                        }
                    });
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_sprite(
    entry: DatabaseEntry,
    size: Dp,
    champion: Option<images::PokeSpriteBitmap>,
    description: Option<&'static str>,
) {
    if let Some((bitmap, _)) = champion.and_then(sprite::load) {
        image()
            .painter(bitmap)
            .modifier(Modifier::new().size(size, size).semantics(
                compost_foundation::modifier::SemanticsArgs {
                    role: Some(compost_ui::accesskit::Role::Image),
                    label: Some(description.unwrap_or(entry.name).into()),
                    ..Default::default()
                },
            ));
    } else {
        poke_fixture_sprite(size).bitmap_optional(images::cdn_sprite(entry.dex_number));
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_draft_card(
    member: PokeTvDraftMember,
    drafted: bool,
    ko: bool,
    benched: bool,
    on_click: compost_ui::Callback,
) {
    use compost_components::{md3::text::TextOverflow, modifier::Brush};

    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let scheme = theme.color_scheme;
    let glow = drafted && !ko;
    let opacity = if benched {
        0.16
    } else if ko {
        0.45
    } else {
        1.0
    };
    let shape = badges::rounded(12.0);
    let accent = scheme.primary;
    let foreground = if glow {
        Color::WHITE
    } else {
        scheme.on_surface
    };
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    boxed()
        .modifier(Modifier::new().weight(1.0).height(Dp(132.0)))
        .children(move || {
            if glow {
                boxed().modifier(
                    Modifier::new()
                        .match_parent_size()
                        .blur_unbounded(Dp(12.0))
                        .background_with_shape(accent.with_alpha(0.5), shape),
                );
            }
            let frame = Modifier::new()
                .match_parent_size()
                .alpha(opacity)
                .clip_shape(shape);
            let frame = if glow {
                frame.background(Brush::linear_gradient(
                    [0.0; 2],
                    [0.0, f32::INFINITY],
                    [
                        (0.0, accent.with_alpha(0.55)),
                        (1.0, accent.with_alpha(0.28)),
                    ],
                ))
            } else {
                frame.background(scheme.surface_variant)
            };
            let border = if glow { accent } else { scheme.outline_variant };
            boxed()
                .modifier(
                    frame
                        .border_with_shape(Dp(if glow { 2.0 } else { 1.0 }), border, shape)
                        .clickable(material_click_args(on_click.clone(), interaction, ripple))
                        .ripple_indication(interaction, ripple, scheme.on_surface),
                )
                .children(move || {
                    if let Some((&fastest, slower)) = member.speeds.split_last() {
                        let mut style = compost_ui::use_context::<MaterialTheme>()
                            .expect("Poké Material theme")
                            .with(|theme| theme.typography.body_large);
                        style.font_weight = 900;
                        let watermark = foreground.with_alpha(0.15);
                        text(fastest.to_string())
                            .style(style)
                            .size(Dp(66.0))
                            .color(watermark)
                            .single_line(true)
                            .max_lines(1)
                            .overflow(TextOverflow::Clip)
                            .modifier(Modifier::new().align(Alignment::BottomEnd).padding(
                                compost_ui::Insets::new(Dp::ZERO, Dp::ZERO, Dp(7.0), Dp(1.0)),
                            ));
                        if !slower.is_empty() {
                            column()
                                .item_spacing(Dp(-6.0))
                                .modifier(Modifier::new().align(Alignment::TopStart).padding(
                                    compost_ui::Insets::new(Dp(7.0), Dp(1.0), Dp::ZERO, Dp::ZERO),
                                ))
                                .children(move || {
                                    for speed in slower {
                                        text(speed.to_string())
                                            .style(style)
                                            .size(Dp(30.0))
                                            .color(watermark)
                                            .single_line(true)
                                            .max_lines(1)
                                            .overflow(TextOverflow::Clip);
                                    }
                                });
                        }
                    }
                    column()
                        .modifier(
                            Modifier::new()
                                .match_parent_size()
                                .padding_symmetric(Dp(6.0), Dp(8.0)),
                        )
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .item_spacing(Dp(4.0))
                        .children(move || {
                            boxed().alignment(Alignment::Center).children(move || {
                                poke_tv_sprite(member.entry, Dp(64.0))
                                    .description(member.display_name)
                                    .champion_optional(
                                        member.champion_file.and_then(images::champion_file),
                                    );
                            });
                            text(member.display_name)
                                .style(
                                    compost_ui::use_context::<MaterialTheme>()
                                        .expect("Poké Material theme")
                                        .with(|theme| theme.typography.label_medium),
                                )
                                .text_align(TextAlign::Center)
                                .max_lines(1)
                                .overflow(TextOverflow::Ellipsis)
                                .color(foreground);
                            type_icon_group(member.entry.affinity).size(Dp(18.0));
                        });
                });
            if ko {
                boxed()
                    .modifier(
                        Modifier::new()
                            .match_parent_size()
                            .padding_symmetric(Dp::ZERO, Dp(8.0)),
                    )
                    .alignment(Alignment::TopCenter)
                    .children(|| {
                        boxed()
                            .modifier(Modifier::new().size(Dp(64.0), Dp(64.0)))
                            .alignment(Alignment::Center)
                            .children(|| {
                                boxed()
                                    .modifier(Modifier::new().size(Dp(46.0), Dp(46.0)))
                                    .alignment(Alignment::Center)
                                    .children(|| {
                                        let badge = include_bytes!("../assets/halp/ko-badge.png")
                                            .as_slice();
                                        let tint = srgb(0xff, 0x2e, 0x63);
                                        compost_components::image::image()
                                            .painter(badge)
                                            .tint(tint)
                                            .modifier(
                                                Modifier::new()
                                                    .size(Dp(40.0), Dp(40.0))
                                                    .blur_unbounded(Dp(11.0)),
                                            );
                                        compost_components::image::image()
                                            .painter(badge)
                                            .tint(tint)
                                            .modifier(Modifier::new().size(Dp(40.0), Dp(40.0)));
                                    });
                            });
                    });
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_frame(frame: Option<State<Option<compost_components::canvas::CanvasBitmap>>>) {
    use compost_components::canvas::{DrawScope, canvas};

    canvas(move |scope: DrawScope| {
        if let Some(frame) = frame {
            frame.with(|frame| {
                if let Some(frame) = frame {
                    scope.draw_image(frame, [0.0, 0.0], [scope.width, scope.height]);
                }
            });
        }
    })
    .modifier(Modifier::new().fill_max_size());
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_live_overlay() {
    let mut style = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.typography.label_medium);
    style.font_family = Some("monospace");
    style.font_weight = 700;
    boxed()
        .modifier(
            Modifier::new()
                .align(Alignment::TopStart)
                .padding_all(Dp(12.0))
                .background(Color::BLACK.with_alpha(0.45))
                .padding_symmetric(Dp(8.0), Dp(4.0)),
        )
        .children(move || {
            text("OVERLAY READY")
                .style(style)
                .color(srgb(0x18, 0xb8, 0x1f));
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_status(capture: PokeTvCapture) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let muted = theme.color_scheme.on_surface_variant;
    let (label, color) = match capture.status {
        PokeTvCaptureStatus::Running => ("● LIVE", srgb(0x18, 0xb8, 0x1f)),
        PokeTvCaptureStatus::Starting => ("● starting…", muted),
        PokeTvCaptureStatus::Error => ("● error", theme.color_scheme.error),
        PokeTvCaptureStatus::Stopped => ("● idle", muted),
    };
    let mut label = label.to_owned();
    if let Some((width, height)) = capture.dimensions {
        label.push_str(&format!(" · {width}×{height}"));
    }
    if capture.status == PokeTvCaptureStatus::Running {
        label.push_str(&format!(
            " · {} fps",
            capture.fps.map_or(0, |fps| fps.get())
        ));
    }
    text(label).style(theme.typography.label_large).color(color);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_placeholder(status: PokeTvCaptureStatus, error: Option<&'static str>) {
    boxed()
        .modifier(Modifier::new().fill_max_size())
        .alignment(Alignment::Center)
        .children(move || {
            let scheme = compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .with(|theme| theme.color_scheme.clone());
            match status {
                PokeTvCaptureStatus::Starting => {
                    column()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            compost_components::md3::progress::circular_progress_indicator()
                                .color(scheme.primary);
                            spacer().modifier(Modifier::new().height(Dp(12.0)));
                            text("Starting capture…").color(scheme.on_background);
                        });
                }
                PokeTvCaptureStatus::Error => {
                    text(format!("Capture error: {}", error.unwrap_or("unknown")))
                        .color(scheme.error)
                        .modifier(Modifier::new().padding_all(Dp(24.0)));
                }
                PokeTvCaptureStatus::Running | PokeTvCaptureStatus::Stopped => {
                    text("Select a capture device in settings to start.")
                        .color(scheme.on_surface_variant);
                }
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_audio_control(settings: PokeTvSettings) {
    let scheme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.color_scheme.clone());
    let enabled = settings.audio_enabled.get();
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    row()
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item_spacing(Dp(6.0))
        .children(move || {
            let toggle = material_click_args(
                compost_ui::Callback::new(move || {
                    settings.audio_enabled.set(!settings.audio_enabled.get());
                }),
                interaction,
                ripple,
            );
            icon()
                .painter(if enabled {
                    filled::VOLUME_UP_SVG
                } else {
                    filled::VOLUME_OFF_SVG
                })
                .content_description(if enabled {
                    "Mute audio"
                } else {
                    "Unmute audio"
                })
                .tint(if enabled {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                })
                .modifier(
                    Modifier::new()
                        .size(Dp(22.0), Dp(22.0))
                        .clip_shape(compost_foundation::shape_def::Shape::Ellipse)
                        .clickable(toggle)
                        .ripple_indication(interaction, ripple, scheme.on_surface),
                );
            poke_tv_volume(settings, enabled);
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_volume(settings: PokeTvSettings, enabled: bool) {
    use compost_foundation::pointer_gestures::{
        DragAxis, DragGestureConfig, TapGesture, TapGestureConfig, detect_drag_gestures,
        detect_tap_gestures,
    };

    let scheme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.color_scheme.clone());
    let volume = settings.audio_volume;
    let level = settings.audio_level;
    let modifier = Modifier::new()
        .width(Dp(130.0))
        .height(Dp(22.0))
        .pointer_input(enabled, move |mut scope| async move {
            if !enabled {
                return;
            }
            detect_tap_gestures(
                &mut scope,
                TapGestureConfig {
                    consume_down: true,
                    consume_up: true,
                    ..Default::default()
                },
                move |gesture| {
                    if let TapGesture::Tapped(down, up) = gesture
                        && let Some(position) = up.position()
                        && down.size.width.to_f32() > 0.0
                    {
                        let x = down.local_to_window.inverse_point(position).x;
                        volume.set((x / down.size.width.to_f32()).clamp(0.0, 1.0));
                        settings.notify(PokeTvAction::SaveVolume);
                    }
                },
            )
            .await;
        })
        .pointer_input(enabled, move |mut scope| async move {
            if !enabled {
                return;
            }
            detect_drag_gestures(
                &mut scope,
                DragGestureConfig {
                    axis: Some(DragAxis::Horizontal),
                    ..Default::default()
                },
                |_| {},
                move |event, _, _| {
                    if let Some(position) = event.cursor_position
                        && event.size.width.to_f32() > 0.0
                    {
                        volume.set((position.x / event.size.width.to_f32()).clamp(0.0, 1.0));
                    }
                },
                move |_, _| settings.notify(PokeTvAction::SaveVolume),
                move || settings.notify(PokeTvAction::SaveVolume),
            )
            .await;
        });
    compost_components::boxed::box_with_constraints(move |_| {
        compost_components::canvas::canvas(move |scope: compost_components::canvas::DrawScope| {
            let cy = scope.height * 0.5;
            let track_height = Dp(6.0).to_pixels_f32();
            let track_top = cy - track_height * 0.5;
            let track_radius = track_height * 0.5;
            scope.draw_round_rect(
                [0.0, track_top],
                [scope.width, track_height],
                track_radius,
                scheme.surface_variant,
            );
            if enabled {
                let meter_width = (level.get() * 3.5).clamp(0.0, 1.0) * scope.width;
                if meter_width > 0.0 {
                    scope.draw_round_rect(
                        [0.0, track_top],
                        [meter_width, track_height],
                        track_radius,
                        srgb(0x18, 0xb8, 0x1f).with_alpha(0.7),
                    );
                }
            }
            let thumb_radius = Dp(7.0).to_pixels_f32();
            let inset = thumb_radius.min(scope.width * 0.5);
            let x = (volume.get() * scope.width).clamp(inset, scope.width - inset);
            let tint = if enabled {
                scheme.primary
            } else {
                scheme.on_surface_variant
            };
            scope.draw_circle([x, cy], thumb_radius, tint);
        })
        .modifier(Modifier::new().fill_max_size());
    })
    .modifier(modifier);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_settings(settings: PokeTvSettings) {
    let scroll = remember(ScrollableController::new);
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let scheme = theme.color_scheme;
    let typography = theme.typography;
    let mut subheading = typography.title_small;
    subheading.font_weight = 600;
    column()
        .modifier(Modifier::new().fill_max_size()
            .background(scheme.background).vertical_scroll(scroll).padding_all(Dp(20.0)))
        .children(move || {
            settings_section("Capture", move || {
                row().cross_axis_alignment(CrossAxisAlignment::Center).item_spacing(Dp(8.0)).children(move || {
                    let devices = settings.capture_devices.get();
                    let selected = settings.selected_capture_device.get();
                    let selected = devices.iter().position(|device| Some(device.index) == selected);
                    let placeholder = if devices.is_empty() { "No devices found" } else { "Select device" };
                    compost_compose_lib::dropdown(devices.iter().map(|device| device.label.clone()).collect(), move |index: usize| {
                        if let Some(device) = settings.capture_devices.get().get(index) {
                            settings.selected_capture_device.set(Some(device.index));
                        }
                    })
                        .selected_optional(selected)
                        .placeholder(placeholder.to_owned()).enabled(!devices.is_empty())
                        .modifier(Modifier::new().weight(1.0));
                    settings_action("Refresh", filled::REFRESH_SVG, move || settings.notify(PokeTvAction::RefreshCaptureDevices));
                });
                spacer().modifier(Modifier::new().height(Dp(16.0)));
                text("Max FPS").style(subheading);
                spacer().modifier(Modifier::new().height(Dp(8.0)));
                let selected = POKE_TV_FRAME_LIMITS
                    .iter()
                    .position(|(limit, _)| *limit == settings.max_fps.get())
                    .unwrap_or(0);
                compost_compose_lib::multi_select(
                    POKE_TV_FRAME_LIMITS
                        .map(|(_, label)| compost_compose_lib::SelectOption::new(label))
                        .to_vec(),
                    selected,
                    move |index: usize| settings.max_fps.set(POKE_TV_FRAME_LIMITS[index].0),
                ).accent(scheme.primary);
            });
            settings_section("Detection", move || {
                text("In-battle check frequency (name / HP / KO)").style(subheading);
                spacer().modifier(Modifier::new().height(Dp(8.0)));
                row().cross_axis_alignment(CrossAxisAlignment::Center).item_spacing(Dp(12.0)).children(move || {
                    text("Faster").style(typography.body_small).color(scheme.on_surface_variant);
                    let minimum = *POKE_TV_DETECTION_INTERVAL_MS.start() as f32;
                    let maximum = *POKE_TV_DETECTION_INTERVAL_MS.end() as f32;
                    slider(settings.detection_interval)
                        .value_range(minimum..=maximum)
                        .modifier(Modifier::new().weight(1.0))
                        .on_change(move |value| {
                            settings.detection_interval.set_if_changed(value.trunc());
                        }).on_change_finished(move || settings.notify(PokeTvAction::ApplyDetectionInterval));
                    text("Slower").style(typography.body_small).color(scheme.on_surface_variant);
                    poke_tv_detection_value(settings.detection_interval);
                });
                text("How often the worker scans the battle. More frequent = quicker KO/team updates but more worker CPU — the live feed is unaffected (detection runs in a separate process). Restarts detection.")
                    .style(typography.body_small).color(scheme.on_surface_variant);
            });
            settings_section("Audio", move || {
                settings_toggle("Play capture-card audio through your speakers", settings.audio_enabled);
                spacer().modifier(Modifier::new().height(Dp(10.0)));
                row().cross_axis_alignment(CrossAxisAlignment::Center).item_spacing(Dp(8.0)).children(move || {
                    let devices = settings.audio_devices.get();
                    let selected = match settings.selected_audio_device.get() {
                        Some(name) => devices.iter().position(|device| device == &name).map(|index| index + 1),
                        None => Some(0),
                    };
                    let options = std::iter::once("Auto (match capture device)".to_owned())
                        .chain(devices).collect();
                    compost_compose_lib::dropdown(options, move |index: usize| {
                        if let Some(index) = index.checked_sub(1) {
                            if let Some(device) = settings.audio_devices.get().get(index) {
                                settings.selected_audio_device.set(Some(device.clone()));
                            }
                        } else {
                            settings.selected_audio_device.set(None);
                        }
                    })
                        .selected_optional(selected).enabled(settings.audio_enabled.get())
                        .modifier(Modifier::new().weight(1.0));
                    settings_action("Refresh", filled::REFRESH_SVG, move || settings.notify(PokeTvAction::RefreshAudioDevicesAndSync));
                });
                spacer().modifier(Modifier::new().height(Dp(10.0)));
                row().cross_axis_alignment(CrossAxisAlignment::Center).item_spacing(Dp(12.0)).children(move || {
                    text("Volume").style(typography.body_medium);
                    slider(settings.audio_volume).modifier(Modifier::new().weight(1.0))
                        .disabled(!settings.audio_enabled.get())
                        .on_change(move |volume| settings.audio_volume.set(volume))
                        .on_change_finished(move || settings.notify(PokeTvAction::SaveVolume));
                    poke_tv_volume_value(settings.audio_volume);
                });
            });
            settings_section("Overlay", move || {
                settings_toggle("Show overlay over the live view", settings.overlay_enabled);
            });
            settings_section("Game updates", move || {
                text("Refresh Pokémon data now (after a known update); the Champions sprites are re-checked the next time detection starts. Otherwise checked automatically about once a week.")
                    .style(typography.body_small).color(scheme.on_surface_variant);
                spacer().modifier(Modifier::new().height(Dp(10.0)));
                refresh_poke_fixture_data(settings.refreshing_data);
            });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_detection_value(interval: State<f32>) {
    let milliseconds = interval.get() as u32;
    text(format!("{milliseconds}ms"))
        .style(
            compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .with(|theme| theme.typography.body_medium),
        )
        .modifier(Modifier::new().width(Dp(58.0)));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn poke_tv_volume_value(volume: State<f32>) {
    text(format!("{}%", (volume.get() * 100.0).round() as u32))
        .style(
            compost_ui::use_context::<MaterialTheme>()
                .expect("Poké Material theme")
                .with(|theme| theme.typography.body_medium),
        )
        .modifier(Modifier::new().width(Dp(44.0)));
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaPreferences {
    engine: State<usize>,
    scoring: State<DotaScoringWeights>,
    keys: [State<String>; 4],
    keys_from_environment: [bool; 4],
    alerts: [State<bool>; 10],
    neutral_tier: State<i32>,
    whitelist: State<Vec<String>>,
    voice: State<usize>,
    training: State<DotaTrainingPresentation>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaScoringWeights {
    weights: [f32; 6],
    minimum_matches: i32,
}

#[cfg(feature = "workflow-comparisons")]
impl Default for DotaScoringWeights {
    fn default() -> Self {
        Self {
            weights: [1.0, 1.0, 1.0, 1.0, 2.0, 0.5],
            minimum_matches: 50,
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
fn debounce_dota_update(
    pending: State<Option<compost_ui::Task>>,
    delay: std::time::Duration,
    action: impl FnOnce() + 'static,
) {
    let deadline = compost_ui::time::frame_time() + delay;
    drop(pending.with_mut(Option::take));
    let task = compost_ui::spawn_local(async move {
        compost_ui::time::sleep_until(deadline).await;
        action();
    });
    pending.set(Some(task));
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Default, PartialEq)]
struct DotaTrainingPresentation {
    last_trained: Option<String>,
    running: bool,
    logs: Vec<String>,
    error: Option<String>,
    on_start: Option<compost_ui::Callback>,
    on_cancel: Option<compost_ui::Callback>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, PartialEq)]
struct DotaAppError {
    id: u64,
    source: String,
    message: String,
    details: Option<String>,
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn halp_alert(#[prop(into)] title: String, message: String, dismiss: compost_ui::Callback) {
    compost_components::md3::dialog::dialog(dismiss.clone())
        .accessibility_label(title.clone())
        .content(move || {
            let message = message.clone();
            let dismiss = dismiss.clone();
            compost_components::md3::dialog::basic_dialog()
                .headline(title.clone())
                .content(move || {
                    text(message.clone());
                })
                .confirm_button(move || {
                    button().text().on_click_shared(dismiss.clone()).child(|| {
                        text("OK");
                    });
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_halp(
    caching: Option<DotaMatchCachingView>,
    on_stop_caching: Option<compost_ui::Callback>,
    detected_draft: Option<DotaDraftPresentation>,
    hero_facets: Option<dota_browser::HeroFacets>,
    draft_engine_error: Option<State<Option<&'static str>>>,
    capture_draft: Option<compost_ui::Callback>,
    clear_detected_draft: Option<compost_ui::Callback>,
    export_strategy_portraits: Option<compost_ui::Callback>,
    draft_position_changed: Option<compost_ui::CallbackWith<usize>>,
    draft_side_changed: Option<compost_ui::CallbackWith<bool>>,
    draft_role_tick: Option<compost_ui::CallbackWith<DotaUiSound>>,
    keys_from_environment: Option<[bool; 4]>,
    training: Option<State<DotaTrainingPresentation>>,
    status: Option<State<DotaStatusData>>,
    startup_error: Option<State<Option<String>>>,
    errors: Option<State<Vec<DotaAppError>>>,
    debug_log: Option<State<Vec<String>>>,
    debug_context: Option<State<Option<String>>>,
) {
    use compost_ui::modifier::{FocusModifierExt as _, ModifierCapabilityExt as _};

    let selected = remember(|| 0);
    let status = if let Some(status) = status {
        status
    } else {
        remember(DotaStatusData::snapshot)
    };
    let tab_before_debug = remember(|| None::<usize>);
    let fallback_focus = remember(compost_ui::FocusRequester::new).get();
    compost_ui::launch_once(async move {
        compost_ui::with_frame_time(|_| fallback_focus.request_focus()).await;
    });
    let hero = remember(|| None::<&'static str>);
    let hero_position_override = remember(|| None::<usize>);
    let hero_tab_instance = remember(|| 0_usize);
    let last_observed_hero = remember(|| None::<&'static str>);
    let auto_tab = remember(compost_compose_lib::AutoTabSwitchController::<DotaDraftRules>::new);
    let observed_hero = detected_draft.and_then(DotaDraftPresentation::displayed_hero);
    compost_ui::launch(observed_hero, async move {
        if observed_hero.is_some() && last_observed_hero.get() != observed_hero {
            last_observed_hero.set(observed_hero);
            hero.set(None);
            hero_position_override.set(None);
            if selected.get() == 1 {
                hero_tab_instance.with_mut(|instance| *instance = instance.wrapping_add(1));
            }
        }
    });
    let rules = detected_draft.and_then(|draft| draft.rules);
    if let Some(capture) = capture_draft {
        let limiter = remember(|| {
            compost_compose_lib::CooldownFunction::new(std::time::Duration::from_secs(1))
        });
        let draft_or_strategy =
            rules.is_some_and(|rules| rules.hero_selection || rules.strategy_time);
        compost_ui::launch((draft_or_strategy, capture), async move {
            while draft_or_strategy {
                if limiter
                    .with_mut(|limiter| limiter.should_trigger(compost_ui::time::frame_time()))
                {
                    capture.call();
                }
                compost_ui::time::delay(std::time::Duration::from_millis(100)).await;
            }
        });
    }
    compost_ui::launch(rules, async move {
        let Some(rules) = rules else {
            auto_tab.with_mut(|tabs| tabs.reset());
            return;
        };
        let destination = auto_tab.with_mut(|tabs| {
            tabs.select_on_change(rules, |rules| {
                if rules.pre_game || rules.game_in_progress {
                    Some(1)
                } else if rules.hero_selection {
                    Some(0)
                } else {
                    None
                }
            })
        });
        if destination.is_none()
            && rules.strategy_time
            && let Some(export) = export_strategy_portraits
        {
            export.call();
        }
        if let Some(destination) = destination
            && tab_before_debug.get().is_none()
        {
            if destination == 1 {
                hero.set(observed_hero);
                hero_position_override.set(None);
                hero_tab_instance.with_mut(|instance| *instance = instance.wrapping_add(1));
            }
            selected.set(destination);
        }
    });
    let position = remember(|| 1);
    if let Some(position_changed) = draft_position_changed {
        let current = position.get();
        compost_ui::launch(current, async move {
            position_changed.call(current);
        });
    }
    let preferences = DotaPreferences {
        engine: remember(|| 0),
        scoring: remember(DotaScoringWeights::default),
        keys: [
            remember(String::new),
            remember(String::new),
            remember(String::new),
            remember(String::new),
        ],
        keys_from_environment: keys_from_environment.unwrap_or_default(),
        alerts: [
            remember(|| true),
            remember(|| true),
            remember(|| true),
            remember(|| true),
            remember(|| true),
            remember(|| true),
            remember(|| true),
            remember(|| true),
            remember(|| true),
            remember(|| true),
        ],
        neutral_tier: remember(|| 3),
        whitelist: remember(Vec::new),
        voice: remember(|| 4),
        training: if let Some(training) = training {
            training
        } else {
            remember(DotaTrainingPresentation::default)
        },
    };
    let items = vec![
        compost_compose_lib::AppTab {
            title: Some("DRAFT".into()),
            icon: None,
        },
        compost_compose_lib::AppTab {
            title: Some("HERO".into()),
            icon: None,
        },
        compost_compose_lib::AppTab {
            title: Some("PATCH".into()),
            icon: None,
        },
        compost_compose_lib::AppTab {
            title: None,
            icon: Some(RenderSlot::new(|| {
                icon().painter(filled::SETTINGS_SVG);
            })),
        },
    ];
    let frame = Modifier::new()
        .fill_max_size()
        .focus_requester(fallback_focus)
        .focus_properties(compost_ui::FocusProperties::new().skip_traversal(true))
        .focusable()
        .push_keyboard_preview_input(dota_debug::DotaTabCycle {
            selected_tab: selected,
            tab_before_debug,
        })
        .push_keyboard_preview_input(dota_debug::DotaShortcuts {
            selected_tab: selected,
            tab_before_debug,
            fallback_focus,
        });
    compost_ui::provide_context(hero_facets.unwrap_or_default(), move || {
        boxed().modifier(frame).children(move || {
            let capture_draft = capture_draft.clone();
            let draft_side_changed = draft_side_changed.clone();
            let draft_role_tick = draft_role_tick.clone();
            compost_compose_lib::app_layout(
                items.clone(),
                selected.get(),
                move |index| {
                    if tab_before_debug.get().is_none() {
                        selected.set(index);
                    }
                },
                move |index| match index {
                    0 => {
                        dota_draft(
                            position,
                            preferences.engine,
                            move |(name, estimated_position)| {
                                hero.set(Some(name));
                                hero_position_override.set(estimated_position);
                                selected.set(1);
                                hero_tab_instance
                                    .with_mut(|instance| *instance = instance.wrapping_add(1));
                            },
                        )
                        .presentation_optional(detected_draft)
                        .engine_error_optional(draft_engine_error)
                        .on_capture(move || {
                            if let Some(clear) = clear_detected_draft {
                                clear.call();
                            }
                            if let Some(capture) = capture_draft {
                                capture.call();
                            }
                        })
                        .on_side_changed_optional(draft_side_changed.clone())
                        .on_role_tick_optional(draft_role_tick.clone());
                    }
                    1 => {
                        compost_ui::key(hero_tab_instance.get(), move || {
                            hero_browser_content()
                                .initial_hero_optional(hero.get())
                                .game_hero_optional(observed_hero)
                                .game_facet_optional(
                                    detected_draft.and_then(|draft| draft.game_facet),
                                )
                                .selected_position(
                                    hero_position_override
                                        .get()
                                        .unwrap_or_else(|| position.get()),
                                );
                        });
                    }
                    2 => {
                        column()
                            .modifier(Modifier::new().fill_max_size())
                            .children(|| {
                                halp_browser("https://www.dota2.com/patches")
                                    .modifier(Modifier::new().fill_max_width().weight(1.0));
                            });
                    }
                    _ => {
                        dota_status(preferences).data(status).has_detected_draft(
                            detected_draft.and_then(|draft| draft.observation).is_some(),
                        );
                    }
                },
            )
            .bottom_bar(move || {
                if let Some(view) = caching
                    && view.busy
                    && view.status != DotaMatchCachingStatus::Uninitialized
                {
                    dota_match_caching_status_bar(view).on_stop_optional(on_stop_caching.clone());
                }
            });
            if tab_before_debug.get().is_some() {
                dota_debug::dota_debug_overlay(debug_log.map(|log| log.get()).unwrap_or_default())
                    .context_optional(debug_context.and_then(|context| context.get()));
            }
            if let Some(errors) = errors
                && let Some(error) = errors.with(|queue| queue.first().cloned())
            {
                let mut message = format!("{}: {}", error.source, error.message);
                if let Some(details) = error.details.filter(|text| !text.trim().is_empty()) {
                    message.push_str("\n\n");
                    message.push_str(&details);
                }
                compost_ui::key(error.id, move || {
                    halp_alert("Error", message, move || {
                        errors.with_mut(|queue| queue.retain(|entry| entry.id != error.id));
                    });
                });
            }
        });
    });
    if let Some(error) = startup_error
        && let Some(message) = error.get()
    {
        halp_alert("Startup error", message, move || error.set(None));
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
enum DotaMatchCachingStatus {
    Uninitialized,
    Ready,
    LoadingFromFile,
    CachingFromSource,
    Stopping,
    Exporting,
    FetchComplete,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaMatchCachingView {
    status: DotaMatchCachingStatus,
    busy: bool,
    latest_match_id: Option<u64>,
    message: &'static str,
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_match_caching_status_bar(
    view: DotaMatchCachingView,
    on_stop: Option<compost_ui::Callback>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let theme = material.get();
    let scheme = theme.color_scheme;
    let message = if view.message.trim().is_empty() {
        match view.latest_match_id {
            Some(id) => format!("Caching matches...   Latest: {id}"),
            None => "Caching matches...".to_owned(),
        }
    } else {
        view.message.to_owned()
    };
    surface()
        .style(scheme.surface.into())
        .tonal_elevation(Dp(2.0))
        .modifier(Modifier::new().fill_max_width())
        .child(move || {
            let message = message.clone();
            let on_stop = on_stop.clone();
            row()
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .padding_symmetric(Dp(12.0), Dp(8.0)),
                )
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    let message = message.clone();
                    row()
                        .modifier(Modifier::new().weight(1.0))
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            if view.busy {
                                compost_components::md3::progress::circular_progress_indicator()
                                    .diameter(Dp(24.0))
                                    .stroke_width(Dp(2.0));
                                spacer().modifier(Modifier::new().width(Dp(10.0)));
                            }
                            text(message.clone())
                                .style(theme.typography.body_small)
                                .color(scheme.on_surface)
                                .single_line(true);
                        });
                    spacer().modifier(Modifier::new().width(Dp(12.0)));
                    if view.status == DotaMatchCachingStatus::FetchComplete {
                        button()
                            .enabled(false)
                            .disabled_container_color(scheme.primary)
                            .disabled_content_color(scheme.on_primary)
                            .child(|| {
                                text("Done");
                            });
                    } else if view.status != DotaMatchCachingStatus::Uninitialized {
                        button()
                            .enabled(view.status == DotaMatchCachingStatus::CachingFromSource)
                            .on_click_optional(on_stop.clone())
                            .child(move || {
                                text(if view.status == DotaMatchCachingStatus::Stopping {
                                    "Stopping..."
                                } else {
                                    "Stop"
                                });
                            });
                    }
                });
        });
}

#[path = "compose_workflow_dota_browser.rs"]
mod dota_browser;
use dota_browser::halp_browser;

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Default, PartialEq)]
struct DotaStatusData {
    gsi: DotaGsiStatus,
    heroes_loading: bool,
    heroes_cached_at: Option<String>,
    heroes_error: Option<String>,
    patch_loading: bool,
    patch: Option<DotaStatusPatch>,
    patch_error: Option<String>,
    portrait_export_running: bool,
    portrait_export_result: Option<String>,
    portrait_export_error: Option<String>,
    matches: DotaMatchDataView,
    refresh_heroes: Option<compost_ui::CallbackWith<Option<String>>>,
    refresh_patch: Option<compost_ui::CallbackWith<compost_ui::Callback>>,
    export_portraits: Option<
        compost_ui::CallbackWith<compost_ui::CallbackWith<Result<DotaPortraitExport, String>>>,
    >,
    initialize_matches: Option<compost_ui::Callback>,
    fetch_matches: Option<compost_ui::Callback>,
    clear_matches: Option<compost_ui::Callback>,
    export_matches: Option<compost_ui::Callback>,
    alerts: DotaAlertSettings,
}

#[cfg(feature = "workflow-comparisons")]
impl DotaStatusData {
    fn snapshot() -> Self {
        let (port, config_path, matches, patch, released, cached, heroes_cached) =
            include!("../assets/halp/dota-status.rs");
        Self {
            gsi: DotaGsiStatus {
                running_port: Some(port),
                config: DotaGsiConfig::Installed,
                config_path: Some(config_path.into()),
                ..Default::default()
            },
            heroes_cached_at: Some(heroes_cached.into()),
            patch: Some(DotaStatusPatch {
                name: patch.into(),
                released_at: released.into(),
                cached_at: Some(cached.into()),
            }),
            matches: DotaMatchDataView {
                match_count: Some(matches),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Default, PartialEq)]
struct DotaAlertSettings {
    in_game: bool,
    clock_time: Option<i32>,
    configured: Option<[Option<State<bool>>; 13]>,
    first_engine_has_no_ml_analysis: bool,
    test_tts: Option<
        compost_ui::CallbackWith<(DotaTtsTest, compost_ui::CallbackWith<Result<(), String>>)>,
    >,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
enum DotaTtsTest {
    AnalyzeLane,
    ExampleDraft,
    Speak(&'static str),
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Default, PartialEq)]
struct DotaGsiStatus {
    running_port: Option<u16>,
    connection: String,
    config: DotaGsiConfig,
    config_path: Option<String>,
    check_config: Option<compost_ui::Callback>,
    install_config: Option<compost_ui::Callback>,
    open_config_directory: Option<compost_ui::Callback>,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, Default, PartialEq)]
enum DotaGsiConfig {
    #[default]
    NotChecked,
    Installed,
    FileNotFound,
    Invalid,
    DirectoryNotFound,
    InstallFailed,
}

#[cfg(feature = "workflow-comparisons")]
impl DotaGsiConfig {
    fn label(self) -> &'static str {
        match self {
            Self::NotChecked => "Not Checked",
            Self::Installed => "Installed",
            Self::FileNotFound => "File Not Found",
            Self::Invalid => "Invalid",
            Self::DirectoryNotFound => "Directory Not Found",
            Self::InstallFailed => "Install Failed",
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
fn check_dota_gsi_config(data: State<DotaStatusData>) {
    if let Some(check) = data.with(|data| data.gsi.check_config.clone()) {
        check.call();
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, PartialEq)]
struct DotaPortraitExport {
    output_directory: String,
    matched: usize,
    unmatched: usize,
    skipped_empty: usize,
    skipped_out_of_bounds: usize,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, PartialEq)]
struct DotaStatusPatch {
    name: String,
    released_at: String,
    cached_at: Option<String>,
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_status(
    preferences: DotaPreferences,
    data: Option<State<DotaStatusData>>,
    has_detected_draft: Option<bool>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let scroll = remember(ScrollableController::new);
    let data = if let Some(data) = data {
        data
    } else {
        remember(DotaStatusData::snapshot)
    };
    boxed()
        .modifier(Modifier::new().fill_max_size().vertical_scroll(scroll))
        .children(move || {
            column()
                .modifier(
                    Modifier::new()
                        .size_in(None, Some(Dp(800.0)), None, None)
                        .fill_max_width()
                        .align(Alignment::TopCenter)
                        .padding_all(Dp(16.0)),
                )
                .children(move || {
                    let scheme = material.with(|theme| theme.color_scheme.clone());
                    row().modifier(Modifier::new().fill_max_width()).main_axis_alignment(MainAxisAlignment::SpaceBetween).cross_axis_alignment(CrossAxisAlignment::Center).children(move || {
                        text("Status").style(material.with(|theme| theme.typography.title_large.clone()));
                        icon_button()
                            .variant(compost_components::md3::icon_button::IconButtonVariant::Standard)
                            .content_color(scheme.on_surface)
                            .accessibility_label("Refresh Status")
                            .icon(filled::REFRESH_SVG)
                            .on_click(move || check_dota_gsi_config(data));
                    });
                    spacer().modifier(Modifier::new().height(Dp(8.0)));
                    let error = scheme.error;
                    let gsi = data.with(|data| data.gsi.clone());
                    let running = gsi.running_port.is_some();
                    let green = srgb(0x18, 0xb8, 0x1f);
                    let server_color = if running { green } else { error };
                    let server_icon = compost_ui::RenderSlot::new(move || {
                        icon().painter(if running { filled::CHECK_CIRCLE_SVG } else { filled::ERROR_SVG })
                            .size(Dp(16.0)).tint(server_color);
                    });
                    let connection = if gsi.connection.is_empty() {
                        gsi.running_port.map(|port| format!("Listening on port {port}")).unwrap_or_else(|| "Stopped".into())
                    } else {
                        gsi.connection
                    };
                    let config_color = match gsi.config {
                        DotaGsiConfig::Installed => green,
                        DotaGsiConfig::NotChecked => scheme.on_surface_variant,
                        _ => error,
                    };
                    let config_icon = match gsi.config {
                        DotaGsiConfig::Installed => Some(filled::FILE_OPEN_SVG),
                        DotaGsiConfig::FileNotFound => Some(filled::ADD_SVG),
                        DotaGsiConfig::NotChecked => Some(filled::REFRESH_SVG),
                        _ => None,
                    };
                    let config_icon = if let Some(painter) = config_icon {
                        let description = gsi.config_path.filter(|_| gsi.config != DotaGsiConfig::NotChecked);
                        Some(compost_ui::RenderSlot::new(move || {
                            let modifier = if let Some(description) = description.clone() {
                                Modifier::new().semantics(compost_foundation::modifier::SemanticsArgs {
                                    role: Some(compost_ui::accesskit::Role::Image),
                                    label: Some(description),
                                    ..Default::default()
                                })
                            } else {
                                Modifier::new()
                            };
                            boxed().modifier(modifier).children(move || {
                                icon().painter(painter).size(Dp(16.0)).tint(config_color);
                            });
                        }))
                    } else {
                        None
                    };
                    let activate_config = compost_ui::Callback::new(move || {
                        let (config, action) = data.with(|data| {
                            let gsi = &data.gsi;
                            let action = match gsi.config {
                                DotaGsiConfig::FileNotFound => gsi.install_config.clone(),
                                DotaGsiConfig::Installed => gsi.open_config_directory.clone(),
                                _ => None,
                            };
                            (gsi.config, action)
                        });
                        if let Some(action) = action {
                            action.call();
                        } else if config == DotaGsiConfig::NotChecked {
                            check_dota_gsi_config(data);
                        }
                    });
                    let (heroes_loading, heroes_failed, current_patch, match_status) = data.with(|data| {
                        (data.heroes_loading, data.heroes_error.is_some(), data.patch.as_ref().map(|patch| patch.name.clone()), data.matches.status_text())
                    });
                    let hero_status = if heroes_loading {
                        "Loading...".into()
                    } else if heroes_failed {
                        "Error".into()
                    } else {
                        format!("{} loaded", dota_fixture_hero_count())
                    };
                    let status = [
                        ("GSI Server", connection, Some(server_color), Some(server_icon), None),
                        ("GSI Config", gsi.config.label().into(), Some(config_color), config_icon, Some(activate_config)),
                        ("Heroes", hero_status, heroes_failed.then_some(error), None, None),
                        ("Matches", match_status, None, None, None),
                        ("Current Patch", current_patch.unwrap_or_else(|| "Unknown".into()), None, None, None),
                    ];
                    compost_compose_lib::status_dashboard(
                        status.map(|(label, value, color, icon, activate)| compost_compose_lib::StatusItem {
                            label: label.into(),
                            value,
                            icon,
                            activate,
                            color,
                        })
                        .to_vec(),
                    ).modifier(Modifier::new().padding(compost_ui::Insets::new(Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(16.0))));
                    spacer().modifier(Modifier::new().height(Dp(12.0)));
                    horizontal_divider().modifier(Modifier::new().padding(compost_ui::Insets::symmetric(
                        Dp::ZERO, Dp(16.0),
                    )));
                    dota_preferences_section(preferences);
                    dota_service_settings(preferences, data, has_detected_draft.unwrap_or(false));
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_preferences_section(preferences: DotaPreferences) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            let theme = material.get();
            text("Preferences").style(theme.typography.title_large);
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            text(format!(
                "Preferences are stored in {}",
                preferences_path(".dotahalp").display()
            ))
            .style(theme.typography.body_small)
            .color(theme.color_scheme.on_surface_variant);
            spacer().modifier(Modifier::new().height(Dp(12.0)));
            text("Drafting Engine").style(theme.typography.title_medium);
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            settings_choice(
                "Engine",
                [
                    "ML Evaluator V2",
                    "Role-Based Meta (STRATZ)",
                    "Naive Role-Facet Meta Engine (NRFME)",
                ]
                .map(String::from)
                .to_vec(),
                preferences.engine,
            );
            if preferences.engine.get() == 0 {
                settings_divider();
                dota_evaluator_settings(preferences.scoring, preferences.training);
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_evaluator_settings(
    scoring: State<DotaScoringWeights>,
    training: State<DotaTrainingPresentation>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let weights = [
        remember(|| scoring.get().weights[0]),
        remember(|| scoring.get().weights[1]),
        remember(|| scoring.get().weights[2]),
        remember(|| scoring.get().weights[3]),
        remember(|| scoring.get().weights[4]),
        remember(|| scoring.get().weights[5]),
    ];
    let minimum_matches = remember(|| scoring.get().minimum_matches);
    let initial_match_text = remember(|| minimum_matches.get().to_string()).get();
    let pending = remember(|| None::<compost_ui::Task>);
    let save = compost_ui::Callback::new(move || {
        let snapshot = DotaScoringWeights {
            weights: weights.map(|weight| weight.get()),
            minimum_matches: minimum_matches.get(),
        };
        debounce_dota_update(pending, std::time::Duration::from_millis(300), move || {
            scoring.set_if_changed(snapshot);
        });
    });

    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            text("ML Evaluator V2 Settings").style(material.with(|theme| theme.typography.title_large.clone()));
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            text("Adjust scoring component weights to tune hero suggestions")
                .style(material.with(|theme| theme.typography.body_small.clone()))
                .color(material.with(|theme| theme.color_scheme.on_surface_variant));
            spacer().modifier(Modifier::new().height(Dp(16.0)));
            for (index, (label, maximum, help)) in [
                ("Synergy Weight", 3.0, "How much to value heroes that work well with your team"),
                ("Counter Weight", 3.0, "How much to value heroes that counter the enemy team"),
                ("Radiant/Dire Bias Weight", 3.0, "How much to consider side advantage (Radiant vs Dire)"),
                ("Position Bias Weight", 3.0, "How much to consider position-specific hero strength"),
                ("Empirical Win Rate Weight", 5.0, "How much to trust real match data vs ML model (higher = more conservative)"),
                ("Draft Size Scaling", 1.0, "How much synergy/counter scale with draft size (0 = no scaling, 1 = full scaling from 0 on first pick)"),
            ].into_iter().enumerate() {
                if index != 0 {
                    spacer().modifier(Modifier::new().height(Dp(12.0)));
                }
                dota_weight_slider(label, maximum, help, weights[index]).on_weight_changed_shared(save);
            }
            spacer().modifier(Modifier::new().height(Dp(16.0)));
            text_field().outlined().label("Minimum Match Count for Empirical Data")
                .accessibility_label("Minimum Match Count for Empirical Data")
                .line_limit(compost_components::md3::text_field::TextFieldLineLimit::SingleLine)
                .ime_purpose(compost_ui::winit::window::ImePurpose::Number)
                .initial_text(initial_match_text.clone())
                .on_change(move |value| {
                    if let Ok(count) = value.parse::<i32>() && count >= 0 {
                        minimum_matches.set_if_changed(count);
                        save.call();
                    }
                    value
                })
                .supporting_text(move || {
                    text("Heroes with fewer matches than this use ML model only").style(material.with(|theme| theme.typography.body_small.clone()));
                })
                .modifier(Modifier::new().fill_max_width());
            settings_divider();
            training_settings(training);
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_weight_slider(
    #[prop(into)] label: String,
    maximum: f32,
    #[prop(into)] description: String,
    weight: State<f32>,
    on_weight_changed: Option<compost_ui::Callback>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    column().children(move || {
        let caption = label.clone();
        row()
            .modifier(Modifier::new().fill_max_width())
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                text(caption.clone())
                    .style(material.with(|theme| theme.typography.body_medium.clone()));
                dota_weight_value(weight);
            });
        slider(weight)
            .value_range(0.0..=maximum)
            .modifier(Modifier::new().fill_max_width())
            .accessibility_label(label.clone())
            .on_change(move |next| {
                weight.set(next);
                if let Some(changed) = on_weight_changed {
                    changed.call();
                }
            });
        text(description.clone())
            .style(material.with(|theme| theme.typography.body_small.clone()))
            .color(material.with(|theme| theme.color_scheme.on_surface_variant));
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_weight_value(weight: State<f32>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    text(format!("{:.2}", weight.get()))
        .style(material.with(|theme| theme.typography.body_small.clone()));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn settings_choice(
    #[prop(into)] label: String,
    options: Vec<String>,
    selected: State<usize>,
    line_limit: Option<compost_components::md3::text_field::TextFieldLineLimit>,
) {
    let value = options.get(selected.get()).cloned().unwrap_or_default();
    compost_compose_lib::exposed_dropdown(label, value)
        .menu_content(move |scope| {
            for (index, option) in options.iter().enumerate() {
                compost_components::md3::menus::menu_item()
                    .menu(scope)
                    .label(option.clone())
                    .close_on_click(true)
                    .on_click(move || selected.set(index));
            }
        })
        .line_limit_optional(line_limit);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn training_settings(training: State<DotaTrainingPresentation>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let open = remember(|| false);
    row()
        .modifier(Modifier::new().fill_max_width())
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            column().children(move || {
                let theme = material.get();
                let status = training.with(|training| {
                    format!(
                        "Last trained: {}",
                        training.last_trained.as_deref().unwrap_or("Not loaded")
                    )
                });
                text("Model").style(theme.typography.title_medium);
                text(status)
                    .style(theme.typography.body_small)
                    .color(theme.color_scheme.on_surface_variant);
            });
            button()
                .on_click(move || {
                    open.set(true);
                    compost_ui::focus::defer_keyboard_until_layout();
                })
                .child(|| {
                    text("Train Model");
                });
        });
    if open.get() {
        dota_training_dialog(training, open);
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_training_dialog(training: State<DotaTrainingPresentation>, open: State<bool>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let log_scroll = remember(ScrollableController::new);
    let log_count = training.with(|training| training.logs.len());
    compost_ui::launch(log_count, async move {
        compost_ui::with_frame_time(|_| ()).await;
        log_scroll.with_mut(|scroll| {
            let bottom = scroll.scroll_extent().height;
            scroll.set_scroll_position(compost_ui::PxPosition::new(compost_ui::Px::ZERO, -bottom));
        });
    });
    let dismiss = compost_ui::Callback::new(move || {
        if !training.with(|training| training.running) {
            open.set(false);
            compost_ui::focus::defer_keyboard_until_layout();
        }
    });
    compost_components::md3::dialog::dialog(dismiss.clone())
        .accessibility_label("Train Model")
        .content(move || {
            let dismiss = dismiss.clone();
            compost_components::md3::dialog::basic_dialog()
                .headline("Train Model")
                .content(move || {
                    column().modifier(Modifier::new().fill_max_width()).children(move || {
                        let theme = material.get();
                        let (running, error, logs) = training.with(|training| {
                            (training.running, training.error.clone(), training.logs.join("\n"))
                        });
                        if running {
                            row().cross_axis_alignment(CrossAxisAlignment::Center).children(move || {
                                compost_components::md3::progress::circular_progress_indicator()
                                    .diameter(Dp(16.0))
                                    .stroke_width(Dp(2.0));
                                spacer().modifier(Modifier::new().width(Dp(8.0)));
                                text("Training in progress…").style(theme.typography.body_small);
                            });
                            spacer().modifier(Modifier::new().height(Dp(8.0)));
                        }
                        if let Some(error) = error {
                            text(format!("Error: {error}"))
                                .style(theme.typography.body_small)
                                .color(theme.color_scheme.error);
                            spacer().modifier(Modifier::new().height(Dp(8.0)));
                        }
                        let mut style = theme.typography.body_small;
                        style.font_family = Some("monospace");
                        let logs = if logs.is_empty() { "(no output yet)".into() } else { logs };
                        boxed().modifier(
                            Modifier::new()
                                .fill_max_width()
                                .size_in(None, None, Some(Dp(120.0)), Some(Dp(320.0)))
                                .border(Dp(1.0), theme.color_scheme.outline_variant)
                                .background(theme.color_scheme.surface_variant)
                                .padding_all(Dp(8.0))
                                .vertical_scroll(log_scroll),
                        ).children(move || { text(logs.clone()).style(style); });
                    });
                })
                .confirm_button(move || {
                    let dismiss = dismiss.clone();
                    row().item_spacing(Dp(8.0)).children(move || {
                        let (running, can_start) = training.with(|training| {
                            (training.running, training.logs.is_empty() && training.error.is_none())
                        });
                        if running {
                            button().text()
                                .on_click(move || {
                                    if let Some(cancel) = training.with(|training| training.on_cancel.clone()) {
                                        cancel.call();
                                    }
                                })
                                .child(|| { text("Cancel"); });
                        } else if can_start {
                            button()
                                .on_click(move || {
                                    if let Some(start) = training.with(|training| training.on_start.clone()) {
                                        start.call();
                                    }
                                })
                                .child(|| { text("Start"); });
                        }
                        button().text().enabled(!running).on_click_shared(dismiss.clone())
                            .child(|| { text("Close"); });
                    });
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn settings_divider() {
    spacer().modifier(Modifier::new().height(Dp(16.0)));
    horizontal_divider();
    spacer().modifier(Modifier::new().height(Dp(16.0)));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_service_settings(
    preferences: DotaPreferences,
    data: State<DotaStatusData>,
    has_detected_draft: bool,
) {
    horizontal_divider()
        .modifier(Modifier::new().padding(compost_ui::Insets::symmetric(Dp::ZERO, Dp(16.0))));
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            dota_api_keys(preferences.keys, preferences.keys_from_environment);
        });
    horizontal_divider()
        .modifier(Modifier::new().padding(compost_ui::Insets::symmetric(Dp::ZERO, Dp(16.0))));
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            dota_alert_settings(
                preferences,
                data.with(|status| status.alerts.clone()),
                has_detected_draft,
            );
        });
    horizontal_divider()
        .modifier(Modifier::new().padding(compost_ui::Insets::symmetric(Dp::ZERO, Dp(16.0))));
    dota_data_settings(data);
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_api_keys(keys: [State<String>; 4], keys_from_environment: [bool; 4]) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let typography = material.with(|theme| theme.typography.clone());
    let scheme = material.with(|theme| theme.color_scheme.clone());
    text("API Keys").style(typography.title_large.clone());
    spacer().modifier(Modifier::new().height(Dp(8.0)));
    let path = preferences_path(".dotahalp").with_file_name("api-keys.properties");
    text(format!("API keys are stored in {}", path.display()))
        .style(typography.body_small.clone())
        .color(scheme.on_surface_variant);
    text("Environment variables take precedence over stored values")
        .style(typography.body_small.clone())
        .color(scheme.on_surface_variant);
    spacer().modifier(Modifier::new().height(Dp(12.0)));
    for (index, (label, placeholder, link, environment_name)) in [
        (
            "STRATZ API Key(s)",
            "Enter STRATZ API key (comma-separated for multiple keys)",
            "https://stratz.com/api",
            "STRATZ_API_KEY",
        ),
        (
            "OpenDota API Key",
            "Enter OpenDota API key (optional)",
            "https://www.opendota.com/api-keys",
            "OPENDOTA_API_KEY",
        ),
        (
            "OpenAI API Key",
            "Enter OpenAI API key (for GPT-5-nano and TTS)",
            "https://platform.openai.com/api-keys",
            "OPENAI_API_KEY",
        ),
        (
            "Steam API Key",
            "Enter Steam API key (optional)",
            "https://steamcommunity.com/dev/apikey",
            "STEAM_API_KEY",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let visible = remember(|| false);
        let key = keys[index];
        let draft = remember(|| key.get());
        let pending = remember(|| None::<compost_ui::Task>);
        let overridden = keys_from_environment[index];
        let link_interaction = remember(InteractionState::new);
        let link_ripple = remember(RippleState::new);
        if index != 0 {
            spacer().modifier(Modifier::new().height(Dp(8.0)));
        }
        text_field()
            .outlined()
            .enabled(!overridden)
            .line_limit(compost_components::md3::text_field::TextFieldLineLimit::SingleLine)
            .label(label)
            .accessibility_label(label)
            .placeholder(placeholder)
            .initial_text(draft.get())
            .on_change(move |value| {
                let trimmed = value.trim().to_owned();
                draft.set_if_changed(trimmed.clone());
                let candidate = trimmed.clone();
                debounce_dota_update(pending, std::time::Duration::from_millis(500), move || {
                    key.set_if_changed(candidate);
                });
                trimmed
            })
            .obfuscation_char_optional((!visible.get()).then_some('\u{2022}'))
            .ime_purpose(compost_ui::winit::window::ImePurpose::Password)
            .trailing_icon(move || {
                icon_button()
                    .variant(compost_components::md3::icon_button::IconButtonVariant::Standard)
                    .icon(if visible.get() {
                        filled::VISIBILITY_SVG
                    } else {
                        filled::VISIBILITY_OFF_SVG
                    })
                    .accessibility_label(if visible.get() {
                        "Hide key"
                    } else {
                        "Show key"
                    })
                    .on_click(move || visible.set(!visible.get()));
            })
            .modifier(Modifier::new().fill_max_width().height(Dp(80.0)))
            .supporting_text(move || {
                if overridden {
                    text(format!(
                        "Overridden by {environment_name} environment variable"
                    ));
                } else if draft.with(String::is_empty) {
                    let free = if index < 2 { "free " } else { "" };
                    text(format!("Get your {free}API key at {link}"))
                        .color(scheme.primary)
                        .modifier(
                            Modifier::new()
                                .clickable(material_click_args(
                                    compost_ui::Callback::new(move || {
                                        compost_platform::window::open_external_url(link);
                                    }),
                                    link_interaction,
                                    link_ripple,
                                ))
                                .ripple_indication(
                                    link_interaction,
                                    link_ripple,
                                    scheme.on_surface,
                                ),
                        );
                } else if index == 2 {
                    text("Required for AI lane analysis and TTS alerts");
                }
            });
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_alert_settings(
    preferences: DotaPreferences,
    alerts: DotaAlertSettings,
    has_detected_draft: bool,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let theme = material.get();
    let typography = theme.typography;
    let scheme = theme.color_scheme;
    text("Game Alerts (Audio Only)").style(typography.title_large.clone());
    spacer().modifier(Modifier::new().height(Dp(8.0)));
    let game_time = match (alerts.in_game, alerts.clock_time) {
        (true, Some(time)) => format!("{:0>2}:{:0>2}", time / 60, time % 60),
        _ => "Not in game".to_owned(),
    };
    text(format!(
        "Configure in-game audio alerts. Game time: {game_time}"
    ))
    .style(typography.body_medium.clone())
    .color(scheme.on_surface_variant);
    spacer().modifier(Modifier::new().height(Dp(16.0)));
    for (index, (name, description)) in [
        (
            "Rune Spawn (Mid)",
            "15s before 6/8/10/12/14/16 min rune spawns",
        ),
        (
            "Rune Spawn (Support)",
            "30s before 6/8/10/12 min rune spawns",
        ),
        (
            "Early Rune Spawn (Mid)",
            "15s before 2/4 min rune spawns (bottle or whitelist heroes)",
        ),
        (
            "Wisdom Spawn (Early Game)",
            "20s before 7/14 min wisdom spawns",
        ),
        (
            "Wisdom Spawn (Late Game)",
            "30s before every 7 min wisdom spawns from 21 min",
        ),
        (
            "Wisdom Spawn Micro",
            "5s micro reminder before wisdom spawns (21+ min)",
        ),
        (
            "Stack Reminder",
            "15s before every minute mark (sound only)",
        ),
        ("Lotus Spawn", "10s before 3/6/9 min lotus spawns"),
        (
            "Neutral Tier Available",
            "When neutral items become available (configurable tier)",
        ),
        ("Tormentor Spawn", "30s before 20 min first tormentor spawn"),
        (
            "Tormentor Spawn (Later)",
            "Later tormentor spawn reminders (future)",
        ),
        ("Roshan Timer", "Roshan respawn timer (future)"),
        ("Aegis Timer", "Aegis expiration timer (future)"),
    ]
    .into_iter()
    .enumerate()
    {
        let configured = match alerts.configured {
            Some(configured) => configured[index],
            None => preferences.alerts.get(index).copied(),
        };
        let Some(enabled) = configured else { continue };
        if index >= preferences.alerts.len() && !enabled.get() {
            continue;
        }
        row()
            .modifier(
                Modifier::new()
                    .fill_max_width()
                    .padding_symmetric(Dp::ZERO, Dp(4.0)),
            )
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(move || {
                column()
                    .modifier(Modifier::new().weight(1.0))
                    .children(move || {
                        text(name)
                            .style(material.with(|theme| theme.typography.body_medium.clone()));
                        text(description)
                            .style(material.with(|theme| theme.typography.body_small.clone()))
                            .color(material.with(|theme| theme.color_scheme.on_surface_variant));
                    });
                switch(enabled.get())
                    .accessibility_label(name)
                    .on_toggle(move |next| enabled.set(next));
            });
    }
    spacer().modifier(Modifier::new().height(Dp(16.0)));
    if alerts
        .configured
        .is_none_or(|configured| configured[8].is_some())
    {
        dota_neutral_item_tier(preferences.neutral_tier);
    }
    spacer().modifier(Modifier::new().height(Dp(16.0)));
    dota_rune_whitelist(preferences.whitelist);
    spacer().modifier(Modifier::new().height(Dp(16.0)));
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            text("Text-to-Speech Voice")
                .style(material.with(|theme| theme.typography.title_medium.clone()));
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            settings_choice(
                "Selected Voice",
                ["Alloy", "Echo", "Fable", "Onyx", "Nova", "Shimmer"]
                    .map(String::from)
                    .to_vec(),
                preferences.voice,
            )
            .line_limit(compost_components::md3::text_field::TextFieldLineLimit::MultiLine);
        });
    spacer().modifier(Modifier::new().height(Dp(8.0)));
    let has_openai_key = remember(|| preferences.keys[2].with(|key| !key.is_empty())).get();
    let testing = remember(|| false);
    let test_result = remember(|| None::<String>);
    let request = match (has_detected_draft, !alerts.first_engine_has_no_ml_analysis) {
        (true, true) => Some(DotaTtsTest::AnalyzeLane),
        (true, false) => None,
        (false, true) => Some(DotaTtsTest::ExampleDraft),
        (false, false) => Some(DotaTtsTest::Speak(
            "Testing text to speech. If you hear this, it's working!",
        )),
    };
    let pending_request = remember(|| None::<DotaTtsTest>);
    let finish_test = compost_ui::CallbackWith::new(move |result: Result<(), String>| {
        let last = pending_request.with_mut(Option::take);
        let message = match (result, last) {
            (Err(error), _) => Some(format!("✗ TTS test failed: {error}")),
            (Ok(()), Some(DotaTtsTest::Speak(_))) => Some("✓ TTS test successful".into()),
            _ => None,
        };
        test_result.set(message);
        testing.set(false);
    });
    row()
        .modifier(Modifier::new().fill_max_width())
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let running = testing.get();
            button()
                .enabled(has_openai_key && !running)
                .on_click(move || {
                    testing.set(true);
                    test_result.set(None);
                    pending_request.set(request);
                    match (request, alerts.test_tts) {
                        (Some(request), Some(test)) => test.call((request, finish_test)),
                        _ => {
                            pending_request.set(None);
                            testing.set(false);
                        }
                    }
                })
                .child(move || {
                    if running {
                        compost_components::md3::progress::circular_progress_indicator()
                            .diameter(Dp(16.0))
                            .stroke_width(Dp(2.0));
                        spacer().modifier(Modifier::new().width(Dp(8.0)));
                    }
                    text("Test TTS");
                });
            if let Some(result) = test_result.get() {
                text(result.clone())
                    .style(material.with(|theme| theme.typography.body_small.clone()))
                    .color(if result.starts_with('✓') {
                        scheme.primary
                    } else {
                        scheme.error
                    });
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_neutral_item_tier(selected_tier: State<i32>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let accent = material.with(|theme| theme.color_scheme.primary);
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            text("Neutral Item Alert Tier")
                .style(material.with(|theme| theme.typography.title_medium.clone()));
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            row()
                .modifier(Modifier::new().fill_max_width())
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .children(move || {
                    for tier in [3, 4, 5] {
                        let item = button()
                            .modifier(
                                Modifier::new()
                                    .weight(1.0)
                                    .padding_symmetric(Dp(4.0), Dp::ZERO),
                            )
                            .on_click(move || selected_tier.set(tier))
                            .child(move || {
                                text(format!("Tier {tier}"));
                            });
                        if selected_tier.get() != tier {
                            item.color(Color::TRANSPARENT).content_color(accent);
                        }
                    }
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_rune_whitelist(whitelist: State<Vec<String>>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    use compost_components::md3::{
        chip::chip,
        menus::{MenuController, menu_anchor, menu_item},
    };

    let menu = remember(MenuController::default);
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            let theme = material.get();
            text("Early Rune Hero Whitelist (2/4 min)").style(theme.typography.title_medium);
            spacer().modifier(Modifier::new().height(Dp(4.0)));
            text("Heroes that get early rune alerts even without bottle")
                .style(theme.typography.body_small)
                .color(theme.color_scheme.on_surface_variant);
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            let selected = whitelist.get();
            let mut available: Vec<_> = HERO_GROUPS
                .iter()
                .flat_map(|(_, group)| group.iter().map(|(name, _)| *name))
                .filter(|name| !selected.iter().any(|entry| entry == name))
                .collect();
            available.sort_unstable();
            flow_row()
                .modifier(Modifier::new().fill_max_width())
                .item_spacing(Dp(4.0))
                .children(move || {
                    for name in &selected {
                        if !HERO_GROUPS
                            .iter()
                            .any(|(_, group)| group.iter().any(|(hero, _)| *hero == name))
                        {
                            continue;
                        }
                        let name = name.clone();
                        chip()
                            .assist(name.clone())
                            .trailing_content(|| {
                                icon()
                                    .painter(filled::CLOSE_SVG)
                                    .content_description("Remove")
                                    .size(Dp(16.0));
                            })
                            .on_click(move || {
                                whitelist
                                    .with_mut(|entries| entries.retain(|entry| entry != &name));
                            });
                    }
                });
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            menu_anchor()
                .modifier(Modifier::new().fill_max_width())
                .controller(menu)
                .max_height(Dp(400.0).into())
                .anchor_content(move || {
                    button()
                        .on_click(move || menu.with_mut(MenuController::open))
                        .child(|| {
                            icon().painter(filled::ADD_SVG);
                            spacer().modifier(Modifier::new().width(Dp(8.0)));
                            text("Add Hero");
                        });
                })
                .menu_content(move |scope| {
                    for &name in &available {
                        menu_item()
                            .menu(scope)
                            .label(name)
                            .close_on_click(true)
                            .on_click(move || {
                                if !whitelist
                                    .with(|entries| entries.iter().any(|entry| entry == name))
                                {
                                    whitelist.with_mut(|entries| entries.push(name.into()));
                                }
                            });
                    }
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_data_settings(data: State<DotaStatusData>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let previous_patch = remember(|| None::<String>);
    let patch_refreshed = compost_ui::Callback::new(move || {
        let (patch, refresh) = data.with(|data| {
            (
                data.patch.as_ref().map(|patch| patch.name.clone()),
                data.refresh_heroes,
            )
        });
        if patch.is_some()
            && patch != previous_patch.get()
            && let Some(refresh) = refresh
        {
            refresh.call(patch);
        }
    });
    let export_finished = compost_ui::CallbackWith::new(
        move |result: Result<DotaPortraitExport, String>| {
            data.with_mut(|data| {
            data.portrait_export_running = false;
            match result {
                Ok(export) => data.portrait_export_result = Some(format!(
                    "Saved to: {}\nMatched: {}\nUnmatched: {}\nSkipped empty: {}\nSkipped out of bounds: {}",
                    export.output_directory, export.matched, export.unmatched, export.skipped_empty, export.skipped_out_of_bounds,
                )),
                Err(error) => data.portrait_export_error = Some(error),
            }
        });
        },
    );
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            text("Data").style(material.with(|theme| theme.typography.title_large.clone()));
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            row()
                .modifier(Modifier::new().fill_max_width())
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    column()
                        .modifier(Modifier::new().weight(1.0))
                        .children(move || {
                            text(format!("Heroes loaded: {}", dota_fixture_hero_count()));
                            if let Some(timestamp) = data.with(|data| data.heroes_cached_at.clone())
                            {
                                text(format!("Cached: {timestamp}"))
                                    .style(
                                        material.with(|theme| theme.typography.body_small.clone()),
                                    )
                                    .color(
                                        material
                                            .with(|theme| theme.color_scheme.on_surface_variant),
                                    );
                            }
                        });
                    dota_data_refresh(data.with(|data| data.heroes_loading), move || {
                        let (patch, refresh) = data.with(|data| {
                            (
                                data.patch.as_ref().map(|patch| patch.name.clone()),
                                data.refresh_heroes,
                            )
                        });
                        if let Some(refresh) = refresh {
                            refresh.call(patch);
                        }
                    });
                });
            if let Some(error) = data.with(|data| data.heroes_error.clone()) {
                dota_data_dialog("Error fetching heroes", error, move || {
                    data.with_mut(|data| data.heroes_error = None);
                })
                .scroll_details(true);
            }
            spacer().modifier(Modifier::new().height(Dp(12.0)));
            row()
                .modifier(Modifier::new().fill_max_width())
                .main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    column().modifier(Modifier::new().weight(1.0)).children(move || {
                        text("Visual");
                        text("Export currently visible hero mini portraits from the screen capture")
                            .style(material.with(|theme| theme.typography.body_small.clone()))
                            .color(material.with(|theme| theme.color_scheme.on_surface_variant));
                    });
                    let running = data.with(|data| data.portrait_export_running);
                    button()
                        .enabled(!running)
                        .on_click(move || {
                            let action = data.with_mut(|data| {
                                data.portrait_export_error = None;
                                data.portrait_export_result = None;
                                data.portrait_export_running = data.export_portraits.is_some();
                                data.export_portraits
                            });
                            if let Some(export) = action {
                                export.call(export_finished);
                            }
                        })
                        .child(move || {
                            if running {
                                compost_components::md3::progress::circular_progress_indicator()
                                    .diameter(Dp(16.0))
                                    .stroke_width(Dp(2.0));
                                spacer().modifier(Modifier::new().width(Dp(8.0)));
                            }
                            text("Export mini portraits");
                        });
                });
        });
    spacer().modifier(Modifier::new().height(Dp(16.0)));
    row()
        .modifier(Modifier::new().fill_max_width())
        .main_axis_alignment(MainAxisAlignment::SpaceBetween)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            column()
                .modifier(Modifier::new().weight(1.0))
                .children(move || {
                    let theme = material.get();
                    let (loading, patch, error) = data.with(|data| {
                        (
                            data.patch_loading,
                            data.patch.clone(),
                            data.patch_error.clone(),
                        )
                    });
                    if loading {
                        text("Latest patch: Loading...")
                            .color(theme.color_scheme.on_surface_variant);
                    } else if let Some(patch) = patch {
                        text(format!("Latest patch: {}", patch.name));
                        text(format!("Release: {}", patch.released_at))
                            .style(theme.typography.body_small)
                            .color(theme.color_scheme.on_surface_variant);
                        if let Some(timestamp) = patch.cached_at {
                            text(format!("Cached: {timestamp}"))
                                .style(theme.typography.body_small)
                                .color(theme.color_scheme.on_surface_variant);
                        }
                    } else {
                        text("Latest patch: Unknown").color(theme.color_scheme.on_surface_variant);
                        if let Some(error) = error {
                            text(error)
                                .style(theme.typography.body_small)
                                .color(theme.color_scheme.error);
                        }
                    }
                });
            dota_data_refresh(data.with(|data| data.patch_loading), move || {
                let (patch, refresh) = data.with(|data| {
                    (
                        data.patch.as_ref().map(|patch| patch.name.clone()),
                        data.refresh_patch,
                    )
                });
                if let Some(refresh) = refresh {
                    previous_patch.set(patch);
                    refresh.call(patch_refreshed);
                }
            });
        });
    horizontal_divider().modifier(Modifier::new().padding_symmetric(Dp::ZERO, Dp(24.0)));
    dota_match_data_settings(data);
    if let Some(result) = data.with(|data| data.portrait_export_result.clone()) {
        dota_data_dialog("Mini portrait export", result, move || {
            data.with_mut(|data| data.portrait_export_result = None);
        });
    }
    if let Some(error) = data.with(|data| data.portrait_export_error.clone()) {
        dota_data_dialog("Mini portrait export failed", error, move || {
            data.with_mut(|data| data.portrait_export_error = None);
        });
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_data_refresh(loading: bool, on_click: compost_ui::Callback) {
    button()
        .enabled(!loading)
        .on_click_shared(on_click)
        .child(move || {
            if loading {
                compost_components::md3::progress::circular_progress_indicator()
                    .diameter(Dp(16.0))
                    .stroke_width(Dp(2.0));
            } else {
                icon().painter(filled::REFRESH_SVG);
            }
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            text("Refresh");
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_data_dialog(
    #[prop(into)] title: String,
    #[prop(into)] message: String,
    dismiss: compost_ui::Callback,
    scroll_details: Option<bool>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    compost_components::md3::dialog::dialog(dismiss.clone())
        .accessibility_label(title.clone())
        .content(move || {
            let message = message.clone();
            let dismiss = dismiss.clone();
            compost_components::md3::dialog::basic_dialog()
                .headline(title.clone())
                .content(move || {
                    if scroll_details.unwrap_or(false) {
                        let scroll = remember(ScrollableController::new);
                        text(message.clone())
                            .style(material.with(|theme| theme.typography.body_small.clone()))
                            .color(material.with(|theme| theme.color_scheme.on_surface))
                            .modifier(
                                Modifier::new()
                                    .fill_max_width()
                                    .height(Dp(240.0))
                                    .vertical_scroll(scroll),
                            );
                    } else {
                        text(message.clone());
                    }
                })
                .confirm_button(move || {
                    button().on_click_shared(dismiss.clone()).child(|| {
                        text("Close");
                    });
                });
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_match_data_settings(data: State<DotaStatusData>) {
    column().children(move || {
        let matches = data.with(|data| data.matches);
        dota_match_data_content(
            matches,
            move || {
                if let Some(fetch) = data.with(|data| data.fetch_matches.clone()) {
                    fetch.call();
                }
            },
            move || {
                if let Some(clear) = data.with(|data| data.clear_matches.clone()) {
                    clear.call();
                }
            },
        )
        .on_initialize_optional(data.with(|data| data.initialize_matches.clone()))
        .on_export_optional(data.with(|data| data.export_matches.clone()));
    });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaMatchDataView {
    status: DotaMatchCachingStatus,
    busy: bool,
    rows: usize,
    match_count: Option<usize>,
    status_message: &'static str,
    error: Option<&'static str>,
}

#[cfg(feature = "workflow-comparisons")]
impl Default for DotaMatchDataView {
    fn default() -> Self {
        Self {
            status: DotaMatchCachingStatus::Ready,
            busy: false,
            rows: 0,
            match_count: Some(0),
            status_message: "",
            error: None,
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
impl DotaMatchDataView {
    fn status_text(self) -> String {
        use DotaMatchCachingStatus::*;

        match self.status {
            Ready => format!(
                "{} loaded",
                self.match_count
                    .map(|count| count.to_string())
                    .unwrap_or_else(|| "null".into())
            ),
            LoadingFromFile | CachingFromSource => "Loading...".into(),
            Uninitialized => "UNINITIALIZED".into(),
            Stopping => "STOPPING".into(),
            Exporting => "EXPORTING".into(),
            FetchComplete => "FETCH_COMPLETE".into(),
        }
    }
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_match_data_content(
    data: DotaMatchDataView,
    on_fetch: compost_ui::Callback,
    on_clear: compost_ui::Callback,
    on_initialize: Option<compost_ui::Callback>,
    on_export: Option<compost_ui::Callback>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let show_clear = remember(|| false);
    let confirmation = remember(String::new);
    column()
        .modifier(Modifier::new().fill_max_width())
        .children(move || {
            let on_fetch = on_fetch.clone();
            let on_clear = on_clear.clone();
            let on_initialize = on_initialize.clone();
            let on_export = on_export.clone();
            let theme = material.get();
            text("Match Data Collection").style(theme.typography.title_large);
            if !data.status_message.is_empty() {
                spacer().modifier(Modifier::new().height(Dp(8.0)));
                text(data.status_message).style(theme.typography.body_small).color(theme.color_scheme.primary);
            }
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            text("Fetch matches from official Valve API and save to file")
                .style(theme.typography.body_medium)
                .color(theme.color_scheme.on_surface_variant);
            text("Match data loads on app startup for fast in-memory access.")
                .style(theme.typography.body_small)
                .color(theme.color_scheme.on_surface_variant);
            spacer().modifier(Modifier::new().height(Dp(16.0)));
            row().modifier(Modifier::new().fill_max_width()).main_axis_alignment(MainAxisAlignment::SpaceBetween)
                .cross_axis_alignment(CrossAxisAlignment::Center).children(move || {
                    text("Cached Matches:").style(material.with(|theme| theme.typography.title_medium.clone()));
                    let count = if data.rows == 0 { data.match_count.unwrap_or(0) } else { data.rows };
                    text(count.to_string()).style(material.with(|theme| theme.typography.title_medium.clone())).color(material.with(|theme| theme.color_scheme.primary));
                });
            if let Some(error) = data.error {
                spacer().modifier(Modifier::new().height(Dp(8.0)));
                text(error)
                    .style(material.with(|theme| theme.typography.body_small.clone())).color(theme.color_scheme.error);
            }
            spacer().modifier(Modifier::new().height(Dp(16.0)));
            row().modifier(Modifier::new().fill_max_width()).main_axis_alignment(MainAxisAlignment::End)
                .item_spacing(Dp(8.0))
                .children(move || {
                    if data.status == DotaMatchCachingStatus::Uninitialized {
                        button().enabled(!data.busy).on_click_optional(on_initialize.clone())
                            .child(|| { text("Init Repository"); });
                    }
                    button().outlined().enabled(!data.busy).on_click(move || {
                    confirmation.set(String::new());
                    show_clear.set(true);
                    compost_ui::focus::defer_keyboard_until_layout();
                })
                        .child(|| { text("Clear Cache"); });
                    button().outlined().enabled(data.rows != 0 && !data.busy).on_click_optional(on_export.clone())
                        .child(|| { text("Export All"); });
                    button().enabled(!data.busy).on_click_shared(on_fetch.clone())
                        .child(|| {
                            icon().painter(filled::DOWNLOAD_SVG);
                            spacer().modifier(Modifier::new().width(Dp(8.0)));
                            text("Fetch & Save");
                        });
                });
            spacer().modifier(Modifier::new().height(Dp(8.0)));
            if show_clear.get() {
                compost_components::md3::dialog::dialog(move || {
                    confirmation.set(String::new());
                    show_clear.set(false);
                })
                    .accessibility_label("Clear cached matches?")
                    .content(move || {
                        let on_clear = on_clear.clone();
                        compost_components::md3::dialog::basic_dialog()
                            .headline("Clear cached matches?")
                            .content(move || {
                                column().children(move || {
                                    text("This will delete cached match data stored on disk (including batch files) and clear the in-memory match list. You can fetch it again later.");
                                    spacer().modifier(Modifier::new().height(Dp(8.0)));
                                    text("Are you sure you want to do this?").style(material.with(|theme| theme.typography.body_medium.clone()));
                                    spacer().modifier(Modifier::new().height(Dp(12.0)));
                                    text("Type \"so sure\" to confirm:")
                                        .style(material.with(|theme| theme.typography.body_small.clone())).color(material.with(|theme| theme.color_scheme.on_surface_variant));
                                    spacer().modifier(Modifier::new().height(Dp(8.0)));
                                    text_field().outlined().modifier(Modifier::new().fill_max_width())
                                        .line_limit(compost_components::md3::text_field::TextFieldLineLimit::SingleLine)
                                        .initial_text(confirmation.get())
                                        .on_change(move |value| { confirmation.set(value.clone()); value });
                                });
                            })
                            .confirm_button(move || {
                                let on_clear = on_clear.clone();
                                button().enabled(!data.busy && confirmation.with(|value| value.trim().eq_ignore_ascii_case("so sure")))
                                    .on_click(move || {
                                        confirmation.set(String::new());
                                        show_clear.set(false);
                                        on_clear.call();
                                    })
                                    .child(|| { text("Clear"); });
                            })
                            .dismiss_button(move || {
                                button()
                                    .outlined()
                                    .on_click(move || {
                                        confirmation.set(String::new());
                                        show_clear.set(false);
                                    })
                                    .child(|| { text("Cancel"); });
                            });
                    });
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaDraftRules {
    friendly_name: &'static str,
    hero_selection: bool,
    strategy_time: bool,
    pre_game: bool,
    game_in_progress: bool,
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, Default, PartialEq)]
struct DotaDraftSnapshot {
    mode: Option<&'static str>,
    rules: Option<DotaDraftRules>,
    radiant_picks: &'static [DotaDraftPick],
    dire_picks: &'static [DotaDraftPick],
    radiant_bans: &'static [&'static str],
    dire_bans: &'static [&'static str],
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
enum DotaDraftObservation {
    Empty,
    Snapshot(DotaDraftSnapshot),
}

#[cfg(feature = "workflow-comparisons")]
fn next_displayed_draft(
    previous: Option<DotaDraftSnapshot>,
    observation: Option<DotaDraftObservation>,
) -> Option<DotaDraftSnapshot> {
    match observation {
        Some(DotaDraftObservation::Empty) => Some(DotaDraftSnapshot::default()),
        Some(DotaDraftObservation::Snapshot(draft))
            if !draft.radiant_picks.is_empty()
                || !draft.dire_picks.is_empty()
                || !draft.radiant_bans.is_empty()
                || !draft.dire_bans.is_empty() =>
        {
            Some(draft)
        }
        _ => previous,
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, Default, PartialEq)]
struct DotaDraftPresentation {
    observation: Option<DotaDraftObservation>,
    rules: Option<DotaDraftRules>,
    win_rate: Option<DotaWinRateEstimate>,
    selected_hero: Option<&'static str>,
    screenshot_selected_hero: Option<&'static str>,
    game_facet: Option<usize>,
    engine_ready: Option<bool>,
    initialization_status: Option<&'static str>,
    has_suggestions: bool,
    suggestions: Option<&'static [dota_suggestion::PickSuggestion]>,
    processing: bool,
    capture_error: Option<&'static str>,
    player_is_radiant: Option<bool>,
    has_picked_hero: bool,
    in_game_position: Option<usize>,
    estimated_positions: Option<&'static [DotaDraftPick]>,
}

#[cfg(feature = "workflow-comparisons")]
impl DotaDraftPresentation {
    fn is_engine_ready(self) -> bool {
        self.engine_ready
            .unwrap_or(self.initialization_status.is_none())
    }

    fn displayed_hero(self) -> Option<&'static str> {
        self.screenshot_selected_hero
            .filter(|hero| !hero.is_empty())
            .or(self.selected_hero.filter(|hero| !hero.is_empty()))
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaDraftPick {
    hero: Option<&'static str>,
    position: Option<usize>,
}

#[cfg(feature = "workflow-comparisons")]
const DOTA_DRAFT_ROLES: [(&str, &[u8]); 5] = [
    ("Safe Lane", include_bytes!("../assets/halp/position_1.png")),
    ("Mid", include_bytes!("../assets/halp/position_2.png")),
    ("Offlane", include_bytes!("../assets/halp/position_3.png")),
    ("Support", include_bytes!("../assets/halp/position_4.png")),
    (
        "Hard Support",
        include_bytes!("../assets/halp/position_5.png"),
    ),
];

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaUiSound {
    wav: &'static [u8],
    playback_rate: f32,
    gain_db: f32,
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_draft(
    position: State<usize>,
    engine: State<usize>,
    on_hero: compost_ui::CallbackWith<(&'static str, Option<usize>)>,
    presentation: Option<DotaDraftPresentation>,
    engine_error: Option<State<Option<&'static str>>>,
    on_capture: Option<compost_ui::Callback>,
    on_side_changed: Option<compost_ui::CallbackWith<bool>>,
    on_role_tick: Option<compost_ui::CallbackWith<DotaUiSound>>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let manual_team = remember(|| None::<bool>);
    let previous_detected_team = remember(|| None::<bool>);
    let auto_role = remember(|| true);
    let scroll = remember(ScrollableController::new);
    let suggestions_collapsed = remember(|| false);
    let last_position = remember(|| None::<usize>);
    if let Some(tick) = on_role_tick {
        let current = position.get();
        compost_ui::launch(current, async move {
            let previous = last_position.with_mut(|last| last.replace(current));
            if previous.is_some_and(|previous| previous != current) {
                tick.call(DotaUiSound {
                    wav: include_bytes!("../assets/halp/switch_16.wav"),
                    playback_rate: 3.2,
                    gain_db: -20.0,
                });
            }
        });
    }
    let draft = presentation.unwrap_or(DotaDraftPresentation {
        has_suggestions: true,
        ..DotaDraftPresentation::default()
    });
    let displayed_draft = remember(|| Some(DotaDraftSnapshot::default()));
    compost_ui::launch(draft.player_is_radiant, async move {
        if previous_detected_team.get().is_none() && draft.player_is_radiant.is_some() {
            manual_team.set(None);
        }
        previous_detected_team.set(draft.player_is_radiant);
    });
    let drafting_radiant = manual_team
        .get()
        .or(draft.player_is_radiant)
        .unwrap_or(true);
    compost_ui::launch((draft.observation, drafting_radiant), async move {
        displayed_draft.set_if_changed(next_displayed_draft(
            displayed_draft.get(),
            draft.observation,
        ));
    });
    if let Some(side_changed) = on_side_changed {
        compost_ui::launch(drafting_radiant, async move {
            side_changed.call(drafting_radiant);
        });
    }
    let capture = on_capture.unwrap_or_else(compost_ui::Callback::noop);
    column()
        .modifier(Modifier::new().background(srgb(0x11, 0x11, 0x11)).fill_max_size())
        .children(move || {
                    let on_hero = on_hero.clone();
                    let current_draft = displayed_draft.get();
                    let detected = current_draft.is_some();
                    let current = current_draft.unwrap_or_default();
                    let rules = current.rules;
                    let show_win_rate = rules.is_some_and(|rules| !rules.hero_selection);
                    let show_suggestions = rules.is_none_or(|rules| rules.hero_selection);
                    let strategy = rules.is_some_and(|rules| rules.strategy_time);
                    let selected_hero = draft.displayed_hero();
                    compost_ui::launch(selected_hero, async move {
                        if selected_hero.is_some() {
                            suggestions_collapsed.set_if_changed(true);
                        }
                    });
                    compost_ui::launch(
                        (current_draft, drafting_radiant, position.get(), engine.get(), draft.is_engine_ready()),
                        async move {
                            if detected && !strategy && selected_hero.is_none()
                                && draft.is_engine_ready()
                            {
                                suggestions_collapsed.set_if_changed(false);
                            }
                        },
                    );
                    let picks = if drafting_radiant { current.radiant_picks } else { current.dire_picks };
                    let mut taken = [false; 5];
                    for index in picks.iter().filter_map(|pick| pick.position) {
                        if let Some(taken) = taken.get_mut(index) {
                            *taken = true;
                        }
                    }
                    let first_recommended = [4, 3, 2, 0, 1].into_iter().find(|&index| !taken[index]);
                    let estimated_positions = draft.estimated_positions.unwrap_or(picks);
                    let suggested_role = if draft.has_picked_hero && selected_hero.is_some() {
                        estimated_positions.iter().find(|pick| pick.hero == selected_hero).and_then(|pick| pick.position)
                    } else {
                        draft.in_game_position.or(first_recommended)
                    };
                    let auto_enabled = auto_role.get();
                    let could_be_drafty = draft.rules.is_none_or(|rules| rules.hero_selection || rules.strategy_time);
                    let auto_position = if auto_enabled && detected && could_be_drafty { suggested_role } else { None };
                    compost_ui::launch((auto_enabled, draft.rules, draft.has_picked_hero, selected_hero, taken, estimated_positions, auto_position), async move {
                        if let Some(index) = auto_position {
                            position.set_if_changed(index);
                        }
                    });
                    let navigate = on_hero.clone();
                    let capture = capture.clone();
                    column()
                        .modifier(
                            Modifier::new()
                                .background(material.with(|theme| theme.color_scheme.background))
                                .fill_max_width()
                                .padding_symmetric(Dp(16.0), Dp(12.0)),
                        )
                        .children(move || {
                            let capture = capture.clone();
                            row()
                                .modifier(Modifier::new().fill_max_width())
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .children(move || {
                                    let mut heading = compost_ui::use_context::<MaterialTheme>()
                                        .unwrap()
                                        .get()
                                        .typography
                                        .body_large
                                        .clone();
                                    heading.letter_spacing = Dp(heading.font_size.0 * 0.15);
                                    let line_height = heading.line_height.unwrap_or(Dp(24.0));
                                    let camera_size = Dp(line_height.0 * 0.75);
                                    let scheme = material.with(|theme| theme.color_scheme.clone());
                                    let label = current.mode.or_else(|| rules.map(|rules| rules.friendly_name))
                                        .unwrap_or("NO DRAFT DETECTED");
                                    text(label)
                                        .modifier(Modifier::new().height(Dp(32.)).padding_symmetric(Dp(8.),Dp(4.)))
                                        .style(heading)
                                        .color(if detected { scheme.error } else { scheme.primary });
                                    spacer().modifier(Modifier::new().weight(1.0));
                                    if let Some(error) = draft.capture_error {
                                        spacer().modifier(Modifier::new().width(Dp(8.0)));
                                        text(error)
                                            .style(material.with(|theme| theme.typography.body_small.clone()))
                                            .color(scheme.on_error);
                                    }
                                    spacer().modifier(Modifier::new().width(Dp(4.0)));
                                    icon_button().outlined().shape(badges::rounded(8.0))
                                        .modifier(Modifier::new().size(line_height, line_height))
                                        .show_border(false)
                                        .content_color(scheme.primary)
                                        .enabled(!draft.processing)
                                        .on_click_shared(capture.clone())
                                        .child(move || {
                                            if draft.processing {
                                                compost_components::md3::progress::circular_progress_indicator()
                                                    .diameter(camera_size).color(scheme.primary).stroke_width(Dp(2.0));
                                            } else {
                                                icon().painter(filled::CAMERA_ALT_SVG).size(camera_size);
                                            }
                                        });
                                });
                            spacer().modifier(Modifier::new().height(Dp(4.0)));
                            if detected {
                            spacer().modifier(Modifier::new().height(Dp(12.0)));
                            boxed()
                                .modifier(Modifier::new().fill_max_width())
                                .alignment(Alignment::Center)
                                .children(move || {
                                    let navigate = navigate.clone();
                                    column()
                                        .modifier(Modifier::new().size_in(None, Some(Dp(1000.0)), None, None).fill_max_width())
                                        .children(move || {
                                            draft_side(true, drafting_radiant, current.radiant_picks, manual_team, navigate.clone())
                                                .selected_hero_optional(selected_hero);
                                            spacer().modifier(Modifier::new().height(Dp(12.)));
                                            draft_side(false, drafting_radiant, current.dire_picks, manual_team, navigate.clone())
                                                .selected_hero_optional(selected_hero);
                                        });
                                });
                            }
                            spacer().modifier(Modifier::new().height(Dp(24.0)));
                            if detected {
                            row()
                                .modifier(Modifier::new().fill_max_width())
                                .main_axis_alignment(MainAxisAlignment::Center)
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .children(move || {
                                    let mut options = Vec::with_capacity(DOTA_DRAFT_ROLES.len());
                                    for (index, (label, bitmap)) in DOTA_DRAFT_ROLES.into_iter().enumerate() {
                                        let mut option = compost_compose_lib::SelectOption::new(label);
                                        option.icon = Some(RenderSlot::new(move || {
                                            dota_position_icon(bitmap, index + 1);
                                        }));
                                        option.dimmed = taken[index];
                                        option.recommended = Some(index) == first_recommended
                                            || (index == 3 && !taken[3] && !taken[4]);
                                        options.push(option);
                                    }
                                    compost_compose_lib::multi_select(options,position.get(), move |index| {
                                        auto_role.set(false);
                                        position.set(index);
                                    }).modifier(Modifier::new().weight(1.));
                                    spacer().modifier(Modifier::new().width(Dp(8.0)));
                                    compost_components::md3::tooltip::tooltip_box("Auto role")
                                        .child(move || {
                                            let enabled = auto_role.get();
                                            icon_button().icon(filled::AUTO_AWESOME_SVG)
                                                .accessibility_label("Auto role selection")
                                                .content_color(if enabled {
                                                    srgb(238, 238, 238)
                                                } else {
                                                    material.with(|theme| theme.color_scheme.on_surface_variant)
                                                })
                                                .modifier(Modifier::new().size(Dp(20.0), Dp(20.0))
                                                    .alpha(if enabled { 1.0 } else { 0.45 }))
                                                .on_click(move || auto_role.with_mut(|value| *value = !*value));
                                        });
                                });
                            }
                            spacer().modifier(Modifier::new().height(Dp(24.0)));
                            if show_win_rate {
                                dota_draft_win_rate(detected).estimate_optional(if strategy { draft.win_rate } else { None });
                                spacer().modifier(Modifier::new().height(Dp(8.0)));
                            }
                        });
                    if show_win_rate {
                        horizontal_divider();
                    }
                    if show_suggestions || strategy {
                        dota_draft_suggestion_section(DotaDraftSection {
                            strategy,
                            detected,
                            has_suggestions: draft.has_suggestions && !strategy,
                            suggestions: draft.suggestions,
                            engine_ready: draft.is_engine_ready(),
                            initialization_status: draft.initialization_status,
                            selected_hero,
                            game_facet: draft.game_facet,
                        }, position, engine, scroll, suggestions_collapsed, on_hero.clone());
                    }
        });
    if engine.get() == 1
        && let Some(error) = engine_error
        && let Some(message) = error.get()
    {
        compost_components::md3::dialog::dialog(move || error.set(None))
            .accessibility_label("STRATZ API Error")
            .content(move || {
                compost_components::md3::dialog::basic_dialog()
                    .headline("STRATZ API Error")
                    .content(move || {
                        text(message)
                            .style(material.with(|theme| theme.typography.body_medium.clone()));
                    })
                    .confirm_button(move || {
                        button().on_click(move || error.set(None)).child(|| {
                            text("Close");
                        });
                    });
            });
    }
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaDraftSection {
    strategy: bool,
    detected: bool,
    has_suggestions: bool,
    suggestions: Option<&'static [dota_suggestion::PickSuggestion]>,
    engine_ready: bool,
    initialization_status: Option<&'static str>,
    selected_hero: Option<&'static str>,
    game_facet: Option<usize>,
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_draft_suggestion_section(
    section: DotaDraftSection,
    position: State<usize>,
    engine: State<usize>,
    scroll: State<ScrollableController>,
    collapsed: State<bool>,
    on_hero: compost_ui::CallbackWith<(&'static str, Option<usize>)>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    compost_compose_lib::collapsible_section(
        move || {
            row()
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(if section.strategy {
                        "Hero Guide"
                    } else {
                        "Suggestions"
                    })
                    .style(material.with(|theme| theme.typography.title_large.clone()));
                    spacer().modifier(Modifier::new().width(Dp(16.0)));
                    column().children(move || {
                        spacer().modifier(Modifier::new().height(Dp(4.0)));
                        text(match engine.get() {
                            1 => "Role-Based Meta Engine (DIVINE/IMMORTAL)",
                            2 => "Naive Role-Facet Meta Engine (NRFME)",
                            _ => "ML Evaluator (embeddings v2)",
                        })
                        .style(material.with(|theme| theme.typography.body_small.clone()))
                        .color(material.with(|theme| theme.color_scheme.primary));
                    });
                });
        },
        move || {
            let on_hero = on_hero.clone();
            let suggestions: &'static [dota_suggestion::PickSuggestion] = if section.strategy {
                &[]
            } else if let Some(suggestions) = section.suggestions {
                suggestions
            } else if section.has_suggestions {
                draft_fixture_suggestions(position.get())
            } else {
                &[]
            };
            column()
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .weight_with_fill(1.0, false)
                        .vertical_scroll(scroll),
                )
                .children(move || {
                    let on_hero = on_hero.clone();
                    column()
                        .modifier(Modifier::new().fill_max_width())
                        .children(move || {
                            if suggestions.is_empty() {
                                if !section.strategy {
                                    dota_draft_empty_suggestions(section);
                                }
                            } else {
                                draft_suggestions(suggestions, on_hero.clone());
                            }
                        });
                });
            if let Some(hero) = section.selected_hero {
                let suggested_facet = suggestions
                    .iter()
                    .find(|suggestion| suggestion.hero == hero)
                    .and_then(|suggestion| suggestion.facet)
                    .map(|facet| facet.slot)
                    .filter(|&slot| slot > 0);
                dota_hero_browser_destination(Modifier::new().fill_max_width().size_in(
                    None,
                    None,
                    Some(Dp(2400.0)),
                    None,
                ))
                .hero(hero)
                .selected_position(position.get())
                .suggested_facet_optional(suggested_facet)
                .game_facet_optional(section.game_facet);
            }
        },
    )
    .initial_collapsed(collapsed.get())
    .on_change(move |is_collapsed| {
        collapsed.set_if_changed(is_collapsed);
    })
    .modifier(Modifier::new().fill_max_width().weight(1.0));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_draft_empty_suggestions(section: DotaDraftSection) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    column()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding_symmetric(Dp::ZERO, Dp(24.0)),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .main_axis_alignment(MainAxisAlignment::Center)
        .children(move || {
            let theme = material.get();
            if !section.engine_ready {
                compost_components::md3::progress::circular_progress_indicator()
                    .diameter(Dp(32.0))
                    .color(theme.color_scheme.primary)
                    .stroke_width(Dp(3.0));
                spacer().modifier(Modifier::new().height(Dp(12.0)));
                text(section.initialization_status.unwrap_or_default())
                    .style(theme.typography.body_medium)
                    .color(theme.color_scheme.on_surface.with_alpha(0.7));
            } else {
                let message = if section.detected {
                    "No suggestions yet."
                } else {
                    "No draft detected yet. Suggestions will appear once a draft is found."
                };
                text(message)
                    .style(theme.typography.body_medium)
                    .color(theme.color_scheme.on_surface.with_alpha(0.5));
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, Copy, PartialEq)]
struct DotaWinRateEstimate {
    probability: Option<f64>,
    reason: &'static str,
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn dota_draft_win_rate(draft_detected: bool, estimate: Option<DotaWinRateEstimate>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    column()
        .modifier(Modifier::new().align(Alignment::Center))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let theme = material.get();
            let on_surface_variant = theme.color_scheme.on_surface_variant;
            if let Some(estimate) = estimate {
                let chance = estimate.probability.map_or_else(
                    || "unknown".to_owned(),
                    |value| format!("{}%", (value * 100.0) as i32),
                );
                text(format!("Estimated win chance (your team): {chance}"))
                    .style(theme.typography.body_large);
                spacer().modifier(Modifier::new().height(Dp(4.0)));
                text(estimate.reason)
                    .style(theme.typography.body_small)
                    .color(on_surface_variant);
                spacer().modifier(Modifier::new().height(Dp(16.0)));
                text(dota_win_rate_guidance(estimate.probability))
                    .modifier(Modifier::new().align(Alignment::Center))
                    .style(theme.typography.body_medium)
                    .color(theme.color_scheme.on_surface.with_alpha(0.5));
            } else {
                text(if draft_detected {
                    "Calculating..."
                } else {
                    "No draft detected yet."
                })
                .style(theme.typography.body_large)
                .color(on_surface_variant);
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
fn dota_win_rate_guidance(probability: Option<f64>) -> &'static str {
    use std::{collections::hash_map::RandomState, hash::BuildHasher};

    match probability {
        None => [
            "No fear — play your game.",
            "Win your lane — take the map.",
            "Make the call — whole game flips.",
            "Find your timing — then fight.",
        ][(RandomState::new().hash_one(0_u8) & 3) as usize],
        Some(chance) if (0.0..0.35).contains(&chance) => {
            "You can do this — keep lanes stable, defend waves, strike on your timing."
        }
        Some(chance) if (0.35..0.45).contains(&chance) => {
            "Stand your ground — tighten up, protect vision, and take one decisive fight."
        }
        Some(chance) if (0.45..0.49).contains(&chance) => {
            "Make them blink — stay calm, trade efficiently, and punish mistakes."
        }
        Some(chance) if (0.49..=0.51).contains(&chance) => {
            "Take the wheel — you decide this. Win runes, make the first move."
        }
        Some(chance) if (0.51..0.55).contains(&chance) => {
            "Step on the gas — be the first to group, take vision, and force objectives."
        }
        Some(chance) if (0.55..0.65).contains(&chance) => {
            "Play like winners — play with confidence, force objectives, stay disciplined."
        }
        Some(_) => "No fear — choke the map, take Roshan, end it clean.",
    }
}

#[cfg(feature = "workflow-comparisons")]
fn draft_fixture_suggestions(position: usize) -> &'static [dota_suggestion::PickSuggestion] {
    static ROLES: LazyLock<[Vec<dota_suggestion::PickSuggestion>; 5]> = LazyLock::new(|| {
        let mut roles: [Vec<_>; 5] = std::array::from_fn(|_| Vec::new());
        for line in include_str!("../assets/halp/first-pick-suggestions.tsv").lines() {
            let fields: [&str; 8] = line
                .split('\t')
                .collect::<Vec<_>>()
                .try_into()
                .expect("bundled Dota first-pick columns");
            let [role, hero, confidence, reason, win_rate, slot, facet, color] = fields;
            let index = role.parse::<usize>().expect("bundled Dota position") - 1;
            roles[index].push(dota_suggestion::PickSuggestion {
                hero,
                facet: Some(dota_suggestion::SuggestedFacet {
                    name: Some(facet),
                    slot: slot.parse().expect("bundled facet slot"),
                    color_name: Some(color),
                }),
                empirical_win_rate: Some(win_rate.parse().expect("bundled first-pick win rate")),
                confidence: confidence.parse().expect("bundled first-pick confidence"),
                reason: reason.to_owned(),
                lane_matchups: &[],
            });
        }
        roles
    });
    &ROLES[position]
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn draft_suggestions(
    #[prop(into)] suggestions: std::borrow::Cow<'static, [dota_suggestion::PickSuggestion]>,
    on_hero: compost_ui::CallbackWith<(&'static str, Option<usize>)>,
) {
    for (index, suggestion) in suggestions.iter().enumerate() {
        let on_hero = on_hero.clone();
        dota_suggestion::suggestion_card(index + 1, suggestion.clone(), move |name| {
            on_hero.call((name, None));
        });
    }
}

#[compost]
fn dota_position_icon(#[prop(into)] bitmap: compost_components::painter::Painter, position: usize) {
    image()
        .painter(bitmap)
        .modifier(Modifier::new().size(Dp(18.0), Dp(18.0)).semantics(
            compost_foundation::modifier::SemanticsArgs {
                role: Some(compost_ui::accesskit::Role::Image),
                label: Some(format!("Position {position}")),
                ..Default::default()
            },
        ));
}

#[compost]
fn reference_chip(
    #[prop(into)] label: String,
    selected: bool,
    recommended: bool,
    violet: bool,
    activate: Option<compost_ui::Callback>,
) {
    let mut option = compost_compose_lib::SelectOption::new(label.clone());
    option.recommended = recommended;
    if !violet {
        let (asset, position): (&'static [u8], usize) = match label.as_str() {
            "Safe Lane" => (include_bytes!("../assets/halp/position_1.png"), 1),
            "Mid" => (include_bytes!("../assets/halp/position_2.png"), 2),
            "Offlane" => (include_bytes!("../assets/halp/position_3.png"), 3),
            "Support" => (include_bytes!("../assets/halp/position_4.png"), 4),
            _ => (include_bytes!("../assets/halp/position_5.png"), 5),
        };
        option.icon = Some(RenderSlot::new(move || {
            dota_position_icon(asset, position);
        }));
    }
    compost_compose_lib::select_chip(
        option,
        selected,
        activate.unwrap_or_else(compost_ui::Callback::noop),
    )
    .accent_optional(violet.then(|| srgb(0x8e, 0x7b, 0xf5)));
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn draft_side(
    radiant: bool,
    drafting_radiant: bool,
    #[prop(into)] picks: std::borrow::Cow<'static, [DotaDraftPick]>,
    manual_team: State<Option<bool>>,
    navigate: compost_ui::CallbackWith<(&'static str, Option<usize>)>,
    selected_hero: Option<&'static str>,
) {
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let ink = if radiant {
        srgb(0xb5, 0xfa, 0xb7)
    } else {
        srgb(0xfa, 0x76, 0x60)
    };
    row()
        .modifier(Modifier::new().fill_max_width())
        .main_axis_alignment(if radiant {
            MainAxisAlignment::Start
        } else {
            MainAxisAlignment::End
        })
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            let theme = compost_ui::use_context::<MaterialTheme>().unwrap().get();
            let mut label_style = theme.typography.title_medium.clone();
            label_style.letter_spacing = Dp(label_style.font_size.0 * 0.15);
            let mut label = Modifier::new();
            if radiant == drafting_radiant {
                let tint = ink.with_alpha(0.9);
                let corner = compost_foundation::shape_def::RoundedCorner::manual(Dp(6.0), 2.0);
                label = compost_components::modifier::elevation_shadow(
                    label,
                    Dp(24.0),
                    compost_foundation::shape_def::Shape::RoundedRectangle {
                        top_left: corner,
                        top_right: corner,
                        bottom_left: corner,
                        bottom_right: corner,
                    },
                    tint,
                    tint,
                    false,
                );
            }
            let label = label
                .clickable(material_click_args(
                    compost_ui::Callback::new(move || manual_team.set(Some(radiant))),
                    interaction,
                    ripple,
                ))
                .ripple_indication(interaction, ripple, theme.color_scheme.on_surface);
            if !radiant {
                text("DIRE")
                    .modifier(label.clone())
                    .style(label_style.clone())
                    .color(ink);
                spacer().modifier(Modifier::new().width(Dp(12.0)));
            }
            let navigate = navigate.clone();
            let picks = picks.clone();
            flow_row()
                .main_axis_alignment(if radiant {
                    MainAxisAlignment::Start
                } else {
                    MainAxisAlignment::End
                })
                .item_spacing(Dp(8.0))
                .line_spacing(Dp(8.0))
                .children(move || {
                    let empty_slots = 5_usize.saturating_sub(picks.len());
                    if !radiant {
                        for _ in 0..empty_slots {
                            draft_portrait();
                        }
                    }
                    for pick in picks.iter() {
                        let card = draft_portrait()
                            .hero_optional(pick.hero)
                            .position_optional(pick.position)
                            .selected(pick.hero.is_some() && pick.hero == selected_hero)
                            .team_color(ink);
                        if let Some(hero) = pick.hero {
                            let navigate = navigate.clone();
                            let position = pick.position;
                            card.on_click(move || navigate.call((hero, position)));
                        }
                    }
                    if radiant {
                        for _ in 0..empty_slots {
                            draft_portrait();
                        }
                    }
                });
            if radiant {
                spacer().modifier(Modifier::new().width(Dp(12.0)));
                text("RADIANT")
                    .style(label_style)
                    .modifier(label)
                    .color(ink);
            }
        });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn draft_portrait(
    hero: Option<&'static str>,
    position: Option<usize>,
    selected: Option<bool>,
    team_color: Option<Color>,
    on_click: Option<compost_ui::Callback>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let hover = remember(InteractionState::new);
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let scheme = material.with(|theme| theme.color_scheme.clone());
    let label = hero.unwrap_or("Unknown/Unpicked");
    let selected = selected.unwrap_or(false);
    let shape = badges::rounded(2.0);
    let mut frame = Modifier::new()
        .width(Dp(96.0))
        .aspect_ratio(16.0 / 9.0)
        .hoverable(hover, true);
    if hero.is_some() && (selected || team_color.is_some()) {
        let glow = if selected {
            Color::WHITE
        } else {
            team_color.unwrap_or(scheme.primary)
        };
        frame = compost_components::modifier::elevation_shadow(
            frame,
            Dp(if selected { 28.0 } else { 16.0 }),
            shape,
            glow,
            glow,
            false,
        )
        .border_with_shape(
            Dp(1.0),
            glow.with_alpha(if selected { 0.85 } else { 0.75 }),
            shape,
        );
    }
    let frame = frame
        .clip_shape(shape)
        .semantics(compost_foundation::modifier::SemanticsArgs {
            merge_descendants: true,
            ..Default::default()
        })
        .clickable(ClickableArgs {
            ..material_click_args(
                on_click.unwrap_or_else(compost_ui::Callback::noop),
                interaction,
                ripple,
            )
        })
        .ripple_indication(interaction, ripple, scheme.on_surface);
    boxed().modifier(frame).children(move || {
        dota_portrait_tooltip(label, hover);
        if let Some(bitmap) = hero.and_then(images::horizontal) {
            image()
                .painter(bitmap)
                .content_scale(compost_components::image::ContentScale::Crop)
                .modifier(Modifier::new().fill_max_size().semantics(
                    compost_foundation::modifier::SemanticsArgs {
                        role: Some(compost_ui::accesskit::Role::Image),
                        label: hero.map(str::to_owned),
                        ..Default::default()
                    },
                ));
        } else {
            empty_hero_portrait_slot(16.0 / 9.0);
        }
        if let Some((index, (_, bitmap))) = hero
            .and(position)
            .and_then(|index| DOTA_DRAFT_ROLES.get(index).map(|role| (index, *role)))
        {
            let role = format!("Position {}", index + 1);
            boxed()
                .modifier(
                    Modifier::new()
                        .align(Alignment::BottomEnd)
                        .padding_all(Dp(2.0))
                        .size(Dp(18.0), Dp(18.0))
                        .background_with_shape(scheme.surface.with_alpha(0.9), shape)
                        .padding_all(Dp(2.0)),
                )
                .children(move || {
                    image()
                        .painter(bitmap)
                        .modifier(Modifier::new().fill_max_size().semantics(
                            compost_foundation::modifier::SemanticsArgs {
                                label: Some(role.clone()),
                                ..Default::default()
                            },
                        ));
                });
        }
    });
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn empty_hero_portrait_slot(aspect_ratio: f32) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    boxed().modifier(
        Modifier::new()
            .width(Dp(96.0))
            .aspect_ratio(aspect_ratio)
            .background(material.with(|theme| theme.color_scheme.surface_variant)),
    );
}

#[compost]
fn dota_portrait_tooltip(#[prop(into)] label: String, hover: State<InteractionState>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    use std::time::Duration;

    let hovered = hover.with(InteractionState::is_hovered);
    let ready = compost_ui::remember_with_key(hovered, || false);
    let deadline = compost_ui::time::frame_time() + Duration::from_millis(900);
    compost_ui::launch(hovered, async move {
        if hovered {
            compost_ui::time::sleep_until(deadline).await;
            ready.set(true);
        }
    });
    if hovered && ready.get() {
        let theme = material.get();
        let scheme = theme.color_scheme;
        let style = theme.typography.body_small;
        compost_ui::popup::popup(compost_components::md3::tooltip::TooltipPlacement::Above).child(
            move || {
                let style = style.clone();
                let label = label.clone();
                surface()
                    .shape(badges::rounded(6.0))
                    .style(scheme.inverse_surface.into())
                    .content_color(scheme.inverse_on_surface)
                    .tonal_elevation(Dp(4.0))
                    .child(move || {
                        text(label.clone())
                            .style(style.clone())
                            .modifier(Modifier::new().padding_symmetric(Dp(8.0), Dp(6.0)));
                    });
            },
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
struct TeamGridMetrics {
    columns: usize,
    compact: bool,
    show_move_type: bool,
}

impl TeamGridMetrics {
    fn columns_for_panel_width(width: Dp) -> usize {
        if (width.0 - 16.0) / 3.0 >= 300.0 {
            3
        } else {
            2
        }
    }

    fn for_panel_width(width: Dp) -> Self {
        let card_width = |columns: f64| (width.0 - 8.0 * (columns - 1.0)) / columns;
        let columns = Self::columns_for_panel_width(width);
        let width = card_width(columns as f64);
        let compact = width < 330.0;
        let sprite_width = if compact { 24.0 } else { 48.0 };
        Self {
            columns,
            compact,
            show_move_type: (width - 32.0 - sprite_width) * (1.15 / 2.35) >= 70.0,
        }
    }

    fn item_height(self) -> Dp {
        let rows = (6 / self.columns) as f64;
        Dp(4.0 + 18.0 + 6.0 + rows * 110.0 + (rows - 1.0) + 10.0)
    }
}

type TeamMember = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    [&'static str; 4],
);

const RUNNER_UP_TEAM: [TeamMember; 6] = [
    (
        "Garchomp",
        "Modest · Rough Skin",
        "Garchompite Z",
        "2 HP 32 Atk 32 Spe",
        ["Earth Power", "Draco Meteor", "Power Gem", "Protect"],
    ),
    (
        "Delphox",
        "Timid · Blaze",
        "Delphoxite",
        "9 HP 14 Def 12 SpA 31 Spe",
        ["Heat Wave", "Psychic", "Nasty Plot", "Protect"],
    ),
    (
        "Venusaur",
        "Modest · Chlorophyll",
        "Focus Sash",
        "2 HP 32 SpA 32 Spe",
        ["Leaf Storm", "Sludge Bomb", "Sleep Powder", "Protect"],
    ),
    (
        "Kingambit",
        "Adamant · Defiant",
        "Life Orb",
        "32 HP 25 Atk 9 Def",
        ["Kowtow Cleave", "Sucker Punch", "Iron Head", "Low Kick"],
    ),
    (
        "Farigiraf",
        "Sassy · Armor Tail",
        "Sitrus Berry",
        "31 HP 15 Def 20 SpD",
        ["Psychic", "Trick Room", "Helping Hand", "Protect"],
    ),
    (
        "Torkoal",
        "Quiet · Drought",
        "Charcoal",
        "32 HP 32 SpA 2 SpD",
        ["Eruption", "Heat Wave", "Weather Ball", "Protect"],
    ),
];

const WINNING_TEAM: [TeamMember; 6] = [
    (
        "Swampert",
        "Adamant · Torrent",
        "Swampertite",
        "25 HP 6 Def 26 SpA 8 SpD 1 Spe",
        ["Wave Crash", "High Horsepower", "Ice Punch", "Protect"],
    ),
    (
        "Gengar",
        "Modest · Cursed Body",
        "Gengarite",
        "32 HP 2 Def 32 SpA",
        ["Shadow Ball", "Sludge Bomb", "Perish Song", "Protect"],
    ),
    (
        "Archaludon",
        "Calm · Stamina",
        "Leftovers",
        "29 HP 1 Def 1 SpA 19 SpD 16 Spe",
        ["Draco Meteor", "Electro Shot", "Snarl", "Protect"],
    ),
    (
        "Politoed",
        "Bold · Drizzle",
        "Sitrus Berry",
        "7 HP 32 SpA 27 Spe",
        ["Weather Ball", "Perish Song", "Hypnosis", "Protect"],
    ),
    (
        "Incineroar",
        "Relaxed · Intimidate",
        "Chople Berry",
        "32 HP 6 Def 3 SpD 25 Spe",
        ["Flare Blitz", "Parting Shot", "Fake Out", "Protect"],
    ),
    (
        "Rillaboom",
        "Relaxed · Grassy Surge",
        "Occa Berry",
        "24 HP 32 Atk 4 SpD 6 Spe",
        ["Grassy Glide", "U Turn", "Fake Out", "Protect"],
    ),
];

fn team_members(name: &str) -> &'static [TeamMember; 6] {
    TournamentResult::for_fixture(name).map_or(&WINNING_TEAM, |team| team.members)
}

fn canonical_team_name(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn team_species_slug(name: &str) -> String {
    let slug = name
        .to_lowercase()
        .replace(['’', '\'', '.', ':'], "")
        .replace(' ', "-");
    if let Some(base) = slug.strip_suffix("-f") {
        format!("{base}-female")
    } else if let Some(base) = slug.strip_suffix("-m") {
        format!("{base}-male")
    } else {
        slug
    }
}

struct PokemonFormIndex {
    by_slug: std::collections::HashMap<&'static str, DatabaseEntry>,
    by_base: std::collections::HashMap<&'static str, DatabaseEntry>,
    slug_by_name: std::collections::HashMap<&'static str, &'static str>,
}

static POKEMON_FORMS: LazyLock<PokemonFormIndex> = LazyLock::new(|| {
    let by_name: std::collections::HashMap<_, _> = DATABASE_ENTRIES
        .iter()
        .filter(|entry| entry.kind == 1)
        .map(|&entry| (entry.name, entry))
        .collect();
    let mut index = PokemonFormIndex {
        by_slug: Default::default(),
        by_base: Default::default(),
        slug_by_name: Default::default(),
    };
    for line in include_str!("../assets/halp/form-names.tsv").lines() {
        let (slug, name) = line.split_once('\t').expect("bundled form name");
        let entry = by_name[name];
        index.by_slug.insert(slug, entry);
        index.slug_by_name.insert(name, slug);
        let base = slug.split_once('-').map_or(slug, |(base, _)| base);
        index.by_base.entry(base).or_insert(entry);
    }
    index
});

fn team_member_dex(species: &str) -> Option<DatabaseEntry> {
    resolve_team_slug(&team_species_slug(species))
}

fn tournament_member_dex(species: &str) -> Option<DatabaseEntry> {
    if species.bytes().any(|b| b.is_ascii_uppercase()) {
        resolve_team_slug(&species.to_lowercase())
    } else {
        resolve_team_slug(species)
    }
}

fn resolve_team_slug(slug: &str) -> Option<DatabaseEntry> {
    let base = slug.split_once('-').map_or(slug, |(base, _)| base);
    POKEMON_FORMS
        .by_slug
        .get(slug)
        .or_else(|| POKEMON_FORMS.by_slug.get(base))
        .or_else(|| POKEMON_FORMS.by_base.get(base))
        .copied()
}

fn team_member_reference(kind: usize, name: &'static str) -> DatabaseEntry {
    find_entry(kind, name)
        .or_else(|| {
            let name_key = canonical_team_name(name);
            DATABASE_ENTRIES
                .iter()
                .copied()
                .find(|entry| entry.kind == kind && canonical_team_name(entry.name) == name_key)
        })
        .unwrap_or_else(|| DatabaseEntry::reference(kind, name))
}

pub(crate) fn halp_query_terms(query: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for ch in query.chars() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch.is_whitespace() && !quoted {
            if !word.is_empty() {
                terms.push(std::mem::take(&mut word));
            }
        } else {
            word.extend(ch.to_lowercase());
        }
    }
    if !word.is_empty() {
        terms.push(word);
    }
    terms
}

struct TeamNameTerm {
    key: String,
    phrase: bool,
}

fn team_name_terms(words: &[String]) -> Vec<TeamNameTerm> {
    static PREFIXES: LazyLock<Vec<String>> = LazyLock::new(|| {
        let mut keys: Vec<_> = DATABASE_ENTRIES
            .iter()
            .filter(|entry| entry.kind == 1)
            .flat_map(|entry| [entry.name, entry.sort_name])
            .chain(TEAM_SPECIES_ALIASES.iter().map(|(slug, _)| *slug))
            .map(canonical_team_name)
            .collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    });
    let mut terms = Vec::new();
    let mut start = 0;
    while let Some(first) = words.get(start) {
        let mut key = canonical_team_name(first);
        let quoted_phrase = first.contains(char::is_whitespace);
        let mut end = start + 1;
        if !quoted_phrase {
            while let Some(next) = words
                .get(end)
                .filter(|word| !word.contains(char::is_whitespace))
            {
                let combined = format!("{key}{}", canonical_team_name(next));
                let at = PREFIXES.partition_point(|name| name < &combined);
                if !PREFIXES
                    .get(at)
                    .is_some_and(|name| name.starts_with(&combined))
                {
                    break;
                }
                key = combined;
                end += 1;
            }
        }
        if !key.is_empty() {
            terms.push(TeamNameTerm {
                key,
                phrase: quoted_phrase || end - start > 1,
            });
        }
        start = end;
    }
    terms
}

#[derive(Default)]
struct TeamQuery {
    names: Vec<TeamNameTerm>,
    elo: Vec<TeamNumericFilter>,
    win_rate: Vec<TeamNumericFilter>,
    matches: Vec<TeamNumericFilter>,
    tournament_types: Vec<&'static str>,
    after: Option<String>,
    before: Option<String>,
    negated: Vec<TeamQuery>,
}

impl TeamQuery {
    fn parse(tokens: impl IntoIterator<Item = String>) -> Self {
        let mut query = Self::default();
        let mut words = Vec::new();
        for token in tokens {
            if let Some(inner) = token.strip_prefix('!').filter(|inner| !inner.is_empty()) {
                query.negated.push(Self::parse([inner.to_owned()]));
            } else if let Some(tier) = token.strip_prefix("tournament:") {
                let tier = match tier.trim_end_matches('s') {
                    "world" | "worldchampionship" => "worlds",
                    "international" | "intl" | "ic" => "international",
                    "national" | "nat" => "national",
                    "regional" | "region" => "regional",
                    _ => continue,
                };
                query.tournament_types.push(tier);
            } else if let Some(date) = token.strip_prefix("after:") {
                if !date.is_empty() && validated_replay_cutoff(date) == date {
                    query.after = Some(date.to_owned());
                }
            } else if let Some(date) = token.strip_prefix("before:") {
                if !date.is_empty() && validated_replay_cutoff(date) == date {
                    query.before = Some(date.to_owned());
                }
            } else if let Some((field, filter)) = TeamNumericFilter::parse(&token) {
                match field {
                    "elo" => query.elo.push(filter),
                    "wr" | "winrate" => query.win_rate.push(filter),
                    _ => query.matches.push(filter),
                }
            } else {
                words.push(token);
            }
        }
        query.names = team_name_terms(&words);
        query
    }

    fn matches_tournament(&self, team: &str, tier: &str, date: &str) -> bool {
        self.tournament_filters(team, tier, date)
            && self.negated.iter().all(|query| {
                let applies = !query.names.is_empty()
                    || !query.tournament_types.is_empty()
                    || query.after.is_some()
                    || query.before.is_some();
                query.tournament_filters(team, tier, date) != applies
            })
    }

    fn tournament_filters(&self, team: &str, tier: &str, date: &str) -> bool {
        !self.has_ladder_keys()
            && (self.tournament_types.is_empty() || self.tournament_types.contains(&tier))
            && self.after.as_deref().is_none_or(|after| date >= after)
            && self.before.as_deref().is_none_or(|before| date <= before)
            && self
                .names
                .iter()
                .all(|term| tournament_name_matches(team, term))
    }

    fn has_ladder_keys(&self) -> bool {
        !self.elo.is_empty() || !self.win_rate.is_empty() || !self.matches.is_empty()
    }

    fn matches_showdown(&self, team: ReplayTeamResult) -> bool {
        self.showdown_filters(team)
            && self.negated.iter().all(|query| {
                query.showdown_filters(team) != (query.has_ladder_keys() || !query.names.is_empty())
            })
    }

    fn showdown_filters(&self, team: ReplayTeamResult) -> bool {
        self.tournament_types.is_empty()
            && self.after.is_none()
            && self.before.is_none()
            && self
                .elo
                .iter()
                .all(|filter| filter.test(team.average_elo()))
            && self
                .win_rate
                .iter()
                .all(|filter| filter.test(Some(team.win_rate())))
            && self
                .matches
                .iter()
                .all(|filter| filter.test(Some(f64::from(team.games()))))
            && self.names.iter().all(|term| {
                team.sets.iter().any(|set| {
                    team_member_name_matches(
                        set.species,
                        set.items.iter().map(|(item, _)| *item),
                        term,
                        false,
                    )
                })
            })
    }
}

struct TeamNumericFilter {
    operator: &'static str,
    target: f64,
}

impl TeamNumericFilter {
    fn parse(token: &str) -> Option<(&str, Self)> {
        let at = token.find(['>', '<', '=', ':'])?;
        let (field, predicate) = token.split_at(at);
        if !matches!(field, "elo" | "wr" | "winrate" | "matches") {
            return None;
        }
        let operator = [">=", "<=", ">", "<", "=", ":"]
            .into_iter()
            .find(|operator| predicate.starts_with(*operator))?;
        let digits = &predicate[operator.len()..];
        let is_digits =
            |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        let valid = digits.split_once('.').map_or_else(
            || is_digits(digits),
            |(whole, fraction)| is_digits(whole) && is_digits(fraction),
        );
        Some((
            field,
            Self {
                operator,
                target: valid.then(|| digits.parse().ok()).flatten()?,
            },
        ))
    }

    fn test(&self, value: Option<f64>) -> bool {
        value.is_some_and(|actual| match self.operator {
            ">=" => actual >= self.target,
            "<=" => actual <= self.target,
            ">" => actual > self.target,
            "<" => actual < self.target,
            _ => actual == self.target,
        })
    }
}

const TEAM_MEGA_FORMS: &[(&str, &str, &str)] = include!("../assets/halp/mega-stones.rs");
const TEAM_SPECIES_ALIASES: &[(&str, &str)] = include!("../assets/halp/team-species-aliases.rs");

fn tournament_name_matches(team: &str, term: &TeamNameTerm) -> bool {
    team_name_matches(team_members(team), term)
}

fn team_name_matches(members: &[TeamMember], term: &TeamNameTerm) -> bool {
    members
        .iter()
        .any(|(name, _, item, _, _)| team_member_name_matches(name, [*item], term, true))
}

struct TeamMemberNames {
    dex_id: Option<u16>,
    whole: Vec<String>,
    words: Vec<String>,
}

impl TeamMemberNames {
    fn new<'a>(dex_id: Option<u16>, names: impl Iterator<Item = &'a str>) -> Self {
        let mut whole = Vec::new();
        let mut words = Vec::new();
        for name in names {
            whole.push(canonical_team_name(name));
            words.extend(
                name.split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|word| !word.is_empty())
                    .map(canonical_team_name),
            );
        }
        Self {
            dex_id,
            whole,
            words,
        }
    }

    fn for_species(name: &str, from_slug: bool) -> Self {
        let dex = if from_slug {
            tournament_member_dex(name)
        } else {
            team_member_dex(name)
        };
        let names = dex.into_iter().flat_map(|entry| {
            std::iter::once(entry.name).chain(POKEMON_FORMS.slug_by_name.get(entry.name).copied())
        });
        Self::new(
            dex.map(|entry| entry.id),
            std::iter::once(name).chain(names),
        )
    }

    fn matches(&self, term: &TeamNameTerm) -> bool {
        self.whole.iter().any(|name| name.starts_with(&term.key))
            || !term.phrase && self.words.iter().any(|word| word.starts_with(&term.key))
    }
}

fn team_member_name_matches<'a>(
    name: &str,
    items: impl IntoIterator<Item = &'a str>,
    term: &TeamNameTerm,
    from_slug: bool,
) -> bool {
    static MEMBERS: LazyLock<[std::collections::HashMap<&str, TeamMemberNames>; 2]> =
        LazyLock::new(|| {
            let mut members = [
                std::collections::HashMap::new(),
                std::collections::HashMap::new(),
            ];
            let tournament = TOURNAMENT_RESULTS
                .iter()
                .flat_map(|team| team.members.iter().map(|member| member.0));
            for (name, from_slug) in tournament
                .map(|name| (name, true))
                .chain(REPLAY_SPECIES.iter().map(|set| (set.species, false)))
            {
                members[usize::from(from_slug)]
                    .entry(name)
                    .or_insert_with(|| TeamMemberNames::for_species(name, from_slug));
            }
            members
        });
    static STONES: LazyLock<std::collections::HashMap<String, TeamMemberNames>> =
        LazyLock::new(|| {
            TEAM_MEGA_FORMS
                .iter()
                .filter_map(|&(stone, display, slug)| {
                    let dex = find_entry(1, display)?;
                    Some((
                        canonical_team_name(stone),
                        TeamMemberNames::new(Some(dex.id), [display, slug].into_iter()),
                    ))
                })
                .collect()
        });
    let fallback;
    let member = match MEMBERS[usize::from(from_slug)].get(name) {
        Some(member) => member,
        None => {
            fallback = TeamMemberNames::for_species(name, from_slug);
            &fallback
        }
    };
    member.matches(term)
        || items.into_iter().any(|item| {
            STONES.get(&canonical_team_name(item)).is_some_and(|form| {
                (member.dex_id.is_none() || member.dex_id == form.dex_id) && form.matches(term)
            })
        })
}

#[derive(Clone, Copy)]
struct TournamentResult {
    key: &'static str,
    player: &'static str,
    placement: usize,
    event: &'static str,
    tier: &'static str,
    date: &'static str,
    members: &'static [TeamMember; 6],
}

const TOURNAMENT_RESULTS: &[TournamentResult] = include!("../assets/halp/tournament-teams.rs");

impl TournamentResult {
    fn for_fixture(key: &str) -> Option<Self> {
        static INDEX: LazyLock<std::collections::HashMap<&str, TournamentResult>> =
            LazyLock::new(|| {
                TOURNAMENT_RESULTS
                    .iter()
                    .map(|team| (team.key, *team))
                    .collect()
            });
        let key = match key {
            "Team Alder" => "450:7551:1",
            "Team Birch" => "450:7552:2",
            "Team Cedar" => "450:7553:3",
            key => key,
        };
        INDEX.get(key).copied()
    }

    fn tier_placement(self) -> usize {
        let tier = ["worlds", "international", "national", "regional"]
            .iter()
            .position(|&tier| tier == self.tier)
            .unwrap_or(4);
        tier * 10 + self.placement
    }

    #[cfg(feature = "workflow-comparisons")]
    fn major_top_10(self) -> bool {
        (1..=10).contains(&self.placement)
            && matches!(
                self.tier,
                "worlds" | "international" | "national" | "regional"
            )
    }

    fn header(self) -> String {
        let placement = self.placement;
        let suffix = if (11..=13).contains(&(placement % 100)) {
            "th"
        } else {
            match placement % 10 {
                1 => "st",
                2 => "nd",
                3 => "rd",
                _ => "th",
            }
        };
        let date = self.date;
        let months = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let formatted = (|| {
            let month: usize = date.get(5..7)?.parse().ok()?;
            let day: usize = date.get(8..10)?.parse().ok()?;
            let year = date.get(2..4)?;
            Some(format!(
                "{day} {} {year}",
                months.get(month.checked_sub(1)?)?
            ))
        })()
        .unwrap_or_else(|| date.to_owned());
        format!(
            "{} · {placement}{suffix} · {} · {formatted}",
            self.player, self.event
        )
    }
}

fn tournament_header(name: &str) -> (String, Color) {
    match TournamentResult::for_fixture(name) {
        Some(team) if team.placement == 1 => (team.header(), srgb(255, 200, 61)),
        Some(team) => (team.header(), srgb(199, 203, 209)),
        None => (name.to_owned(), srgb(199, 203, 209)),
    }
}

#[derive(Clone, Copy, PartialEq)]
struct ReplayTeamResult {
    wins: u32,
    losses: u32,
    players: &'static [(&'static str, u32)],
    sets: &'static [ReplayMemberSet; 6],
}

#[derive(Clone, Copy, Default, PartialEq)]
struct ReplayMemberSet {
    species: &'static str,
    moves: &'static [(&'static str, u32)],
    abilities: &'static [(&'static str, u32)],
    items: &'static [(&'static str, u32)],
    usage_items: &'static [(&'static str, &'static str, f64)],
    usage: TeamMemberUsage,
}

include!("../assets/halp/replay-teams.rs");

impl ReplayTeamResult {
    fn games(self) -> u32 {
        self.wins + self.losses
    }

    fn win_rate(self) -> f64 {
        f64::from(self.wins) / f64::from(self.games().max(1)) * 100.0
    }

    fn average_elo(self) -> Option<f64> {
        let (sum, count) = self
            .players
            .iter()
            .filter(|(_, elo)| *elo > 0)
            .fold((0.0, 0), |(sum, count), (_, elo)| {
                (sum + f64::from(*elo), count + 1)
            });
        (count > 0).then(|| sum / f64::from(count))
    }

    fn header(self) -> String {
        let record = format!(
            "{:.0}% win rate ({}-{})",
            self.win_rate().round(),
            self.wins,
            self.losses
        );
        match self.players {
            [] => record,
            [(name, 0)] => format!("{name} · {record}"),
            [(name, elo)] => format!("{name} · {elo} Elo · {record}"),
            players => {
                let count = players.len();
                if let Some(elo) = self.average_elo() {
                    format!("avg {} Elo · {count} players · {record}", elo as u32)
                } else {
                    format!("{count} players · {record}")
                }
            }
        }
    }

    fn view_members(self, primary: Option<&str>) -> [TeamPanelMember; 6] {
        let assigned = assign_team_items(self.sets);
        let mut members = std::array::from_fn(|index| {
            let set = self.sets[index];
            let ability = set
                .abilities
                .iter()
                .enumerate()
                .max_by_key(|(index, (_, count))| (*count, std::cmp::Reverse(*index)))
                .map_or("", |(_, (name, _))| *name);
            let mut moves = set.moves.to_vec();
            moves.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            let mut moves = moves
                .into_iter()
                .take(8)
                .filter(|(name, _)| !name.eq_ignore_ascii_case("Struggle"));
            TeamPanelMember {
                species: set.species,
                nature_override: None,
                revealed_ability: (!ability.is_empty()).then_some(ability),
                revealed_moves: std::array::from_fn(|_| moves.next().map_or("", |(name, _)| name)),
                usage: set.usage,
                assigned_item: assigned[index],
            }
        });
        members.sort_by_key(|member| {
            let is_primary = Some(member.species) == primary;
            let stone = member.assigned_item.filter(|item| {
                TEAM_MEGA_FORMS.iter().any(|(stone, ..)| {
                    canonical_team_name(stone) == canonical_team_name(item.display)
                })
            });
            std::cmp::Reverse((
                is_primary,
                stone.map_or(0, |item| if item.revealed { 2 } else { 1 }),
            ))
        });
        members
    }
}

#[derive(Clone)]
struct ItemCandidate {
    key: String,
    item: TeamAssignedItem,
    score: f64,
}

fn assign_team_items(sets: &[ReplayMemberSet; 6]) -> [Option<TeamAssignedItem>; 6] {
    fn assign<'a>(
        candidates: &'a [Vec<ItemCandidate>; 6],
        index: usize,
        used: &mut Vec<&'a str>,
        current: &mut [Option<TeamAssignedItem>; 6],
        score: f64,
        best: &mut (f64, [Option<TeamAssignedItem>; 6]),
    ) {
        if index == candidates.len() {
            if score > best.0 {
                *best = (score, *current);
            }
            return;
        }
        let mut has_item = false;
        for candidate in &candidates[index] {
            if used.contains(&candidate.key.as_str()) {
                continue;
            }
            has_item = true;
            used.push(&candidate.key);
            current[index] = Some(candidate.item);
            assign(
                candidates,
                index + 1,
                used,
                current,
                score + candidate.score,
                best,
            );
            used.pop();
        }
        if !has_item {
            current[index] = None;
            assign(candidates, index + 1, used, current, score, best);
        }
    }

    let candidates = sets.map(|set| {
        let mut candidates: Vec<ItemCandidate> = Vec::new();
        for &(name, count) in set.items {
            let key = canonical_team_name(name);
            let score = 10_000.0 + f64::from(count);
            let item = TeamAssignedItem {
                display: name.trim(),
                revealed: true,
            };
            if let Some(previous) = candidates.iter_mut().find(|candidate| candidate.key == key) {
                if score > previous.score {
                    *previous = ItemCandidate { key, item, score };
                }
            } else {
                candidates.push(ItemCandidate { key, item, score });
            }
        }
        for &(name, display, usage) in set.usage_items {
            let key = canonical_team_name(name);
            if let Some(previous) = candidates.iter_mut().find(|candidate| candidate.key == key) {
                previous.score += usage;
            } else {
                candidates.push(ItemCandidate {
                    key,
                    item: TeamAssignedItem {
                        display,
                        revealed: false,
                    },
                    score: usage,
                });
            }
        }
        candidates.sort_by(|left, right| right.score.total_cmp(&left.score));
        candidates.truncate(6);
        candidates
    });
    let mut best = (f64::NEG_INFINITY, [None; 6]);
    assign(
        &candidates,
        0,
        &mut Vec::with_capacity(6),
        &mut [None; 6],
        0.0,
        &mut best,
    );
    best.1
}

#[derive(Clone, Copy, PartialEq)]
enum TeamResultRow {
    Showdown(ReplayTeamResult),
    Tournament(&'static str),
}

impl TeamResultRow {
    fn key(self) -> String {
        match self {
            Self::Showdown(team) => team.sets.map(|set| set.species).join("|"),
            Self::Tournament(key) => format!("t:{key}"),
        }
    }
}

#[derive(PartialEq)]
struct KeyedTeamResult {
    key: (String, usize),
    row: TeamResultRow,
}

fn keyed_team_results(rows: impl Iterator<Item = TeamResultRow>) -> std::rc::Rc<[KeyedTeamResult]> {
    let mut counts = std::collections::BTreeMap::new();
    rows.map(|row| {
        let key = row.key();
        let count = counts.entry(key.clone()).or_insert(0);
        *count += 1;
        KeyedTeamResult {
            key: (key, *count),
            row,
        }
    })
    .collect()
}

#[compost]
fn team_header(#[prop(into)] title: String, accent: Option<Color>, modifier: Option<Modifier>) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let mut style = theme.typography.label_medium;
    style.font_weight = 600;
    row()
        .modifier(modifier.unwrap_or_default())
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item_spacing(Dp(5.0))
        .children(move || {
            if let Some(accent) = accent {
                icon()
                    .painter(filled::MILITARY_TECH_SVG)
                    .size(Dp(18.0))
                    .tint(accent);
            }
            text(title.clone())
                .style(style)
                .shadow_optional(
                    accent.map(|color| compost_components::md3::text::TextShadow {
                        color,
                        offset: compost_ui::PxPosition::ZERO,
                        blur_sigma: 18.0,
                    }),
                )
                .color(accent.unwrap_or(theme.color_scheme.primary));
        });
}

#[compost]
fn team_row(
    #[prop(into)] name: String,
    fixture_controls: bool,
    grid: TeamGridMetrics,
    panel_width: Dp,
    navigate: Option<compost_ui::CallbackWith<DatabaseEntry>>,
) {
    let members = tournament_members(name.as_str(), None).map(TeamPanelMember::from);
    let (title, accent) = tournament_header(&name);
    let panel_modifier = Modifier::new().padding(compost_ui::Insets::new(
        Dp::ZERO,
        Dp(4.0),
        Dp::ZERO,
        Dp(10.0),
    ));
    if !fixture_controls {
        team_panel(title, members, grid, panel_width)
            .modifier(panel_modifier)
            .accent(accent)
            .navigate_optional(navigate);
        return;
    }
    let saved = remember(|| false);
    column()
        .modifier(panel_modifier.fill_max_width())
        .children(move || {
            let title = title.clone();
            let name = name.clone();
            row()
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    team_header(title.clone())
                        .accent(accent)
                        .modifier(Modifier::new().weight(1.0));
                    checkbox(saved.get())
                        .accessibility_label(format!("Save {name}"))
                        .on_toggle(move |next| saved.set(next));
                });
            spacer().modifier(Modifier::new().height(Dp(6.0)));
            team_grid(members, grid).navigate_optional(navigate);
        });
}

#[compost]
fn team_grid(
    members: [TeamPanelMember; 6],
    grid: TeamGridMetrics,
    navigate: Option<compost_ui::CallbackWith<DatabaseEntry>>,
    primary_toggle: Option<compost_ui::Callback>,
) {
    let shape = badges::rounded(12.0);
    let grout = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.color_scheme.outline_variant);
    column()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .clip_shape(shape)
                .border_with_shape(Dp(1.0), grout, shape)
                .background(grout),
        )
        .item_spacing(Dp(1.0))
        .children(move || {
            for start in (0..members.len()).step_by(grid.columns) {
                let primary_toggle = primary_toggle.clone();
                row()
                    .modifier(Modifier::new().fill_max_width())
                    .item_spacing(Dp(1.0))
                    .children(move || {
                        for (col, &member) in members
                            [start..(start + grid.columns).min(members.len())]
                            .iter()
                            .enumerate()
                        {
                            let toggle = if start == 0 && col == 0 {
                                primary_toggle.clone()
                            } else {
                                None
                            };
                            team_member_card(member, grid)
                                .modifier(Modifier::new().weight(1.0))
                                .navigate_optional(navigate)
                                .on_click_optional(toggle);
                        }
                    });
            }
        });
}

#[derive(Clone, Copy, Default, PartialEq)]
struct TeamMemberUsage {
    ability: Option<&'static str>,
    nature: Option<&'static str>,
    ev_summary: Option<&'static str>,
    moves: &'static [&'static str],
}

#[derive(Clone, Copy, PartialEq)]
struct TeamAssignedItem {
    display: &'static str,
    revealed: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct TeamPanelMember {
    species: &'static str,
    nature_override: Option<&'static str>,
    revealed_ability: Option<&'static str>,
    revealed_moves: [&'static str; 4],
    usage: TeamMemberUsage,
    assigned_item: Option<TeamAssignedItem>,
}

impl From<TeamMember> for TeamPanelMember {
    fn from(set: TeamMember) -> Self {
        let (species, nature_and_ability, item, ev_summary, revealed_moves) = set;
        let (nature, ability) = nature_and_ability
            .split_once(" · ")
            .unwrap_or((nature_and_ability, ""));
        Self {
            species,
            nature_override: (!nature.is_empty()).then_some(nature),
            revealed_ability: (!ability.is_empty()).then_some(ability),
            revealed_moves,
            usage: TeamMemberUsage {
                ev_summary: Some(ev_summary),
                ..Default::default()
            },
            assigned_item: (!item.is_empty()).then_some(TeamAssignedItem {
                display: item,
                revealed: true,
            }),
        }
    }
}

#[compost]
fn team_member_card(
    member: TeamPanelMember,
    grid: TeamGridMetrics,
    modifier: Option<Modifier>,
    navigate: Option<compost_ui::CallbackWith<DatabaseEntry>>,
    on_click: Option<compost_ui::Callback>,
) {
    use compost_components::md3::text::TextOverflow;

    let TeamPanelMember {
        species,
        nature_override,
        revealed_ability,
        revealed_moves,
        usage,
        assigned_item,
    } = member;
    let nature = nature_override.or(usage.nature);
    let ability = revealed_ability.or(usage.ability);
    let dex = team_member_dex(species);
    let reference = dex.unwrap_or_else(|| DatabaseEntry::reference(1, species));
    let enabled = on_click.is_some() || dex.is_some();
    let click = on_click.or_else(|| {
        dex.zip(navigate)
            .map(|(entry, navigate)| compost_ui::Callback::new(move || navigate.call(entry)))
    });
    let scheme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.color_scheme.clone());
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let frame = modifier
        .unwrap_or_default()
        .height(Dp(110.0))
        .background(scheme.surface)
        .clickable(ClickableArgs {
            enabled,
            ..material_click_args(
                click.unwrap_or_else(compost_ui::Callback::noop),
                interaction,
                ripple,
            )
        })
        .ripple_indication(interaction, ripple, scheme.on_surface);
    row()
        .modifier(frame.padding(compost_ui::Insets::new(Dp(6.0), Dp(8.0), Dp(8.0), Dp(8.0))))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .children(move || {
            column()
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .item_spacing(Dp(if grid.compact { 2.0 } else { 3.0 }))
                .children(move || {
                    let sprite_size = Dp(if grid.compact { 24.0 } else { 48.0 });
                    let sprite_bounds = Modifier::new().size(sprite_size, sprite_size);
                    entry_tooltip(reference, move || {
                        if let Some(entry) = dex {
                            database_sprite(entry, sprite_size);
                        } else {
                            spacer().modifier(sprite_bounds.clone());
                        }
                    });
                    if let Some(entry) = dex.filter(|entry| !entry.affinity.is_empty()) {
                        type_icon_group(entry.affinity)
                            .size(Dp(if grid.compact { 24.0 } else { 16.0 }))
                            .vertical(grid.compact);
                    }
                });
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            column()
                .modifier(Modifier::new().weight(1.2))
                .item_spacing(Dp(2.0))
                .children(move || {
                    let typography = compost_ui::use_context::<MaterialTheme>()
                        .expect("Poké Material theme")
                        .with(|theme| theme.typography);
                    let mut heading = typography.body_medium;
                    heading.font_weight = 600;
                    let muted = scheme.on_surface_variant;
                    let inferred = muted.with_alpha(0.45);
                    entry_tooltip(reference, move || {
                        text(reference.name)
                            .style(heading)
                            .max_lines(1)
                            .overflow(TextOverflow::Ellipsis);
                    });
                    row()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            if let Some(nature) = nature {
                                text(nature)
                                    .max_lines(1)
                                    .overflow(TextOverflow::Ellipsis)
                                    .style(
                                        compost_ui::use_context::<MaterialTheme>()
                                            .expect("Poké Material theme")
                                            .with(|theme| theme.typography.label_small),
                                    )
                                    .color(if nature_override.is_some() {
                                        muted
                                    } else {
                                        inferred
                                    });
                            }
                            if nature.is_some() && ability.is_some() {
                                text(" · ")
                                    .style(
                                        compost_ui::use_context::<MaterialTheme>()
                                            .expect("Poké Material theme")
                                            .with(|theme| theme.typography.label_small),
                                    )
                                    .color(muted);
                            }
                            if let Some(ability) = ability {
                                let entry = team_member_reference(3, ability);
                                let color = if revealed_ability.is_some() {
                                    muted
                                } else {
                                    inferred
                                };
                                entry_tooltip(entry, move || {
                                    let interaction = remember(InteractionState::new);
                                    let ripple = remember(RippleState::new);
                                    text(ability)
                                        .max_lines(1)
                                        .overflow(TextOverflow::Ellipsis)
                                        .style(typography.label_small)
                                        .color(color)
                                        .modifier(entry_click(
                                            entry,
                                            navigate,
                                            interaction,
                                            ripple,
                                            scheme.on_surface,
                                        ));
                                });
                            }
                        });
                    if let Some(item) = assigned_item {
                        text(item.display)
                            .style(typography.label_small)
                            .max_lines(1)
                            .overflow(TextOverflow::Ellipsis)
                            .color(if item.revealed { muted } else { inferred });
                    }
                    if let Some(stats) = usage.ev_summary.filter(|stats| !stats.trim().is_empty()) {
                        text(stats)
                            .style(typography.label_small)
                            .max_lines(2)
                            .overflow(TextOverflow::Ellipsis)
                            .color(inferred);
                    }
                });
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            column()
                .modifier(Modifier::new().weight(1.15))
                .cross_axis_alignment(CrossAxisAlignment::End)
                .item_spacing(Dp(2.0))
                .children(move || {
                    let revealed = revealed_moves.into_iter().filter(|label| {
                        !label.is_empty() && !label.eq_ignore_ascii_case("Struggle")
                    });
                    let mut moves = revealed.peekable();
                    let fallback = moves.peek().is_none();
                    for label in moves
                        .chain(usage.moves.iter().copied().filter(|_| fallback))
                        .take(4)
                    {
                        let entry = team_member_reference(2, label);
                        entry_tooltip(entry, move || {
                            let interaction = remember(InteractionState::new);
                            let ripple = remember(RippleState::new);
                            move_pill(entry.name, entry.affinity, entry.damage_class)
                                .stretch(true)
                                .show_type(grid.show_move_type)
                                .modifier(
                                    Modifier::new()
                                        .size_in(None, Some(Dp(160.0)), None, None)
                                        .fill_max_width()
                                        .then(entry_click(
                                            entry,
                                            navigate,
                                            interaction,
                                            ripple,
                                            scheme.on_surface,
                                        )),
                                );
                        });
                    }
                });
        });
}

fn tournament_members(team: &str, primary: Option<&str>) -> [TeamMember; 6] {
    ordered_team_members(*team_members(team), primary)
}

fn ordered_team_members(mut members: [TeamMember; 6], primary: Option<&str>) -> [TeamMember; 6] {
    members.sort_by_key(|(name, _, item, _, _)| {
        let is_primary = Some(*name) == primary;
        let has_mega_stone = TEAM_MEGA_FORMS.iter().any(|(stone, ..)| stone == item);
        std::cmp::Reverse((is_primary, has_mega_stone))
    });
    members
}

#[cfg(feature = "workflow-comparisons")]
#[derive(Clone, PartialEq)]
struct MetaTeamView {
    title: String,
    accent: Option<Color>,
    members: [TeamPanelMember; 6],
}

#[cfg(feature = "workflow-comparisons")]
fn fixture_meta_teams(entry: DatabaseEntry, replay: &[ReplayTeamResult]) -> Vec<MetaTeamView> {
    let required_stone = TEAM_MEGA_FORMS
        .iter()
        .find_map(|&(stone, display, _)| (entry.name == display).then_some(stone));
    if required_stone.is_none()
        && (entry.name.starts_with("Mega ") || entry.name.starts_with("Primal "))
    {
        return Vec::new();
    }
    let anchor = |members: &[TeamMember]| {
        members
            .iter()
            .find(|(name, _, item, _, _)| {
                team_member_dex(name).is_some_and(|base| base.id == entry.id)
                    && required_stone
                        .is_none_or(|stone| canonical_team_name(item) == canonical_team_name(stone))
            })
            .map(|member| member.0)
    };
    let ladder: Vec<_> = replay
        .iter()
        .copied()
        .filter(|team| team.wins > 0)
        .filter_map(|team| {
            team.sets.iter().find_map(|set| {
                (team_member_dex(set.species).is_some_and(|base| base.id == entry.id)
                    && required_stone.is_none_or(|stone| {
                        set.items.iter().any(|(item, _)| {
                            canonical_team_name(item) == canonical_team_name(stone)
                        })
                    }))
                .then_some((team, set.species))
            })
        })
        .collect();
    let mut selected = Vec::new();
    for threshold in [1800.0, 1700.0, 1600.0] {
        if let Some((index, _)) = ladder
            .iter()
            .enumerate()
            .filter(|(index, (team, _))| {
                !selected.contains(index)
                    && team.games() >= 5
                    && team.average_elo().unwrap_or(0.0) > threshold
            })
            .max_by(|(left_index, (left, _)), (right_index, (right, _))| {
                left.win_rate()
                    .total_cmp(&right.win_rate())
                    .then_with(|| right_index.cmp(left_index))
            })
        {
            selected.push(index);
        }
    }
    if let Some((index, _)) = ladder
        .iter()
        .enumerate()
        .filter(|(index, (team, _))| {
            !selected.contains(index) && team.average_elo().unwrap_or(0.0) > 1600.0
        })
        .max_by_key(|(index, (team, _))| (team.games(), std::cmp::Reverse(*index)))
    {
        selected.push(index);
    }
    for index in 0..ladder.len() {
        if selected.len() >= 6 {
            break;
        }
        if !selected.contains(&index) {
            selected.push(index);
        }
    }
    let mut ladder = selected.into_iter().map(|index| {
        let (team, primary) = ladder[index];
        MetaTeamView {
            title: team.header(),
            accent: None,
            members: team.view_members(Some(primary)),
        }
    });
    let mut matching: Vec<_> = TOURNAMENT_RESULTS
        .iter()
        .copied()
        .filter_map(|team| anchor(team.members).map(|primary| (team, primary)))
        .collect();
    matching.sort_by_key(|(team, _)| (team.placement, std::cmp::Reverse(team.date)));
    let premium: Vec<_> = matching
        .iter()
        .copied()
        .filter(|(team, _)| team.major_top_10())
        .take(2)
        .collect();
    let winner = matching.into_iter().find(|(team, _)| {
        !premium.iter().any(|(other, _)| other.key == team.key)
            && (team.placement == 1 || team.major_top_10())
    });
    let tournament = |(team, primary): (TournamentResult, &'static str)| {
        let (title, accent) = tournament_header(team.key);
        MetaTeamView {
            title,
            accent: Some(accent),
            members: tournament_members(team.key, Some(primary)).map(TeamPanelMember::from),
        }
    };
    let mut premium = premium.into_iter().map(tournament);
    let mut views = Vec::new();
    views.extend(premium.next());
    views.extend(ladder.next());
    views.extend(premium.next());
    views.extend(ladder.by_ref().take(4));
    views.extend(winner.map(tournament).or_else(|| ladder.next()));
    views
}

#[cfg(feature = "workflow-comparisons")]
#[compost]
fn pokemon_meta_teams(entry: DatabaseEntry, navigate: compost_ui::CallbackWith<DatabaseEntry>) {
    let views = remember(Vec::new);
    compost_ui::launch(entry, async move {
        views.set_if_changed(fixture_meta_teams(entry, REPLAY_RESULTS));
    });
    let views = views.get();
    if views.is_empty() {
        return;
    }
    let expanded = compost_ui::remember_with_key(entry.name, || true);
    database_collapsible_section_header("Teams", expanded.get(), move || {
        expanded.set(!expanded.get());
    });
    if expanded.get() {
        compost_components::boxed::box_with_constraints(
            move |constraints: compost_ui::Constraint| {
                let width = Dp::from(
                    constraints
                        .width
                        .resolve_max()
                        .unwrap_or(constraints.width.min),
                );
                let grid = TeamGridMetrics::for_panel_width(width);
                let views = views.clone();
                column()
                    .modifier(Modifier::new().fill_max_width())
                    .children(move || {
                        for (index, view) in views.iter().enumerate() {
                            team_panel(view.title.clone(), view.members, grid, width)
                                .accent_optional(view.accent)
                                .navigate_shared(navigate)
                                .has_primary(true)
                                .modifier(Modifier::new().padding(compost_ui::Insets::new(
                                    Dp::ZERO,
                                    Dp(if index == 0 { 2.0 } else { 14.0 }),
                                    Dp::ZERO,
                                    Dp::ZERO,
                                )));
                        }
                    });
            },
        )
        .modifier(Modifier::new().fill_max_width());
    }
}

#[compost]
fn team_panel(
    #[prop(into)] title: String,
    members: [TeamPanelMember; 6],
    grid: TeamGridMetrics,
    width: Dp,
    accent: Option<Color>,
    navigate: Option<compost_ui::CallbackWith<DatabaseEntry>>,
    has_primary: Option<bool>,
    modifier: Option<Modifier>,
) {
    column()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .children(move || {
            team_header(title.clone()).accent_optional(accent);
            spacer().modifier(Modifier::new().height(Dp(6.0)));
            if has_primary.unwrap_or(false) {
                let collapsed =
                    compost_ui::remember_with_key(members.map(|member| member.species), || true);
                if collapsed.get() {
                    collapsed_meta_team(members, grid, width, move || {
                        collapsed.set(false);
                    })
                    .navigate_optional(navigate);
                } else {
                    team_grid(members, grid)
                        .navigate_optional(navigate)
                        .primary_toggle(move || collapsed.set(true));
                }
            } else {
                team_grid(members, grid).navigate_optional(navigate);
            }
        });
}

#[compost]
fn collapsed_meta_team(
    members: [TeamPanelMember; 6],
    grid: TeamGridMetrics,
    panel_width: Dp,
    navigate: Option<compost_ui::CallbackWith<DatabaseEntry>>,
    on_expand: compost_ui::Callback,
) {
    let scheme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.color_scheme.clone());
    let panel_shape = badges::rounded(12.0);
    let strip_interaction = remember(InteractionState::new);
    let strip_ripple = remember(RippleState::new);
    let primary_weight = if panel_width >= Dp(470.0) { 1.0 } else { 1.5 };
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .clip_shape(panel_shape)
                .border_with_shape(Dp(1.0), scheme.outline_variant, panel_shape),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            team_member_card(members[0], grid)
                .modifier(Modifier::new().weight(primary_weight))
                .navigate_optional(navigate)
                .on_click_shared(on_expand.clone());
            boxed().modifier(
                Modifier::new()
                    .width(Dp(1.0))
                    .height(Dp(110.0))
                    .background(scheme.outline_variant),
            );
            boxed()
                .modifier(
                    Modifier::new()
                        .weight(1.0)
                        .height(Dp(110.0))
                        .background(scheme.surface)
                        .clickable(material_click_args(
                            on_expand.clone(),
                            strip_interaction,
                            strip_ripple,
                        ))
                        .ripple_indication(strip_interaction, strip_ripple, scheme.on_surface)
                        .padding_all(Dp(8.0)),
                )
                .alignment(Alignment::Center)
                .children(move || {
                    compost_components::boxed::box_with_constraints(
                        move |constraints: compost_ui::Constraint| {
                            let others = &members[1..];
                            let count = others.len().max(1);
                            let gap = Dp(6.0);
                            let sprite_size =
                                constraints.width.resolve_max().map_or(Dp(56.0), |width| {
                                    Dp(((Dp::from(width).0 - gap.0 * (count - 1) as f64)
                                        / count as f64)
                                        .clamp(20.0, 56.0))
                                });
                            row()
                                .main_axis_alignment(MainAxisAlignment::Center)
                                .cross_axis_alignment(CrossAxisAlignment::Center)
                                .item_spacing(gap)
                                .children(move || {
                                    for member in &members[1..] {
                                        let name = member.species;
                                        if let Some(entry) = team_member_dex(name) {
                                            entry_tooltip(entry, move || {
                                                database_sprite(entry, sprite_size);
                                            });
                                        } else {
                                            entry_tooltip(
                                                DatabaseEntry::reference(1, name),
                                                move || {
                                                    spacer().modifier(
                                                        Modifier::new()
                                                            .size(sprite_size, sprite_size),
                                                    );
                                                },
                                            );
                                        }
                                    }
                                });
                        },
                    );
                });
        });
}

#[compost]
pub fn team_results() {
    teams_screen(false);
}

#[doc(hidden)]
#[compost]
pub fn team_results_state_fixture() {
    teams_screen(true);
}

#[compost]
fn teams_screen(
    fixture_controls: bool,
    navigate: Option<compost_ui::CallbackWith<DatabaseEntry>>,
    pending_query: Option<State<Option<String>>>,
) {
    let teams = remember(move || {
        if fixture_controls {
            vec!["Team Alder", "Team Birch", "Team Cedar"]
        } else {
            TOURNAMENT_RESULTS.iter().map(|team| team.key).collect()
        }
    });
    let standalone = pending_query.is_none();
    let pending_query = match pending_query {
        Some(query) => query,
        None => remember(|| None),
    };
    let source = remember(move || {
        if standalone {
            1
        } else {
            team_preferences::source()
        }
    });
    let formats = remember(move || {
        if standalone {
            initial_team_formats()
        } else {
            team_preferences::formats()
        }
    });
    let scroll = remember(compost_components::md3::lazy_list::LazyListController::default);
    let query = remember(String::new);
    #[cfg(feature = "workflow-comparisons")]
    let search_value = remember(compost_components::md3::text_input::TextInputValue::default);
    let request = pending_query.get();
    compost_ui::launch(request.clone(), async move {
        if let Some(request) = request {
            #[cfg(feature = "workflow-comparisons")]
            search_value.set(compost_components::md3::text_input::TextInputValue {
                text: request.clone(),
                anchor: 0,
                caret: 0,
                composition: None,
            });
            query.set(request);
            pending_query.set(None);
        }
    });
    let applied_query = remember(String::new);
    let typed = query.get();
    compost_ui::launch(typed.clone(), async move {
        compost_ui::time::delay(std::time::Duration::from_millis(200)).await;
        applied_query.set_if_changed(typed);
    });
    let tournament_teams = remember(|| None::<std::rc::Rc<[KeyedTeamResult]>>);
    let showdown_teams = remember(|| None::<std::rc::Rc<[KeyedTeamResult]>>);
    let filter = formats.get();
    let search = applied_query.get();
    let filters = (filter.clone(), search.clone());
    compost_ui::launch(filters.clone(), async move {
        let teams = compost_ui::on(compost_ui::Dispatcher::Default, async move {
            let (formats, search) = filters;
            let query = TeamQuery::parse(halp_query_terms(&search));
            let mut teams: Vec<_> = REPLAY_RESULTS
                .iter()
                .copied()
                .filter(|team| team.games() >= 3 && team.win_rate() >= 40.0)
                .filter(|team| {
                    team_legal(
                        team.sets.iter().map(|set| team_member_dex(set.species)),
                        &formats,
                    )
                })
                .filter(|team| query.matches_showdown(*team))
                .collect();
            teams.sort_by(|left, right| {
                right
                    .average_elo()
                    .unwrap_or(-1.0)
                    .total_cmp(&left.average_elo().unwrap_or(-1.0))
                    .then_with(|| right.win_rate().total_cmp(&left.win_rate()))
            });
            teams
        })
        .await;
        showdown_teams.set_if_changed(Some(keyed_team_results(
            teams.into_iter().map(TeamResultRow::Showdown),
        )));
    });
    let candidates = teams.get();
    compost_ui::launch(
        (filter.clone(), search.clone(), candidates.clone()),
        async move {
            let filtered = compost_ui::on(compost_ui::Dispatcher::Default, async move {
                let query = TeamQuery::parse(halp_query_terms(&search));
                let mut filtered: Vec<_> = candidates
                    .into_iter()
                    .filter(|name| {
                        team_legal(
                            team_members(name)
                                .iter()
                                .map(|member| tournament_member_dex(member.0)),
                            &filter,
                        )
                    })
                    .filter(|name| {
                        let result = TournamentResult::for_fixture(name);
                        query.matches_tournament(
                            name,
                            result.map_or("international", |team| team.tier),
                            result.map_or("2026-11-20", |team| team.date),
                        )
                    })
                    .collect();
                if !fixture_controls {
                    filtered.sort_by_key(|name| {
                        TournamentResult::for_fixture(name)
                            .map_or((usize::MAX, std::cmp::Reverse("")), |team| {
                                (team.tier_placement(), std::cmp::Reverse(team.date))
                            })
                    });
                }
                filtered
            })
            .await;
            tournament_teams.set_if_changed(Some(keyed_team_results(
                filtered.into_iter().map(TeamResultRow::Tournament),
            )));
        },
    );
    material_theme().theme(poke_theme).child(move || {
        let scheme = compost_ui::use_context::<MaterialTheme>().expect("Poké Material theme").with(|theme| theme.color_scheme.clone());
        #[cfg(feature = "workflow-comparisons")]
        let editor = {
            let style = compost_ui::use_context::<MaterialTheme>().expect("Poké Material theme")
                .with(|theme| theme.typography.body_medium);
            remember(|| compost_components::md3::text_input::TextInputController::new(
                style.font_size, style.line_height,
            ))
        };
        let frame = Modifier::new().fill_max_size();
        let frame = if standalone { frame.background(scheme.background) } else { frame };
                column()
                    .modifier(frame.padding_all(Dp(12.0)))
                    .children(move || {

                        #[cfg(feature = "workflow-comparisons")]
                        poke_search::team_search_field(search_value, query).controller(editor);
                        #[cfg(not(feature = "workflow-comparisons"))]
                        compost_compose_lib::search_field(
                            query,
                            "Search… (charizard garchomp, elo>=1800, wr>50, matches>=10, tournament:regional, after:2026-01-01)",
                        ).accessibility_label("Search teams").accent(compost_ui::use_context::<MaterialTheme>().expect("Poké Material theme").with(|theme| theme.color_scheme.primary));
                        spacer().modifier(Modifier::new().height(Dp(8.0)));
                        row()
                            .item_spacing(Dp(8.0))
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                                compost_compose_lib::multi_select(
                                    ["Showdown", "Tournament"].map(compost_compose_lib::SelectOption::new).to_vec(),
                                    source.get(),
                                    move |index| {
                                        source.set(index);
                                        if !standalone { team_preferences::save_source(index); }
                                    },
                                ).accent(compost_ui::use_context::<MaterialTheme>().expect("Poké Material theme").with(|theme| theme.color_scheme.primary));
                                if FORMATS.is_empty() {
                                    spacer().modifier(Modifier::new().weight(1.0));
                                } else {
                                    compost_compose_lib::multi_select_dropdown(
                                        FORMATS.iter().map(|(label, _)| (*label).to_owned()).collect(),
                                        formats,
                                    )
                                    .all_label("All formats".to_owned())
                                    .allow_exclusion(true)
                                    .on_change(move |selection| {
                                        if !standalone { team_preferences::save_formats(selection); }
                                    })
                                    .modifier(Modifier::new().weight(1.0));
                                }
                                if fixture_controls { button()
                                    .text()
                                    .accessibility_label("Refresh team results")
                                    .on_click(move || {
                                        teams.set(vec![
                                            "Team Dogwood",
                                            "Team Cedar",
                                            "Team Alder",
                                            "Team Birch",
                                        ]);
                                    })
                                    .child(|| {
                                        text("Refresh");
                                    }); }
                            });
                        spacer().modifier(Modifier::new().height(Dp(8.0)));
                        let rows = if source.get() == 1 { tournament_teams.get() } else { showdown_teams.get() };
                        let Some(rows) = rows else {
                            spacer().modifier(Modifier::new().fill_max_size());
                            return;
                        };
                        text(format!(
                            "{} {}",
                            rows.len(),
                            if rows.len() == 1 { "team" } else { "teams" }
                        ))
                        .style(compost_ui::use_context::<MaterialTheme>().expect("Poké Material theme").with(|theme| theme.typography.label_medium))
                        .color(scheme.on_surface_variant)
                        .modifier(Modifier::new().padding(compost_ui::Insets::new(
                            Dp::ZERO, Dp::ZERO, Dp::ZERO, Dp(4.0),
                        )));

                        let viewport_bounds = Modifier::new().fill_max_size();
                        if rows.is_empty() {
                            boxed()
                                .modifier(viewport_bounds)
                                .alignment(Alignment::Center)
                                .children(|| { text("No teams match.").color(compost_ui::use_context::<MaterialTheme>().expect("Poké Material theme").with(|theme| theme.color_scheme.on_surface_variant)); });
                        } else {
                            let viewport = remember(ScrollableController::new);
                            compost_components::boxed::box_with_constraints(move |constraints: compost_ui::Constraint| {
                                    use compost_components::md3::scrollable::ScrollBarBehavior;

                                    let width = Dp::from(constraints.width.resolve_max().unwrap_or(constraints.width.min));
                                    let panel_width = Dp(width.0 - 12.0);
                                    let metrics = TeamGridMetrics::for_panel_width(panel_width);
                                    let rows = rows.clone();
                                    boxed().modifier(Modifier::new().fill_max_size()).children(move || {
                                    let keys = rows.clone();
                                    let rows = rows.clone();
                                    lazy_column()
                                        .controller(scroll)
                                        .viewport_controller(viewport)
                                        .modifier(compost_compose_lib::middle_click_auto_scroll(Modifier::new()
                                            .fill_max_size()
                                            .padding(compost_ui::Insets::new(
                                                Dp::ZERO, Dp::ZERO, Dp(12.0), Dp::ZERO,
                                            )), viewport))
                                        .scrollbar_behavior(ScrollBarBehavior::Hidden)
                                        .keep_composed_items(fixture_controls)
                                        .estimated_item_size(metrics.item_height())
                                        .items_with_key_shared(
                                            rows.len(),
                                            move |index| keys[index].key.clone(),
                                            RenderSlotWith::new(move |index: usize| {
                                                match rows[index].row {
                                                    TeamResultRow::Tournament(name) => {
                                                        team_row(name, fixture_controls, metrics, panel_width).navigate_optional(navigate);
                                                    }
                                                    TeamResultRow::Showdown(team) => {
                                                        team_panel(team.header(), team.view_members(None), metrics, panel_width)
                                                            .modifier(Modifier::new().padding(compost_ui::Insets::new(Dp::ZERO, Dp(4.0), Dp::ZERO, Dp(10.0))))
                                                            .navigate_optional(navigate);
                                                    }
                                                }
                                            }),
                                        );
                                    database_scrollbar(viewport);
                                    });
                                }).modifier(viewport_bounds);
                        }
                    });
    });
}

fn initial_team_formats() -> compost_compose_lib::FilterSelection {
    let mut formats = compost_compose_lib::FilterSelection::default();
    if let Some(index) = FORMATS.iter().position(|(label, _)| *label == "M-C") {
        formats.toggle(index, false);
    }
    formats
}

fn team_legal(
    members: impl Iterator<Item = Option<DatabaseEntry>> + Clone,
    selection: &compost_compose_lib::FilterSelection,
) -> bool {
    let fits = |formats: &std::collections::BTreeSet<usize>| {
        members.clone().all(|entry| {
            entry.is_some_and(|entry| {
                formats.iter().any(|&index| {
                    FORMATS
                        .get(index)
                        .is_some_and(|(label, ids)| entry.allowed_in_format(label, ids))
                })
            })
        })
    };
    (selection.included().is_empty() || fits(selection.included()))
        && (selection.excluded().is_empty() || !fits(selection.excluded()))
}

#[cfg(test)]
mod team_source_tests {
    use super::*;

    #[cfg(feature = "workflow-comparisons")]
    #[test]
    fn ability_details_include_regional_mega_and_hidden_ability_holders() {
        let ability = DATABASE_ENTRIES
            .iter()
            .copied()
            .find(|entry| entry.kind == 3 && entry.name == "Snow Warning")
            .unwrap();
        let mut names: Vec<_> = referenced_pokemon_fixture(ability)
            .unwrap()
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "Abomasnow",
                "Alolan Ninetales",
                "Alolan Vulpix",
                "Amaura",
                "Aurorus",
                "Mega Abomasnow",
                "Mega Froslass",
                "Snover",
                "Vanilluxe",
            ]
        );
    }

    #[test]
    fn team_filters_resolve_the_requested_form_and_its_regulation() {
        assert_eq!(
            team_member_dex("Aegislash").unwrap().name,
            "Aegislash Shield"
        );
        assert_eq!(
            team_member_dex("Lycanroc-Dusk").unwrap().name,
            "Lycanroc Dusk"
        );
        assert_eq!(
            team_member_dex("Raichu-Mega-Y").unwrap().name,
            "Mega Raichu Y"
        );

        let mut selection = compost_compose_lib::FilterSelection::default();
        selection.toggle(
            FORMATS
                .iter()
                .position(|(name, _)| *name == "Reg H")
                .unwrap(),
            false,
        );
        assert!(team_legal(
            ["Abomasnow"].into_iter().map(team_member_dex),
            &selection
        ));
        assert!(!team_legal(
            ["Abomasnow-Mega"].into_iter().map(team_member_dex),
            &selection
        ));
    }

    #[test]
    fn tournament_team_filters_recognize_regional_forms_by_slug_and_display_name() {
        let team = TournamentResult::for_fixture("451:7628:1").unwrap();
        let formats = initial_team_formats();
        assert!(team_legal(
            team.members
                .iter()
                .map(|member| tournament_member_dex(member.0)),
            &formats
        ));
        for search in ["hisuian arcanine", "arcanine-hisui"] {
            let query = TeamQuery::parse(halp_query_terms(search));
            assert!(query.matches_tournament(team.key, team.tier, team.date));
        }
    }

    #[test]
    fn replay_set_assignment_reserves_a_shared_item_for_its_revealed_holder() {
        let mut sets = [ReplayMemberSet::default(); 6];
        sets[0].usage_items = &[
            ("focussash", "Focus Sash", 86.0),
            ("lifeorb", "Life Orb", 14.0),
        ];
        sets[1].items = &[("Focus Sash", 2)];
        sets[1].usage_items = &[("focussash", "Focus Sash", 19.0)];

        let assigned = assign_team_items(&sets);
        assert_eq!(
            assigned[0].map(|item| (item.display, item.revealed)),
            Some(("Life Orb", false))
        );
        assert_eq!(
            assigned[1].map(|item| (item.display, item.revealed)),
            Some(("Focus Sash", true))
        );
        assert!(assigned[2..].iter().all(Option::is_none));
    }

    #[test]
    fn replay_filter_excludes_missing_elo_and_respects_inclusive_thresholds() {
        let mut replay = ReplayTeamResult {
            wins: 3,
            losses: 2,
            players: &[("Rated", 1800), ("Unrated", 0)],
            sets: REPLAY_RESULTS[0].sets,
        };
        let query = TeamQuery::parse(halp_query_terms("elo>=1800 wr=60 matches:5 !elo>1900"));
        assert!(query.matches_showdown(replay));
        assert!(!query.matches_tournament("Team Alder", "international", "2026-11-20"));
        replay.players = &[("Unrated", 0)];
        assert!(!query.matches_showdown(replay));
    }
}

#[cfg(feature = "workflow-comparisons")]
fn dota_fixture_hero_count() -> usize {
    HERO_GROUPS.iter().map(|(_, heroes)| heroes.len()).sum()
}

#[compost]
pub fn hero_browser() {
    material_theme().theme(dota_theme).child(|| {
        hero_browser_content();
    });
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
enum HeroTabSelection {
    #[default]
    Home,
    Hero {
        hero: Option<&'static str>,
        name_override: Option<String>,
        pinned: bool,
    },
}

impl HeroTabSelection {
    fn pinned(hero: &'static str, from_grid: bool) -> Self {
        Self::Hero {
            hero: Some(hero),
            name_override: from_grid.then(|| hero.to_owned()),
            pinned: true,
        }
    }

    fn browser_location(&self, url: &str) -> Option<Self> {
        let url = url.trim();
        if url.is_empty() || url.starts_with("about:") || url.starts_with("data:") {
            return None;
        }
        let (hero, pinned) = match self {
            Self::Home => (None, false),
            Self::Hero { hero, pinned, .. } => (*hero, *pinned),
        };
        if url.contains("dota2protracker.com/heroes") {
            return (!pinned).then_some(Self::Home);
        }
        let (_, path) = url.split_once("dota2protracker.com/hero/")?;
        let path = path.split(['?', '#']).next()?.trim_matches('/');
        let mut bytes = path.bytes();
        let mut decoded = Vec::with_capacity(path.len());
        while let Some(byte) = bytes.next() {
            decoded.push(match byte {
                b'+' => b' ',
                b'%' => {
                    let high = char::from(bytes.next()?).to_digit(16)?;
                    let low = char::from(bytes.next()?).to_digit(16)?;
                    (high * 16 + low) as u8
                }
                other => other,
            });
        }
        let name = String::from_utf8_lossy(&decoded);
        (!name.trim().is_empty()).then(|| Self::Hero {
            hero,
            name_override: Some(name.into_owned()),
            pinned,
        })
    }
}

#[compost]
fn hero_browser_content(
    initial_hero: Option<&'static str>,
    game_hero: Option<&'static str>,
    selected_position: Option<usize>,
    game_facet: Option<usize>,
) {
    let selected = remember(HeroTabSelection::default);
    compost_ui::launch(initial_hero, async move {
        selected.set_if_changed(initial_hero.map_or(HeroTabSelection::Home, |hero| {
            HeroTabSelection::pinned(hero, false)
        }));
    });
    column()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            let mut trail = Vec::new();
            let destination = selected.get();
            if let HeroTabSelection::Hero {
                hero: Some(name), ..
            } = &destination
                && roster_contains_hero(name)
            {
                let name = *name;
                let item = destination.clone();
                trail.push(compost_compose_lib::Breadcrumb {
                    label: name.into(),
                    icon: None,
                    activate: compost_ui::Callback::new(move || {
                        selected.set_if_changed(item.clone());
                    }),
                });
            }
            compost_compose_lib::breadcrumbs(trail, "HEROES", move || {
                selected.set_if_changed(HeroTabSelection::Home);
            })
            .modifier(Modifier::new().fill_max_width());
            compost_ui::key(destination.clone(), move || {
                if let HeroTabSelection::Hero {
                    hero,
                    name_override,
                    ..
                } = destination
                {
                    dota_hero_browser_destination(
                        Modifier::new().fill_max_width().offset(Dp::ZERO, Dp(-1.25)),
                    )
                    .hero_optional(hero)
                    .name_override_optional(name_override)
                    .force_heroes_home(false)
                    .game_hero_optional(game_hero)
                    .game_facet_optional(game_facet)
                    .selected_position_optional(selected_position)
                    .on_url_changed(move |url: String| {
                        let next = selected.with(|selection| selection.browser_location(&url));
                        if let Some(next) = next {
                            selected.set_if_changed(next);
                        }
                    })
                    .browser_modifier(Modifier::new().background(srgb(0x11, 0x11, 0x11)));
                } else {
                    hero_grid_browser(selected).modifier(
                        Modifier::new()
                            .background(srgb(0x11, 0x11, 0x11))
                            .fill_max_width()
                            .weight(1.0),
                    );
                }
            });
            spacer().modifier(Modifier::new().height(Dp(12.0)));
        });
}

#[compost]
fn dota_hero_browser_destination(
    modifier: Modifier,
    hero: Option<&'static str>,
    name_override: Option<String>,
    force_heroes_home: Option<bool>,
    game_hero: Option<&'static str>,
    selected_position: Option<usize>,
    suggested_facet: Option<usize>,
    game_facet: Option<usize>,
    on_url_changed: Option<compost_ui::CallbackWith<String>>,
    browser_modifier: Option<Modifier>,
) {
    let name = match hero {
        Some(hero) => {
            if roster_contains_hero(hero) {
                hero
            } else {
                name_override.as_deref().unwrap_or("Unknown")
            }
        }
        None => game_hero
            .filter(|hero| roster_contains_hero(hero))
            .unwrap_or("None"),
    };
    let url = if force_heroes_home.unwrap_or(false) || matches!(name, "None" | "Unknown") {
        "https://dota2protracker.com/heroes".to_owned()
    } else {
        let encoded: String = name
            .bytes()
            .map(|byte| match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                    char::from(byte).to_string()
                }
                _ => format!("%{byte:02X}"),
            })
            .collect();
        format!("https://dota2protracker.com/hero/{encoded}")
    };
    column().modifier(modifier).children(move || {
        spacer().modifier(Modifier::new().height(Dp::ZERO));
        halp_browser(url.clone())
            .on_url_changed_optional(on_url_changed.clone())
            .current_hero_optional(hero.or(game_hero))
            .selected_position_optional(selected_position)
            .suggested_facet_optional(suggested_facet)
            .game_facet_optional(game_facet)
            .modifier(
                browser_modifier
                    .clone()
                    .unwrap_or_default()
                    .fill_max_width()
                    .weight(1.0),
            );
    });
}

fn roster_contains_hero(name: &str) -> bool {
    HERO_GROUPS
        .iter()
        .any(|(_, heroes)| heroes.iter().any(|(entry, _)| *entry == name))
}

#[compost]
fn hero_grid_browser(selected: State<HeroTabSelection>, modifier: Option<Modifier>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let query = remember(String::new);
    let search = remember(|| {
        compost_components::md3::text_input::TextInputController::new(Dp(16.0), Some(Dp(24.0)))
    });
    compost_ui::launch_once(async move {
        compost_ui::time::delay(std::time::Duration::from_millis(50)).await;
        search.with(|field| field.request_focus());
    });

    let search_query = query.get();
    let sections = compost_ui::remember_with_key(search_query.clone(), || {
        let query = search_query.to_lowercase();
        let blank = query.trim().is_empty();
        let mut sections = Vec::new();
        for ((attribute, heroes), code) in HERO_GROUPS
            .iter()
            .copied()
            .zip(["str", "agi", "int", "all"])
        {
            let mut matches: Vec<_> = heroes
                .iter()
                .copied()
                .filter(|(name, attack)| {
                    blank
                        || [*name, code, *attack]
                            .iter()
                            .any(|value| value.to_lowercase().contains(&query))
                        || images::hero_internal_name(name)
                            .is_some_and(|internal| internal.contains(&query))
                })
                .map(|(name, _)| name)
                .collect();
            if !matches.is_empty() {
                matches.sort_unstable();
                sections.push((attribute, matches));
            }
        }
        std::rc::Rc::new(sections)
    });
    column()
        .modifier(modifier.unwrap_or_default().fill_max_size())
        .children(move || {
            text_field()
                .modifier(Modifier::new().fill_max_width().padding_all(Dp(16.0)))
                .controller(search)
                .outlined()
                .line_limit(compost_components::md3::text_field::TextFieldLineLimit::SingleLine)
                .placeholder("Search heroes...")
                .on_change(move |value| {
                    query.set(value.clone());
                    value
                });

            let sections = sections.get();
            let keys = sections.clone();
            lazy_column()
                .modifier(
                    Modifier::new()
                        .fill_max_size()
                        .padding_symmetric(Dp(16.0), Dp::ZERO),
                )
                .scrollbar_behavior(compost_components::md3::scrollable::ScrollBarBehavior::Hidden)
                .estimated_item_size(Dp(100.0))
                .items_with_key_shared(
                    sections.len() * 2,
                    move |index| (keys[index / 2].0, index % 2),
                    RenderSlotWith::new(move |index: usize| {
                        let (attribute, heroes) = &sections[index / 2];
                        if index % 2 == 0 {
                            let theme = material.get();
                            text(*attribute)
                                .style(theme.typography.title_medium)
                                .color(theme.color_scheme.primary)
                                .modifier(Modifier::new().padding(compost_ui::Insets::new(
                                    Dp::ZERO,
                                    Dp(16.0),
                                    Dp::ZERO,
                                    Dp(8.0),
                                )));
                        } else {
                            let heroes = heroes.clone();
                            flow_row()
                                .modifier(Modifier::new().fill_max_width())
                                .item_spacing(Dp(4.0))
                                .line_spacing(Dp(4.0))
                                .children(move || {
                                    for &name in &heroes {
                                        hero_grid_portrait(name, move || {
                                            selected.set(HeroTabSelection::pinned(name, true))
                                        });
                                    }
                                });
                            spacer().modifier(Modifier::new().height(Dp(8.0)));
                        }
                    }),
                );
        });
}

#[compost]
fn hero_grid_portrait(#[prop(into)] name: String, activate: compost_ui::Callback) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let theme = material.get();
    let scheme = theme.color_scheme;
    let shape = badges::rounded(4.0);
    let hover = remember(InteractionState::new);
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let mut frame = Modifier::new()
        .width(Dp(96.0))
        .aspect_ratio(235.0 / 272.0)
        .clip_shape(shape)
        .hoverable(hover, true);
    if hover.with(InteractionState::is_hovered) {
        frame = frame.border_with_shape(Dp(2.0), scheme.primary, shape);
    }
    let frame = frame
        .clickable(material_click_args(activate, interaction, ripple))
        .ripple_indication(interaction, ripple, scheme.on_surface);
    boxed().modifier(frame).children(move || {
        dota_portrait_tooltip(name.clone(), hover);
        if let Some(portrait) = images::portrait(&name) {
            image()
                .content_scale(compost_components::image::ContentScale::Crop)
                .painter(portrait)
                .modifier(Modifier::new().fill_max_size().semantics(
                    compost_foundation::modifier::SemanticsArgs {
                        role: Some(compost_ui::accesskit::Role::Image),
                        label: Some(name.clone()),
                        ..Default::default()
                    },
                ));
        } else {
            boxed()
                .modifier(
                    Modifier::new()
                        .fill_max_size()
                        .background(scheme.surface_variant),
                )
                .alignment(Alignment::Center)
                .children(move || {
                    text("?")
                        .style(material.with(|theme| theme.typography.headline_medium.clone()))
                        .color(scheme.on_surface_variant);
                });
        }
    });
}
