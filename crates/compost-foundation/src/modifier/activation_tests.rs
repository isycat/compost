use std::time::Duration;

use compost_ui::{
    Callback, CallbackWith, Dp, FocusProperties, FocusRequester, MOUSE_POINTER_ID, Modifier,
    PressKeyEventType, PxPosition, State,
    accesskit::{Action, Node, NodeId, Role, Toggled},
    compost, focus,
    layout::{Stack, layout},
    modifier::FocusModifierExt as _,
    testing::UiTest,
    winit::keyboard::NamedKey,
};

use crate::{
    modifier::{
        ClickableArgs, CombinedClickableArgs, DragDelta, DraggableArgs, InteractionState, KeyEvent,
        ModifierExt as _, SelectableArgs, SemanticsArgs, ToggleableArgs,
    },
    shape_def::Shape,
};

fn node(test: &UiTest, label: &str, role: Role) -> (NodeId, Node) {
    let snapshot = test.inspect_accessibility().expect("published semantics");
    let (id, node) = snapshot.find(label, role).expect("interaction target");
    (id, node.clone())
}

#[compost]
fn click_target(
    enabled: State<bool>,
    clicks: State<usize>,
    interaction: State<InteractionState>,
    requester: FocusRequester,
) {
    layout(Stack).modifier(
        Modifier::new()
            .size(Dp(80.0), Dp(80.0))
            .clickable(ClickableArgs {
                on_click: Callback::new(move || clicks.with_mut(|count| *count += 1)),
                enabled: enabled.get(),
                label: Some("Activate".into()),
                interaction_state: Some(interaction),
                focus_requester: Some(requester),
                ..Default::default()
            }),
    );
}

#[test]
fn clickable_routes_input_preserves_held_press_on_blur_and_disables_activation() {
    let test = UiTest::new();
    let enabled = test.state(true);
    let clicks = test.state(0);
    let interaction = test.state(InteractionState::new());
    let requester = test.run(FocusRequester::new);
    let mut test = test.content(|| click_target(enabled, clicks, interaction, requester));
    test.frame();
    let (id, target) = node(&test, "Activate", Role::Button);
    assert!(target.supports_action(Action::Click));
    assert!(test.accessibility_action(id, Action::Focus));
    test.frame();
    assert_eq!(clicks.get(), 0);
    let point = PxPosition::from_f32_xy(10.0, 10.0);
    test.pointer_move(MOUSE_POINTER_ID, point);
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert!(interaction.get().is_hovered());
    assert!(interaction.get().is_pressed());
    test.run(|| requester.clear_focus());
    test.frame();
    assert!(!interaction.get().is_focused());
    assert!(interaction.get().is_pressed());
    test.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(clicks.get(), 1);
    assert!(!interaction.get().is_pressed());
    test.run(|| requester.request_focus());
    test.frame();
    assert_eq!(
        test.accessibility_snapshot()
            .expect("focus publication")
            .focus,
        id
    );
    test.press_key(NamedKey::Enter);
    test.frame();
    assert_eq!(clicks.get(), 2);
    assert!(test.accessibility_action(id, Action::Click));
    test.frame();
    assert_eq!(clicks.get(), 3);
    test.run(|| enabled.set(false));
    test.frame();
    let (_, disabled) = node(&test, "Activate", Role::Button);
    assert!(disabled.is_disabled());
    assert!(!disabled.supports_action(Action::Click));
    assert!(!test.accessibility_action(id, Action::Click));
    test.press_key(NamedKey::Enter);
    test.click_at(point);
    assert_eq!(clicks.get(), 3);
}

#[test]
fn clickable_keeps_focus_but_cancels_press_when_dragged_outside() {
    let test = UiTest::new();
    let enabled = test.state(true);
    let clicks = test.state(0);
    let interaction = test.state(InteractionState::new());
    let requester = test.run(FocusRequester::new);
    let mut test = test.content(|| click_target(enabled, clicks, interaction, requester));
    test.frame();

    let point = PxPosition::from_f32_xy(10.0, 10.0);
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert!(requester.is_focused());
    assert!(interaction.get().is_pressed());

    test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(100.0, 10.0));
    test.frame();

    assert!(requester.is_focused());
    assert!(!interaction.get().is_pressed());
    test.pointer_release(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(100.0, 10.0),
        PressKeyEventType::Left,
    );
    test.frame();
    assert_eq!(clicks.get(), 0);
    test.press_key(NamedKey::Enter);
    test.frame();
    assert_eq!(clicks.get(), 1);
}

