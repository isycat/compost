use std::time::Duration;

use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
use compost_ui::{
    Dp, MOUSE_POINTER_ID, Modifier, PressKeyEventType, PxPosition,
    accesskit::{Action, Role, Toggled},
    testing::UiTest,
};
use example_lib::compose_workflows::{hero_browser, team_results, team_results_state_fixture};

#[test]
fn cursor_tooltip_times_each_entry_and_stays_visible_during_a_press() {
    let mut ui = UiTest::new()
        .viewport(300, 240)
        .auto_advance(false)
        .content(|| {
            compost_components::boxed::boxed().children(|| {
                compost_compose_lib::hover_tooltip(
                    || {
                        compost_components::spacer::spacer().modifier(
                            Modifier::new()
                                .size(Dp(30.0), Dp(20.0))
                                .semantics(SemanticsArgs {
                                    label: Some("Hover details".into()),
                                    ..Default::default()
                                }),
                        );
                    },
                    || {
                        compost_components::spacer::spacer()
                            .modifier(Modifier::new().size(Dp(100.0), Dp(60.0)));
                    },
                )
                .modifier(Modifier::new().semantics(SemanticsArgs {
                    label: Some("Tooltip anchor".into()),
                    ..Default::default()
                }));
            });
        });
    let visible = |ui: &mut UiTest<'_>| {
        ui.inspect_accessibility()
            .unwrap()
            .reading_order()
            .any(|(_, node)| !node.is_hidden() && node.label() == Some("Hover details"))
    };
    let inside = PxPosition::from_f32_xy(20.0, 20.0);
    let outside = PxPosition::from_f32_xy(200.0, 150.0);
    ui.frame();
    let anchor = ui.accessibility_node("Tooltip anchor").1.bounds().unwrap();
    assert_eq!(
        (anchor.x0, anchor.y0, anchor.x1, anchor.y1),
        (0.0, 0.0, 100.0, 60.0)
    );
    ui.pointer_move(MOUSE_POINTER_ID, inside);
    ui.frame();
    ui.advance(Duration::from_millis(349));
    assert!(!visible(&mut ui));
    ui.advance(Duration::from_millis(1));
    assert!(visible(&mut ui));

    ui.pointer_press(MOUSE_POINTER_ID, inside, PressKeyEventType::Left);
    ui.frame();
    assert!(visible(&mut ui));
    ui.pointer_release(MOUSE_POINTER_ID, inside, PressKeyEventType::Left);
    ui.frame();
    ui.pointer_move(MOUSE_POINTER_ID, outside);
    ui.frame();
    ui.frame();
    assert!(!visible(&mut ui));

    ui.pointer_move(MOUSE_POINTER_ID, inside);
    ui.frame();
    assert!(!visible(&mut ui));
    ui.advance(Duration::from_millis(350));
    assert!(visible(&mut ui));
}

fn workflow_test(height: u32) -> UiTest<'static> {
    let ui = UiTest::new().viewport(440, height);
    #[cfg(not(target_family = "wasm"))]
    if std::env::var_os("COMPOST_WORKFLOW_SCREENSHOTS").is_some() {
        return ui.rendered(compost_components::CompostComponents);
    }
    ui
}

fn screenshot(ui: &mut UiTest<'_>, file: &str) {
    #[cfg(not(target_family = "wasm"))]
    if std::env::var_os("COMPOST_WORKFLOW_SCREENSHOTS").is_some() {
        ui.frame();
        let size = ui.physical_size();
        let png = compost_ui::headless::encode_png_rgba(size.width, size.height, &ui.read_pixels());
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/release");
        std::fs::write(target.join(file), png).expect("write workflow screenshot");
    }
}

fn wait_for_team(ui: &mut UiTest<'_>, name: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        ui.frame();
        if ui.inspect_accessibility().is_some_and(|tree| {
            tree.reading_order().any(|(_, node)| {
                !node.is_hidden()
                    && [node.label(), node.value()]
                        .into_iter()
                        .flatten()
                        .any(|text| text.contains(name))
            })
        }) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "team results did not publish {name}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn team_results_grow_and_reorder_without_moving_saved_state() {
    let mut ui = workflow_test(1700).content(team_results_state_fixture);
    wait_for_team(&mut ui, "Save Team Birch");
    ui.on_node_with_label("Save Team Birch")
        .perform_click()
        .assert_toggled(Toggled::True);
    ui.on_node_with_label("Refresh team results")
        .perform_click();
    wait_for_team(&mut ui, "Save Team Dogwood");
    ui.on_node_with_label("Save Team Dogwood")
        .assert_toggled(Toggled::False);
    ui.on_node_with_label("Save Team Birch")
        .assert_toggled(Toggled::True);
    ui.on_node_with_label("Save Team Cedar")
        .assert_toggled(Toggled::False);

    let snapshot = ui.inspect_accessibility().expect("published team results");
    let teams: Vec<_> = snapshot
        .reading_order()
        .filter(|(_, node)| node.role() == Role::CheckBox && !node.is_hidden())
        .filter_map(|(_, node)| node.label())
        .collect();
    assert_eq!(
        teams,
        [
            "Save Team Dogwood",
            "Save Team Cedar",
            "Save Team Alder",
            "Save Team Birch"
        ]
    );
    screenshot(&mut ui, "poke-halp-teams.png");
}

