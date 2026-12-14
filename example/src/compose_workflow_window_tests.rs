use std::time::Duration;

use compost_components::{
    column::column,
    md3::{button::button, text::text, theme::material_theme},
};
use compost_ui::{
    MOUSE_POINTER_ID, PressKeyEventType, PxPosition, testing::UiTest, winit::keyboard::NamedKey,
};

use super::{
    DotaAppError, DotaScoringWeights, DotaTrainingPresentation, HeroTabSelection, dota_api_keys,
    dota_evaluator_settings, dota_halp, dota_theme, draft_portrait, hero_grid_portrait,
    poke_tv_window,
};

pub(super) type DatabaseScrollProbe = compost_ui::testing::TestProbe<
    Option<compost_ui::State<compost_components::md3::scrollable::ScrollableController>>,
>;

#[compost_ui::compost]
fn poke_database_scroll_root(probe: DatabaseScrollProbe) {
    compost_ui::provide_context(probe, || {
        super::poke_window();
    });
}

#[test]
fn poke_database_keeps_twelve_successive_wheel_notches_at_two_cursor_positions() {
    use compost_ui::{ScrollDeltaUnit, ScrollEventContent, ScrollEventSource};

    let reference = [9, 34, 77, 102, 145, 170, 213, 238, 281, 306, 349, 375];
    let column_marker = |ui: &UiTest<'_>| {
        ui.inspect_accessibility()
            .expect("Poké Database semantics")
            .reading_order()
            .find_map(|(_, node)| {
                (node.role() == compost_ui::accesskit::Role::Label
                    && node.label() == Some("Aerodactyl"))
                .then(|| node.bounds())
                .flatten()
                .filter(|bounds| bounds.x0 < 200.0)
                .map(|bounds| bounds.y0)
            })
            .expect("Aerodactyl result row label is visible across the replay")
    };
    for (y, hover_frames) in [(600.0, 2), (600.0, 24), (660.0, 24)] {
        let probe = DatabaseScrollProbe::default();
        let mut ui = UiTest::new()
            .viewport(1778, 1144)
            .scale_factor(1.5)
            .record_scene()
            .content(|| {
                poke_database_scroll_root(probe.clone());
            });
        ui.frames(24);
        let point = PxPosition::from_f32_xy(220.0, y);
        ui.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(218.0, y - 2.0));
        ui.frame();
        ui.pointer_move(MOUSE_POINTER_ID, point);
        ui.frames(hover_frames);
        let viewport = probe.get().expect("Poké Database result viewport");
        let height = ui.run(|| viewport.with(|v| v.visible_size().height.raw()));
        assert_eq!(height, 868);
        let initial_marker = column_marker(&ui);
        for direction in [-1.0, 1.0] {
            let initial = ui.run(|| viewport.with(|v| v.child_position().y));
            let label_origin = column_marker(&ui);
            for (step, expected) in reference.into_iter().enumerate() {
                ui.pointer_scroll_event(
                    MOUSE_POINTER_ID,
                    point,
                    ScrollEventContent {
                        delta_x: 0.0,
                        delta_y: direction,
                        unit: ScrollDeltaUnit::Line,
                        source: ScrollEventSource::Wheel,
                    },
                );
                ui.frames(1);
                let position = ui.run(|| viewport.with(|v| v.child_position().y));
                assert_eq!(
                    (position - initial).abs().round() as i32,
                    expected,
                    "cursor {y}, hover {hover_frames} frames, direction {direction}"
                );
                let expected_label = if direction > 0.0 && step == 10 {
                    350
                } else {
                    expected
                };
                assert_eq!(
                    (column_marker(&ui) - label_origin).abs(),
                    f64::from(expected_label),
                    "cursor {y}, hover {hover_frames} frames, direction {direction}, notch {}",
                    step + 1
                );
            }
            for expected_label in [409, 434, 459, 484, 509, 521] {
                ui.frames(1);
                assert_eq!(
                    (column_marker(&ui) - label_origin).abs(),
                    f64::from(expected_label)
                );
            }
            ui.frames(30);
            let expected_marker = if direction < 0.0 {
                initial_marker - 521.0
            } else {
                initial_marker
            };
            assert_eq!(
                column_marker(&ui),
                expected_marker,
                "settled cursor {y}, hover {hover_frames} frames, direction {direction}"
            );
        }
    }
}