#[compost]
fn combined_target(
    enabled: State<bool>,
    click_enabled: State<bool>,
    counts: State<(usize, usize)>,
    interaction: State<InteractionState>,
    requester: FocusRequester,
) {
    layout(Stack).modifier(Modifier::new().size(Dp(80.0), Dp(80.0)).combined_clickable(
        CombinedClickableArgs {
            on_click: if click_enabled.get() {
                Some(Callback::new(move || {
                    counts.with_mut(|counts| counts.0 += 1)
                }))
            } else {
                None
            },
            on_long_click: Some(Callback::new(move || {
                counts.with_mut(|counts| counts.1 += 1)
            })),
            enabled: enabled.get(),
            label: Some("Hold".into()),
            interaction_state: Some(interaction),
            focus_requester: Some(requester),
            ..Default::default()
        },
    ));
}

#[test]
fn combined_clickable_owns_release_cancels_on_blur_and_supports_long_click_only_actions() {
    let test = UiTest::new();
    let enabled = test.state(true);
    let click_enabled = test.state(true);
    let counts = test.state((0, 0));
    let interaction = test.state(InteractionState::new());
    let requester = test.run(FocusRequester::new);
    let mut test = test.content(|| {
        combined_target(enabled, click_enabled, counts, interaction, requester);
    });
    test.frame();
    let point = PxPosition::from_f32_xy(10.0, 10.0);
    test.click_at(point);
    assert_eq!(counts.get(), (1, 0));
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    test.advance(Duration::from_millis(499));
    assert_eq!(counts.get(), (1, 0));
    test.advance(Duration::from_millis(1));
    assert_eq!(counts.get(), (1, 1));
    test.advance(Duration::from_secs(1));
    test.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(counts.get(), (1, 1));
    assert!(!interaction.get().is_pressed());
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    test.run(|| requester.clear_focus());
    test.frame();
    assert!(!interaction.get().is_pressed());
    test.advance(Duration::from_secs(1));
    test.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(counts.get(), (1, 1));
    test.run(|| click_enabled.set(false));
    test.frame();
    let (id, target) = node(&test, "Hold", Role::Button);
    assert!(!target.supports_action(Action::Click));
    assert!(target.supports_action(Action::ShowContextMenu));
    assert!(test.accessibility_action(id, Action::Focus));
    test.frame();
    assert_eq!(
        test.accessibility_snapshot()
            .expect("focus publication")
            .focus,
        id
    );
    test.press_key(NamedKey::Enter);
    test.frame();
    assert_eq!(counts.get(), (1, 1));
    test.press_key(NamedKey::ContextMenu);
    test.frame();
    assert_eq!(counts.get(), (1, 2));
    assert!(test.accessibility_action(id, Action::ShowContextMenu));
    test.frame();
    assert_eq!(counts.get(), (1, 3));
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    test.run(|| enabled.set(false));
    test.frame();
    test.advance(Duration::from_secs(1));
    test.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(counts.get(), (1, 3));
    assert!(!interaction.get().is_pressed());
    assert!(
        !node(&test, "Hold", Role::Button)
            .1
            .supports_action(Action::ShowContextMenu)
    );
}

#[compost]
fn selection_target(kind: u8, value: State<bool>, enabled: State<bool>) {
    let modifier = Modifier::new().size(Dp(80.0), Dp(80.0));
    let modifier = if kind == 0 {
        modifier.toggleable(ToggleableArgs {
            value: value.get(),
            on_value_change: CallbackWith::new(move |next| value.set(next)),
            enabled: enabled.get(),
            label: Some("Choice".into()),
            ..Default::default()
        })
    } else {
        modifier.selectable(SelectableArgs {
            selected: value.get(),
            on_click: Callback::new(move || value.set(true)),
            enabled: enabled.get(),
            role: Some(if kind == 1 {
                Role::Tab
            } else {
                Role::RadioButton
            }),
            label: Some("Choice".into()),
            ..Default::default()
        })
    };
    layout(Stack).modifier(modifier);
}