#[test]
fn tournament_results_display_teams_without_save_checkboxes() {
    let mut ui = workflow_test(1250).content(team_results);
    wait_for_team(&mut ui, "Masahiro Taoka");
    ui.settle();
    let snapshot = ui.inspect_accessibility().expect("published tournament");
    let mut found_winner = false;
    for (_, node) in snapshot
        .reading_order()
        .filter(|(_, node)| !node.is_hidden())
    {
        found_winner |= node
            .label()
            .is_some_and(|label| label.contains("Masahiro Taoka"))
            || node
                .value()
                .is_some_and(|value| value.contains("Masahiro Taoka"));
        assert_ne!(node.role(), Role::CheckBox);
    }
    assert!(found_winner);
}

#[test]
fn tournament_grid_adds_a_member_row_on_the_first_frame_after_resize() {
    let mut ui = UiTest::new()
        .viewport(1200, 1000)
        .auto_advance(false)
        .content(team_results);
    let header_tops = |ui: &UiTest<'_>| {
        let snapshot = ui.inspect_accessibility().expect("published tournament");
        ["Masahiro Taoka", "Emilio Forbes"].map(|player| {
            snapshot
                .reading_order()
                .filter(|(_, node)| !node.is_hidden())
                .find_map(|(_, node)| {
                    [node.label(), node.value()]
                        .into_iter()
                        .flatten()
                        .any(|text| text.starts_with(player))
                        .then(|| node.bounds())
                        .flatten()
                })
                .expect("team header bounds")
                .y0
        })
    };

    wait_for_team(&mut ui, "Emilio Forbes");
    let [wide_first, wide_second] = header_tops(&ui);
    ui.resize(800, 1000);
    ui.frame();
    let [narrow_first, narrow_second] = header_tops(&ui);

    assert_eq!(narrow_first, wide_first);
    assert_eq!(
        (narrow_second - narrow_first) - (wide_second - wide_first),
        111.0
    );
}

#[test]
fn hero_search_filters_published_results_and_selects_a_match() {
    let mut ui = workflow_test(500).auto_advance(false).content(hero_browser);
    ui.on_node_matching("Alchemist portrait", |node| {
        node.role() == Role::Image && node.label() == Some("Alchemist")
    })
    .assert_exists();
    let search = ui
        .inspect_accessibility()
        .expect("published hero browser")
        .reading_order()
        .find(|(_, node)| node.role() == Role::TextInput && !node.is_hidden())
        .expect("placed hero editor")
        .0;
    assert!(ui.accessibility_action(search, Action::Focus));
    ui.on_node_matching("Hero editor", |node| node.role() == Role::TextInput)
        .assert_enabled()
        .assert_focused();
    ui.inject_text("npc_dota_hero_furion");
    ui.frames(1);
    let snapshot = ui.inspect_accessibility().expect("published hero results");
    let results: Vec<_> = snapshot
        .reading_order()
        .filter(|(id, node)| {
            node.role() == Role::Image
                && !node.is_hidden()
                && snapshot.reading_order().any(|(_, parent)| {
                    parent.supports_action(Action::Click) && parent.children().contains(id)
                })
        })
        .filter_map(|(_, node)| node.label())
        .collect();
    assert_eq!(results, ["Nature's Prophet"]);
    let (portrait, _) = snapshot
        .find("Nature's Prophet", Role::Image)
        .expect("filtered portrait");
    let (tile, _) = snapshot
        .reading_order()
        .find(|(_, node)| {
            node.supports_action(Action::Click) && node.children().contains(&portrait)
        })
        .expect("clickable portrait tile");
    assert!(ui.accessibility_action(tile, Action::Click));
    ui.frames(1);

    let destination = ui
        .inspect_accessibility()
        .expect("selected hero destination");
    assert!(
        destination.reading_order().any(|(_, node)| {
            !node.is_hidden() && [node.value(), node.label()].contains(&Some("NATURE'S PROPHET"))
        }),
        "the selected hero appears in the breadcrumb"
    );
    let (label, _) = destination
        .find("Open in external browser", Role::Label)
        .expect("the browser fallback has an external navigation action");
    assert!(destination.reading_order().any(|(_, node)| {
        !node.is_hidden()
            && node.role() == Role::Button
            && node.supports_action(Action::Click)
            && node.children().contains(&label)
    }));
    screenshot(&mut ui, "dota-halp-hero-browser.png");
}