fn visible(ui: &UiTest<'_>, value: &str) -> bool {
    ui.inspect_accessibility()
        .expect("window tree")
        .reading_order()
        .any(|(_, node)| !node.is_hidden() && [node.label(), node.value()].contains(&Some(value)))
}

#[test]
fn poke_tab_clicks_replace_the_previous_body_on_every_return() {
    let mut ui = UiTest::new()
        .viewport(1778, 1144)
        .scale_factor(1.5)
        .content(super::poke_window);
    ui.frames(3);
    assert!(visible(&ui, "Abomasnow"));
    let switch = |ui: &mut UiTest<'_>, label: &str, round: u64| {
        if round % 2 == 0 {
            let bounds = ui.accessibility_node(label).1.bounds().expect("tab bounds");
            let point = PxPosition::from_f32_xy(
                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                ((bounds.y0 + bounds.y1) / 2.0) as f32,
            );
            ui.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            ui.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            ui.advance(Duration::from_millis(150 * round));
        } else {
            click_at_fraction(ui, label, 0.5);
        }
        ui.frames(3);
    };
    for round in 1..=10 {
        switch(&mut ui, "Teams", round);
        assert!(visible(&ui, "Showdown"), "Teams, round {round}");
        assert!(visible(&ui, "Tournament"), "Teams, round {round}");
        assert!(!visible(&ui, "Ability"), "Teams, round {round}");

        switch(&mut ui, "Database", round);
        assert!(visible(&ui, "Ability"), "Database, round {round}");
        assert!(visible(&ui, "Abomasnow"), "Database, round {round}");
        assert!(!visible(&ui, "Tournament"), "Database, round {round}");
    }
}

#[test]
fn draft_view_retains_an_incomplete_detection_until_an_explicit_clear() {
    use super::{DotaDraftObservation, DotaDraftPresentation, DotaDraftSnapshot, dota_draft};

    let update = compost_ui::testing::TestProbe::new(None);
    let selected = compost_ui::testing::TestProbe::new(None);
    let mut ui = UiTest::new().viewport(1200, 800).content(|| {
        let update = update.clone();
        let selected = selected.clone();
        material_theme().theme(dota_theme).child(move || {
            let observation = compost_ui::remember(|| None);
            let role = compost_ui::remember(|| 1);
            update.set(Some(observation));
            selected.set(Some(role));
            let engine = compost_ui::remember(|| 0);
            dota_draft(role, engine, |_| {}).presentation(DotaDraftPresentation {
                observation: observation.get(),
                ..Default::default()
            });
        });
    });
    ui.frames(5);
    let observation = update.get().unwrap();
    assert_eq!(selected.get().unwrap().get(), 4);
    assert!(visible(&ui, "NO DRAFT DETECTED"));
    observation.set(Some(DotaDraftObservation::Snapshot(DotaDraftSnapshot {
        mode: Some("Captain’s Mode"),
        dire_bans: &["Axe"],
        ..Default::default()
    })));
    ui.frames(5);
    assert!(visible(&ui, "Captain’s Mode"));
    for incomplete in [
        Some(DotaDraftObservation::Snapshot(DotaDraftSnapshot {
            mode: Some("All Pick"),
            ..Default::default()
        })),
        None,
    ] {
        observation.set(incomplete);
        ui.frames(5);
        assert!(visible(&ui, "Captain’s Mode"));
    }
    observation.set(Some(DotaDraftObservation::Empty));
    ui.frames(5);
    assert!(visible(&ui, "NO DRAFT DETECTED"));
}

#[test]
fn the_regulation_stamp_exposes_its_original_label_and_rotated_image_bounds() {
    use compost_components::{alignment::Alignment, boxed::boxed};
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Dp, Modifier, accesskit::Role};

    for (density, extent) in [(1.0, 128), (1.5, 192)] {
        let mut view = UiTest::new()
            .viewport(extent, extent)
            .scale_factor(density)
            .content(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size())
                    .alignment(Alignment::Center)
                    .children(|| {
                        super::regulation_stamp("m-a".to_owned())
                            .modifier(Modifier::new().size(Dp(100.0), Dp(100.0)));
                    });
            });
        view.frames(2);
        let semantics = view.inspect_accessibility().unwrap();
        let (_, image) = semantics
            .reading_order()
            .find(|(_, node)| {
                node.role() == Role::Image && node.label() == Some("Legal in Regulation m-a")
            })
            .expect("stamp image with its regulation label");
        let bounds = image.bounds().unwrap();
        for value in [bounds.x0, bounds.y0] {
            assert!((value - 6.79386 * density).abs() < 0.001);
        }
        for value in [bounds.x1, bounds.y1] {
            assert!((value - 121.20614 * density).abs() < 0.001);
        }
    }
}