#[test]
fn toggleable_and_selectable_publish_distinct_states_and_disable_their_actions() {
    for (kind, role) in [(0, Role::CheckBox), (1, Role::Tab), (2, Role::RadioButton)] {
        let test = UiTest::new();
        let value = test.state(false);
        let enabled = test.state(true);
        let mut test = test.content(|| selection_target(kind, value, enabled));
        test.frame();
        let (id, _) = node(&test, "Choice", role);
        assert!(test.accessibility_action(id, Action::Focus));
        test.frame();
        assert_eq!(
            test.accessibility_snapshot()
                .expect("focus publication")
                .focus,
            id
        );
        assert!(!value.get());
        test.press_key(NamedKey::Space);
        test.frame();
        assert!(value.get());
        let (_, selected) = node(&test, "Choice", role);
        assert_eq!(selected.is_selected(), (kind == 1).then_some(true));
        assert_eq!(selected.toggled(), (kind != 1).then_some(Toggled::True));
        test.click_at(PxPosition::from_f32_xy(10.0, 10.0));
        assert_eq!(value.get(), kind != 0);
        test.run(|| enabled.set(false));
        test.frame();
        let (_, disabled) = node(&test, "Choice", role);
        assert!(disabled.is_disabled());
        assert!(!disabled.supports_action(Action::Click));
        assert!(!test.accessibility_action(id, Action::Click));
        test.click_at(PxPosition::from_f32_xy(10.0, 10.0));
        assert_eq!(value.get(), kind != 0);
    }
}

#[compost]
fn named_press(name_first: bool) {
    let named = crate::modifier::SemanticsArgs {
        label: Some("Named".into()),
        merge_descendants: true,
        ..Default::default()
    };
    let press = ClickableArgs {
        on_click: Callback::new(|| {}),
        ..Default::default()
    };
    let sized = Modifier::new().size(Dp(80.0), Dp(80.0));
    layout(Stack).modifier(if name_first {
        sized.semantics(named).clickable(press)
    } else {
        sized.clickable(press).semantics(named)
    });
}

#[test]
fn a_name_beside_a_press_is_kept_from_either_side() {
    for name_first in [true, false] {
        let mut test = UiTest::new().content(move || named_press(name_first));
        test.frame();
        let (_, node) = node(&test, "Named", Role::Button);
        assert!(node.supports_action(Action::Click));
    }
}

#[test]
fn a_press_takes_the_focus_without_an_interaction_state() {
    let mut test = UiTest::new().content(|| named_press(true));
    test.frame();
    let (id, _) = node(&test, "Named", Role::Button);
    let point = PxPosition::from_f32_xy(10.0, 10.0);
    test.pointer_move(MOUSE_POINTER_ID, point);
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    test.frame();
    let tree = test.accessibility_snapshot().expect("published semantics");
    assert_eq!(tree.focus, id);
}

#[compost]
fn kept_focus(group: FocusRequester, field: FocusRequester, heard: State<Vec<&'static str>>) {
    let hears = move |who: &'static str, takes: bool| {
        move |event: &KeyEvent| {
            if event.is_key_down() {
                heard.with_mut(|heard| heard.push(who));
            }
            takes && event.is(NamedKey::Enter)
        }
    };
    let around = Modifier::new()
        .on_key_event(hears("around", false))
        .on_preview_key_event(hears("first", false))
        .focus_properties(FocusProperties::new().exit(group))
        .focus_group(None)
        .focus_requester(group)
        .focus_target();
    layout(Stack).modifier(around).child(move || {
        let within = Modifier::new()
            .size(Dp(20.0), Dp(20.0))
            .on_key_event(hears("within", true))
            .focus_requester(field)
            .focusable()
            .semantics(SemanticsArgs {
                label: Some("Field".into()),
                ..Default::default()
            });
        layout(Stack).modifier(within);
    });
}

#[test]
fn what_lets_go_of_the_focus_leaves_it_to_the_exit_of_the_group_around_it() {
    let test = UiTest::new();
    let (group, field) = test.run(|| (FocusRequester::new(), FocusRequester::new()));
    let heard = test.state(Vec::new());
    let mut test = test.content(|| kept_focus(group, field, heard));
    test.frame();
    test.run(|| field.request_focus());
    test.frame();
    let snapshot = test.inspect_accessibility().expect("published semantics");
    let (_, named) = snapshot
        .nodes()
        .iter()
        .find(|(_, node)| node.label() == Some("Field"))
        .expect("the field is told of");
    assert!(named.supports_action(Action::Focus));

    test.press_key(NamedKey::Enter);
    test.frame();
    test.press_key(NamedKey::Tab);
    test.frame();
    assert_eq!(
        heard.get(),
        ["first", "within", "first", "within", "around"]
    );

    test.run(|| compost_ui::focus::clear_focus(false));
    test.frame();
    assert!(test.run(|| group.is_focused()));
}