#[test]
fn typing_from_the_database_pane_focuses_search_and_preserves_the_next_key() {
    use compost_ui::winit::{
        event::ElementState,
        keyboard::{Key, KeyCode, KeyLocation, PhysicalKey},
    };

    let mut ui = UiTest::new()
        .viewport(1200, 800)
        .content(super::poke_window);
    ui.frames(3);
    for (letter, code) in [("a", KeyCode::KeyA), ("b", KeyCode::KeyB)] {
        ui.inject_key_event(compost_ui::KeyboardEvent {
            physical_key: PhysicalKey::Code(code),
            logical_key: Key::Character(letter.into()),
            text: Some(letter.into()),
            location: KeyLocation::Standard,
            state: ElementState::Pressed,
            repeat: false,
        });
    }
    ui.frames(3);
    let tree = ui.inspect_accessibility().unwrap();
    let field = tree
        .get(tree.focus())
        .expect("focused database search field");
    assert_eq!(field.role(), compost_ui::accesskit::Role::TextInput);
    assert_eq!(field.value(), Some("ab"));
}

#[test]
fn decorated_search_uses_the_whole_field_for_focus_and_keeps_clear_independently_clickable() {
    let ui = UiTest::new().viewport(320, 80).scale_factor(1.0);
    let query = ui.state("abcdefgh".to_owned());
    let clear_count = ui.state(0);
    let mut ui = ui.content(move || {
        material_theme().child(move || {
            compost_compose_lib::search_field(query, "Search")
                .accessibility_label("Filter")
                .on_clear(move || {
                    clear_count.with_mut(|count| *count += 1);
                    query.set(String::new());
                });
        });
    });
    ui.frames(3);
    let (editor, field) = ui.accessibility_node("Filter");
    let bounds = field.bounds().unwrap();
    assert_eq!(bounds.width(), 320.0);
    assert_eq!(bounds.height(), 40.0);
    // At 36 dp the editable text begins just after the leading icon, gap and padding.
    click_at_position(&mut ui, PxPosition::from_f32_xy(36.0, 20.0));
    ui.frames(2);
    assert_eq!(ui.inspect_accessibility().unwrap().focus(), editor);
    ui.inject_text("!");
    ui.frames(2);
    assert_eq!(query.get(), "!abcdefgh");
    click_at_fraction(&mut ui, "Clear search", 0.5);
    ui.frames(2);
    assert_eq!(clear_count.get(), 1);
    assert!(query.get().is_empty());
    click_at_position(&mut ui, PxPosition::from_f32_xy(3.0, 20.0));
    ui.frames(2);
    assert_eq!(
        ui.inspect_accessibility().unwrap().focus(),
        ui.accessibility_node("Filter").0
    );
    ui.inject_text("typed from the margin");
    ui.frames(2);
    assert_eq!(query.get(), "typed from the margin");
}

#[test]
fn the_pokedex_setting_label_and_switch_have_independent_hit_areas() {
    use compost_ui::accesskit::{Role, Toggled};

    let mut ui = UiTest::new()
        .viewport(1200, 800)
        .content(super::poke_window);
    ui.frames(3);
    click_at_fraction(&mut ui, "Settings", 0.5);
    ui.frames(3);
    let label = ui
        .accessibility_node("Show Pokédex number (detail view + table column)")
        .1
        .bounds()
        .unwrap();
    let switch = |ui: &UiTest<'_>| {
        ui.inspect_accessibility()
            .unwrap()
            .reading_order()
            .find_map(|(_, node)| {
                let bounds = node.bounds()?;
                (node.role() == Role::Switch && bounds.y0 < label.y1 && bounds.y1 > label.y0)
                    .then_some((bounds, node.toggled()))
            })
            .expect("switch on the Pokédex row")
    };
    let (track, initial) = switch(&ui);
    assert_eq!(initial, Some(Toggled::False));
    for (bounds, expected) in [(label, Toggled::False), (track, Toggled::True)] {
        let point = PxPosition::from_f64_arr2([
            (bounds.x0 + bounds.x1) * 0.5,
            (bounds.y0 + bounds.y1) * 0.5,
        ]);
        ui.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
        ui.frame();
        ui.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
        ui.frames(3);
        assert_eq!(switch(&ui), (track, Some(expected)));
    }
}