#[compost]
fn plain(modifier: Modifier) {
    layout(Stack).modifier(modifier);
}

#[compost]
fn small_targets(clicks: State<Vec<usize>>) {
    let target = |on_click: Callback| ClickableArgs {
        on_click,
        ..Default::default()
    };
    let behind = Callback::new(move || clicks.with_mut(|clicks| clicks.push(0)));
    let first = Callback::new(move || clicks.with_mut(|clicks| clicks.push(1)));
    let second = Callback::new(move || clicks.with_mut(|clicks| clicks.push(2)));
    let small = |x: f64, y: f64| {
        Modifier::new()
            .offset(Dp(x), Dp(y))
            .size(Dp(20.0), Dp(20.0))
    };
    layout(Stack)
        .modifier(Modifier::new().clickable(target(behind)))
        .child(move || {
            plain(Modifier::new().size(Dp(200.0), Dp(200.0)));
            plain(small(50.0, 50.0).clickable(target(first.clone())));
            plain(small(80.0, 50.0).clickable(target(second.clone())));
        });
}

#[test]
fn a_finger_presses_what_is_small_from_beside_it() {
    let test = UiTest::new();
    let clicks = test.state(Vec::new());
    let mut test = test.viewport(200, 200).content(|| small_targets(clicks));
    test.frame();
    let mut clicked = |pointer, down: (f32, f32), up: (f32, f32)| {
        let [down, up] = [down, up].map(|(x, y)| PxPosition::from_f32_xy(x, y));
        test.pointer_press(pointer, down, PressKeyEventType::Left);
        test.frame();
        test.pointer_move(pointer, up);
        test.frame();
        test.pointer_release(pointer, up, PressKeyEventType::Left);
        test.frame();
        clicks.with_mut(std::mem::take)
    };
    let finger = MOUSE_POINTER_ID + 1;
    for (at, hit, why) in [
        ((60.0, 60.0), 1, "on it"),
        ((37.0, 60.0), 1, "13 dp beside it"),
        ((35.0, 60.0), 0, "past its 48 dp"),
        ((74.0, 60.0), 1, "nearer to the first"),
        ((76.0, 60.0), 2, "nearer to the second"),
    ] {
        assert_eq!(clicked(finger, at, at), [hit], "{why}");
    }
    assert_eq!(clicked(finger, (48.0, 60.0), (42.0, 60.0)), [1]);
    assert!(clicked(finger, (40.0, 60.0), (35.0, 60.0)).is_empty());
    assert_eq!(clicked(MOUSE_POINTER_ID, (45.0, 60.0), (45.0, 60.0)), [0]);
}

#[test]
fn a_press_that_moves_within_what_it_presses_is_a_click_until_it_leaves() {
    let test = UiTest::new();
    let enabled = test.state(true);
    let clicks = test.state(0);
    let interaction = test.state(InteractionState::new());
    let requester = test.run(FocusRequester::new);
    let mut test = test.content(|| click_target(enabled, clicks, interaction, requester));
    test.frame();
    let [start, across, outside] = [10.0, 70.0, 120.0].map(|x| PxPosition::from_f32_xy(x, 10.0));
    for (way, clicked) in [([across, across], 1), ([outside, across], 0)] {
        clicks.set(0);
        test.pointer_press(MOUSE_POINTER_ID, start, PressKeyEventType::Left);
        for to in way {
            test.pointer_move(MOUSE_POINTER_ID, to);
            test.frame();
        }
        test.pointer_release(MOUSE_POINTER_ID, across, PressKeyEventType::Left);
        test.frame();
        assert_eq!(clicks.get(), clicked, "the mouse, by way of {way:?}");

        clicks.set(0);
        test.touch_start(7, start);
        for to in way {
            test.touch_move(7, to);
            test.frame();
        }
        test.touch_end(7);
        test.frame();
        assert_eq!(clicks.get(), clicked, "a finger, by way of {way:?}");
    }
}

#[compost]
fn dragged_target(clicks: State<usize>, on_it: bool) {
    let drags = |modifier: Modifier| modifier.draggable(DraggableArgs::default());
    let target = Modifier::new()
        .size(Dp(80.0), Dp(80.0))
        .clickable(ClickableArgs {
            on_click: Callback::new(move || clicks.with_mut(|count| *count += 1)),
            ..Default::default()
        });
    if on_it {
        plain(drags(target));
    } else {
        layout(Stack)
            .modifier(drags(Modifier::new()))
            .child(move || {
                plain(target.clone());
            });
    }
}

#[test]
fn a_press_that_becomes_a_drag_is_no_click() {
    for on_it in [true, false] {
        let test = UiTest::new();
        let clicks = test.state(0);
        let mut test = test.content(|| dragged_target(clicks, on_it));
        test.frame();
        for (to, clicked) in [(15.0, 1), (40.0, 0)] {
            let [start, to] = [10.0, to].map(|x| PxPosition::from_f32_xy(x, 10.0));
            clicks.set(0);
            test.pointer_press(MOUSE_POINTER_ID, start, PressKeyEventType::Left);
            test.pointer_move(MOUSE_POINTER_ID, to);
            test.pointer_release(MOUSE_POINTER_ID, to, PressKeyEventType::Left);
            test.frame();
            assert_eq!(clicks.get(), clicked, "the mouse, to {to:?}, {on_it}");

            clicks.set(0);
            test.touch_start(7, start);
            test.touch_move(7, to);
            test.touch_end(7);
            test.frame();
            assert_eq!(clicks.get(), clicked, "a finger, to {to:?}, {on_it}");
        }
    }
}

#[compost]
fn dragged_in_a_clip(gone: State<f32>) {
    let size = Modifier::new().size(Dp(40.0), Dp(40.0));
    let drags = size.clone().draggable(DraggableArgs {
        on_drag_delta: CallbackWith::new(move |by: DragDelta| {
            gone.with_mut(|gone| *gone += by.x.to_f32())
        }),
        ..Default::default()
    });
    layout(Stack)
        .modifier(size.clip_to_bounds())
        .child(move || plain(drags.clone()));
}

/// What a press began in follows the pointer out of the clip it lies in.
#[test]
fn a_drag_goes_on_past_the_edge_of_its_clip() {
    let test = UiTest::new().viewport(200, 100).record_scene();
    let gone = test.state(0.0);
    let mut test = test.content(|| dragged_in_a_clip(gone));
    test.frame();
    let [start, over, end] = [10.0, 100.0, 180.0].map(|x| PxPosition::from_f32_xy(x, 20.0));
    test.pointer_move(MOUSE_POINTER_ID, start);
    test.pointer_press(MOUSE_POINTER_ID, start, PressKeyEventType::Left);
    test.frame();
    for to in [over, end] {
        test.pointer_move(MOUSE_POINTER_ID, to);
        test.frame();
    }
    test.pointer_release(MOUSE_POINTER_ID, end, PressKeyEventType::Left);
    test.frame();
    assert!(gone.get() > 150.0, "{}", gone.get());
}

/// Something round which only what lies in `shape` shows, which counts its clicks.
#[compost]
fn clipped(clicks: State<usize>, under: Modifier, shape: Shape) {
    layout(Stack).child(move || {
        let ground = under.clone().clip_shape(shape);
        layout(Stack).modifier(ground.clickable(ClickableArgs {
            on_click: Callback::new(move || clicks.with_mut(|clicks| *clicks += 1)),
            ..Default::default()
        }));
    });
}

/// What is laid out larger than its place hears presses on all of what is drawn of it.
#[test]
fn a_clipped_target_larger_than_its_place_is_pressed_up_to_its_edge() {
    let test = UiTest::new().viewport(200, 100).record_scene();
    let clicks = test.state(0);
    let under = Modifier::new()
        .offset(Dp(20.0), Dp(20.0))
        .size(Dp(18.0), Dp(18.0))
        .required_size(Dp(24.0), Dp(24.0));
    let mut test = test.content(move || clipped(clicks, under.clone(), Shape::RECTANGLE));
    test.frame();
    for x in [18.0, 29.0, 40.0] {
        test.click_at(PxPosition::from_f32_xy(x, 29.0));
        test.frame();
    }
    assert_eq!(clicks.get(), 3);
}

/// A control that is disabled hears no keys, so there is no focus to go back to.
#[test]
fn a_disabled_control_is_no_focus_to_save() {
    let test = UiTest::new();
    let enabled = test.state(true);
    let clicks = test.state(0);
    let interaction = test.state(InteractionState::new());
    let requester = test.run(FocusRequester::new);
    let mut test = test.content(|| click_target(enabled, clicks, interaction, requester));
    test.frame();
    test.run(|| requester.request_focus());
    test.frame();
    assert!(test.run(focus::is_window_focused));
    assert!(test.run(focus::save_focus).is_some());
    test.run(|| enabled.set(false));
    test.frame();
    assert!(test.run(focus::save_focus).is_none());
}