#[test]
fn tv_screenshot_shortcut_shows_and_expires_the_capture_result() {
    let mut ui = UiTest::new()
        .viewport(1200, 800)
        .auto_advance(false)
        .content(poke_tv_window);
    ui.frames(3);
    ui.press_key(NamedKey::F12);
    ui.frames(2);
    assert!(visible(&ui, "No live capture to save"));
    ui.advance(Duration::from_secs(2));
    assert!(visible(&ui, "No live capture to save"));
    ui.advance(Duration::from_secs(1));
    ui.frame();
    assert!(!visible(&ui, "No live capture to save"));
}

#[test]
fn tv_overlay_and_placeholder_follow_frame_availability_independently_of_the_frame_handle() {
    let ui = UiTest::new().viewport(1200, 800).auto_advance(false);
    let available = ui.state(false);
    let frame = ui.state(None);
    let mut ui = ui.content(move || {
        material_theme().theme(super::poke_theme).child(move || {
            super::poke_halp()
                .initial_tv(true)
                .tv_capture(super::PokeTvCapture {
                    has_frame: available.get(),
                    frame: Some(frame),
                    ..Default::default()
                });
        });
    });
    for (has_frame, expected, absent) in [
        (
            false,
            "Select a capture device in settings to start.",
            "OVERLAY READY",
        ),
        (
            true,
            "OVERLAY READY",
            "Select a capture device in settings to start.",
        ),
        (
            false,
            "Select a capture device in settings to start.",
            "OVERLAY READY",
        ),
    ] {
        available.set(has_frame);
        ui.frames(3);
        assert!(visible(&ui, expected));
        assert!(!visible(&ui, absent));
    }
}

#[test]
fn dismissing_the_first_dota_error_presents_the_next_error() {
    let ui = UiTest::new().viewport(1200, 800).auto_advance(false);
    let queue = ui.state(vec![
        DotaAppError {
            id: 1,
            source: "Draft".into(),
            message: "Unavailable".into(),
            details: Some("Fixture details".into()),
        },
        DotaAppError {
            id: 2,
            source: "Status".into(),
            message: "Offline".into(),
            details: None,
        },
    ]);
    let mut ui = ui.content(move || {
        material_theme().theme(dota_theme).child(move || {
            dota_halp().errors(queue);
        });
    });
    ui.frames(3);
    assert!(visible(&ui, "Draft: Unavailable\n\nFixture details"));
    let snapshot = ui.inspect_accessibility().expect("dialog semantics");
    let (ok, _) = snapshot
        .reading_order()
        .find(|(id, node)| {
            node.role() == compost_ui::accesskit::Role::Button
                && node.supports_action(compost_ui::accesskit::Action::Click)
                && snapshot
                    .subtree(*id)
                    .any(|(_, child)| child.label() == Some("OK"))
        })
        .expect("dialog confirmation button");
    assert!(ui.accessibility_action(ok, compost_ui::accesskit::Action::Click));
    ui.frames(3);
    assert!(visible(&ui, "Status: Offline"));
    assert!(!visible(&ui, "Draft: Unavailable\n\nFixture details"));
}

#[test]
fn pinned_hero_breadcrumb_ignores_transient_home_and_decodes_navigation() {
    let pinned = HeroTabSelection::pinned("Invoker", true);
    assert!(
        pinned
            .browser_location("https://dota2protracker.com/heroes")
            .is_none()
    );
    assert!(matches!(
        pinned.browser_location(" https://dota2protracker.com/hero/Queen%20of+Pain/?role=2#build "),
        Some(HeroTabSelection::Hero { hero: Some("Invoker"), name_override: Some(name), pinned: true })
            if name == "Queen of Pain"
    ));
    assert!(pinned.browser_location("about:blank").is_none());
    assert!(
        pinned
            .browser_location("https://dota2protracker.com/hero/%ZZ")
            .is_none()
    );
}

fn click_at_fraction(ui: &mut UiTest<'_>, label: &str, fraction: f64) {
    let bounds = ui
        .accessibility_node(label)
        .1
        .bounds()
        .expect("control bounds");
    let point = PxPosition::from_f32_xy(
        (bounds.x0 + (bounds.x1 - bounds.x0) * fraction) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    click_at_position(ui, point);
}

fn click_at_position(ui: &mut UiTest<'_>, point: PxPosition) {
    ui.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    ui.frame();
    ui.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    ui.frame();
}

fn slider_value(ui: &UiTest<'_>, label: &str) -> f32 {
    slider_node(ui, label)
        .numeric_value()
        .expect("slider value") as f32
}

fn slider_node(ui: &UiTest<'_>, label: &str) -> compost_ui::accesskit::Node {
    ui.accessibility_snapshot()
        .expect("accessibility tree")
        .nodes
        .into_iter()
        .find_map(|(_, node)| {
            (node.role() == compost_ui::accesskit::Role::Slider && node.label() == Some(label))
                .then_some(node)
        })
        .unwrap_or_else(|| panic!("missing slider {label:?}"))
}

fn click_slider(ui: &mut UiTest<'_>, label: &str, fraction: f64) {
    let bounds = slider_node(ui, label).bounds().expect("slider bounds");
    click_at_position(
        ui,
        PxPosition::from_f32_xy(
            (bounds.x0 + (bounds.x1 - bounds.x0) * fraction) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        ),
    );
}

#[test]
fn dota_portrait_tooltips_follow_hover_independently_of_clicks_and_other_controls() {
    let ui = UiTest::new().viewport(480, 390).auto_advance(false);
    let clicks = ui.state([0; 3]);
    let mut ui = ui.content(move || {
        material_theme().theme(dota_theme).child(move || {
            column().children(move || {
                button()
                    .on_click(move || clicks.with_mut(|counts| counts[0] += 1))
                    .child(|| {
                        text("Header action");
                    });
                draft_portrait()
                    .hero("Axe")
                    .on_click(move || clicks.with_mut(|counts| counts[1] += 1));
                hero_grid_portrait(
                    "Invoker",
                    compost_ui::Callback::new(move || {
                        clicks.with_mut(|counts| counts[2] += 1);
                    }),
                );
            });
        });
    });
    let tooltip = |ui: &UiTest<'_>, name: &str| {
        ui.inspect_accessibility()
            .expect("accessibility tree")
            .reading_order()
            .any(|(_, node)| {
                !node.is_hidden()
                    && node.role() == compost_ui::accesskit::Role::Label
                    && [node.label(), node.value()].contains(&Some(name))
            })
    };
    ui.frame();

    click_at_fraction(&mut ui, "Header action", 0.5);
    ui.advance(Duration::from_millis(900));
    assert!(!tooltip(&ui, "Axe") && !tooltip(&ui, "Invoker"));
    let center = |ui: &UiTest<'_>, name: &str| {
        let bounds = ui
            .accessibility_node(name)
            .1
            .bounds()
            .expect("portrait bounds");
        PxPosition::from_f32_xy(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    };
    let axe = center(&ui, "Axe");
    let invoker = center(&ui, "Invoker");
    ui.pointer_move(MOUSE_POINTER_ID, axe);
    ui.frame();
    ui.advance(Duration::from_millis(899));
    assert!(!tooltip(&ui, "Axe"));
    ui.advance(Duration::from_millis(1));
    assert!(tooltip(&ui, "Axe"));
    assert!(!tooltip(&ui, "Invoker"));
    click_at_position(&mut ui, axe);
    assert!(tooltip(&ui, "Axe"));

    ui.pointer_move(MOUSE_POINTER_ID, invoker);
    ui.frame();
    assert!(!tooltip(&ui, "Axe") && !tooltip(&ui, "Invoker"));
    ui.advance(Duration::from_millis(600));
    ui.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(400.0, 330.0));
    ui.frame();
    ui.advance(Duration::from_millis(300));
    assert!(!tooltip(&ui, "Invoker"));
    ui.pointer_move(MOUSE_POINTER_ID, invoker);
    ui.frame();
    ui.advance(Duration::from_millis(900));
    assert!(tooltip(&ui, "Invoker"));
    click_at_position(&mut ui, invoker);
    assert!(tooltip(&ui, "Invoker"));
    assert_eq!(clicks.get(), [1, 1, 1]);
}

#[test]
fn dota_scoring_editor_debounces_latest_snapshot_and_cancels_on_reentry() {
    let ui = UiTest::new().viewport(640, 1000).auto_advance(false);
    let shown = ui.state(true);
    let defaults = DotaScoringWeights::default();
    let committed = ui.state(defaults);
    let training = ui.state(DotaTrainingPresentation::default());
    let mut ui = ui.content(move || {
        material_theme().theme(dota_theme).child(move || {
            column().children(move || {
                if shown.get() {
                    dota_evaluator_settings(committed, training);
                }
            });
        });
    });
    ui.frame();
    click_slider(&mut ui, "Synergy Weight", 0.65);
    let synergy = slider_value(&ui, "Synergy Weight");
    assert!(synergy > defaults.weights[0]);
    ui.advance(Duration::from_millis(200));
    click_slider(&mut ui, "Counter Weight", 0.75);
    let counter = slider_value(&ui, "Counter Weight");
    assert!(counter > defaults.weights[1]);
    ui.advance(Duration::from_millis(100));
    assert!(committed.get() == defaults);
    ui.advance(Duration::from_millis(199));
    assert!(committed.get() == defaults);
    ui.advance(Duration::from_millis(1));
    let saved = DotaScoringWeights {
        weights: [synergy, counter, 1.0, 1.0, 2.0, 0.5],
        ..defaults
    };
    assert!(committed.get() == saved);

    click_slider(&mut ui, "Synergy Weight", 0.4);
    assert!(slider_value(&ui, "Synergy Weight") < synergy);
    ui.advance(Duration::from_millis(100));
    shown.set(false);
    ui.frame();
    ui.advance(Duration::from_millis(300));
    assert!(committed.get() == saved);
    shown.set(true);
    ui.frame();
    assert_eq!(slider_value(&ui, "Synergy Weight"), synergy);
}

#[test]
fn dota_api_key_editor_debounces_each_trimmed_key_and_cancels_on_reentry() {
    let ui = UiTest::new().viewport(640, 700).auto_advance(false);
    let shown = ui.state(true);
    let keys = std::array::from_fn(|_| ui.state(String::new()));
    let mut ui = ui.content(move || {
        material_theme().theme(dota_theme).child(move || {
            column().children(move || {
                if shown.get() {
                    dota_api_keys(keys, [false; 4]);
                }
            });
        });
    });
    ui.frame();
    click_at_fraction(&mut ui, "STRATZ API Key(s)", 0.25);
    ui.inject_text("  alpha  ");
    ui.frame();
    ui.advance(Duration::from_millis(200));
    ui.inject_text("beta  ");
    ui.frame();
    click_at_fraction(&mut ui, "OpenDota API Key", 0.25);
    ui.inject_text("  gamma  ");
    ui.frame();
    ui.advance(Duration::from_millis(300));
    assert!(keys[0].get().is_empty() && keys[1].get().is_empty());
    ui.advance(Duration::from_millis(199));
    assert!(keys[0].get().is_empty() && keys[1].get().is_empty());
    ui.advance(Duration::from_millis(1));
    assert_eq!(keys[0].get(), "alphabeta");
    assert_eq!(keys[1].get(), "gamma");

    ui.inject_text("unsaved");
    ui.frame();
    ui.advance(Duration::from_millis(100));
    shown.set(false);
    ui.frame();
    ui.advance(Duration::from_millis(500));
    assert_eq!(keys[1].get(), "gamma");
    shown.set(true);
    ui.frame();
    click_at_fraction(&mut ui, "OpenDota API Key", 0.25);
    ui.press_key(NamedKey::End);
    ui.frame();
    ui.inject_text("delta");
    ui.frame();
    ui.advance(Duration::from_millis(500));
    assert_eq!(keys[1].get(), "gammadelta");
}
