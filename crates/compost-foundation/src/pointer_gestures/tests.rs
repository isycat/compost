use std::{cell::RefCell, rc::Rc};

use compost_ui::{
    Dp, MOUSE_POINTER_ID, Modifier, PressKeyEventType, PxPosition,
    layout::{Stack, layout},
    testing::UiTest,
};

use crate::modifier::ModifierExt as _;

use super::*;

#[derive(Default, Debug)]
struct Drags {
    starts: usize,
    deltas: Vec<f32>,
    ends: usize,
    cancellations: usize,
}

#[compost_ui::compost]
fn drag_fixture(
    enabled: compost_ui::State<bool>,
    key: compost_ui::State<i32>,
    #[prop(skip_eq)] observations: Rc<RefCell<Drags>>,
) {
    let modifier = Modifier::new().size(Dp(80.0), Dp(80.0));
    let modifier = if enabled.get() {
        let observations = observations.clone();
        modifier.pointer_input(key.get(), move |mut scope| {
            let observations = observations.clone();
            async move {
                detect_drag_gestures(
                    &mut scope,
                    DragGestureConfig {
                        slop_px: 8.0,
                        axis: Some(DragAxis::Horizontal),
                        ..Default::default()
                    },
                    |_| observations.borrow_mut().starts += 1,
                    |_, _, delta| observations.borrow_mut().deltas.push(delta.x),
                    |_, _| observations.borrow_mut().ends += 1,
                    || observations.borrow_mut().cancellations += 1,
                )
                .await;
            }
        })
    } else {
        modifier
    };
    layout(Stack).modifier(modifier);
}

#[test]
fn drag_slop_accumulates_from_press_and_cancellation_follows_attachment() {
    let observations = Rc::new(RefCell::new(Drags::default()));
    let test = UiTest::new();
    let enabled = test.state(true);
    let key = test.state(0);
    let mut test = test
        .content(|| drag_fixture(enabled, key, observations.clone()))
        .viewport(80, 80);
    test.frame();
    test.pointer_press(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(10.0, 10.0),
        PressKeyEventType::Left,
    );
    test.frame();
    for x in [13.0, 16.0] {
        test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(x, 10.0));
        test.frame();
    }
    assert_eq!(observations.borrow().starts, 0);
    test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(19.0, 10.0));
    test.frame();
    assert_eq!(observations.borrow().starts, 1);
    assert_eq!(observations.borrow().deltas, [3.0]);
    test.run(|| key.set(1));
    test.frame();
    assert_eq!(observations.borrow().cancellations, 1);
    test.pointer_release(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(19.0, 10.0),
        PressKeyEventType::Left,
    );
    test.frame();
    assert_eq!(observations.borrow().ends, 0);
    test.pointer_press(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(10.0, 10.0),
        PressKeyEventType::Left,
    );
    test.frame();
    test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(25.0, 10.0));
    test.frame();
    test.run(|| enabled.set(false));
    test.frame();
    assert_eq!(observations.borrow().starts, 2);
    assert_eq!(observations.borrow().cancellations, 2);
    assert_eq!(observations.borrow().ends, 0);
}

#[compost_ui::compost]
fn tap_fixture(
    label: usize,
    #[prop(skip_eq)] events: Rc<RefCell<Vec<(usize, &'static str)>>>,
    hold: Option<Duration>,
    child: Option<compost_ui::RenderSlot>,
    consume: Option<bool>,
) {
    layout(Stack)
        .modifier(
            Modifier::new()
                .size(Dp(80.0), Dp(80.0))
                .pointer_input_once(move |mut scope| {
                    let events = events.clone();
                    async move {
                        detect_tap_gestures(
                            &mut scope,
                            TapGestureConfig {
                                long_press: hold,
                                consume_down: consume.unwrap_or(false),
                                consume_up: consume.unwrap_or(false),
                                ..Default::default()
                            },
                            |gesture| {
                                let event = match gesture {
                                    TapGesture::Pressed(_) => "press",
                                    TapGesture::Released(_, _) => "release",
                                    TapGesture::Tapped(_, _) => "tap",
                                    TapGesture::LongPressed(_) => "long",
                                    TapGesture::Cancelled => "cancel",
                                };
                                events.borrow_mut().push((label, event));
                            },
                        )
                        .await;
                    }
                }),
        )
        .child(move || {
            if let Some(child) = child {
                child.render();
            }
        });
}

#[test]
fn nested_tap_claims_exclude_ancestors_without_consuming_the_press() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut test = UiTest::new().content(|| {
        let child_events = events.clone();
        tap_fixture(0, events.clone()).child(move || {
            tap_fixture(1, child_events.clone());
        });
    });
    test.frame();
    test.click_at(PxPosition::from_f32_xy(10.0, 10.0));
    assert_eq!(
        events.borrow().as_slice(),
        [(1, "press"), (1, "release"), (1, "tap")]
    );
    events.borrow_mut().clear();
    test.pointer_press(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(10.0, 10.0),
        PressKeyEventType::Left,
    );
    test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(90.0, 10.0));
    test.pointer_release(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(90.0, 10.0),
        PressKeyEventType::Left,
    );
    test.frame();
    assert_eq!(events.borrow().as_slice(), [(1, "press"), (1, "cancel")]);
}

#[test]
fn stationary_long_press_is_one_shot_and_movement_or_cancel_prevents_it() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut test = UiTest::new().content(|| {
        tap_fixture(2, events.clone()).hold(Duration::from_millis(500));
    });
    test.frame();
    let point = PxPosition::from_f32_xy(10.0, 10.0);
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    test.advance(Duration::from_millis(499));
    assert_eq!(events.borrow().as_slice(), [(2, "press")]);
    test.advance(Duration::from_millis(1));
    assert_eq!(events.borrow().as_slice(), [(2, "press"), (2, "long")]);
    test.advance(Duration::from_secs(1));
    test.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(
        events.borrow().as_slice(),
        [(2, "press"), (2, "long"), (2, "release")]
    );
    events.borrow_mut().clear();
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(90.0, 10.0));
    test.frame();
    test.advance(Duration::from_secs(1));
    test.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(events.borrow().as_slice(), [(2, "press"), (2, "cancel")]);
    events.borrow_mut().clear();
    test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
    test.frame();
    test.inject_pointer(
        PointerChange::new(
            test.frame_origin() + test.frame_time(),
            MOUSE_POINTER_ID,
            CursorEventContent::Cancelled(PressKeyEventType::Left),
            compost_ui::GestureState::TapCandidate,
        )
        .with_position(point),
    );
    test.frame();
    test.advance(Duration::from_secs(1));
    assert_eq!(events.borrow().as_slice(), [(2, "press"), (2, "cancel")]);
}

#[compost_ui::compost]
fn blocked_tap_fixture(
    #[prop(skip_eq)] events: Rc<RefCell<Vec<(usize, &'static str)>>>,
    consume: bool,
    hold: Option<Duration>,
) {
    let observed = events.clone();
    layout(Stack)
        .modifier(
            Modifier::new()
                .size(Dp(80.0), Dp(80.0))
                .pointer_input_once(move |mut scope| {
                    let observed = observed.clone();
                    async move {
                        loop {
                            for pass in [PointerEventPass::Main, PointerEventPass::Final] {
                                let event = scope.await_pointer_event(pass).await;
                                if event.is_cancelled() {
                                    return;
                                }
                                if !event.changes.is_empty() {
                                    observed.borrow_mut().push((0, "input"));
                                }
                            }
                        }
                    }
                }),
        )
        .child(move || {
            let events = events.clone();
            layout(Stack)
                .modifier(Modifier::new().block_touch_propagation())
                .child(move || {
                    let tap = tap_fixture(1, events.clone()).consume(consume);
                    if let Some(hold) = hold {
                        tap.hold(hold);
                    }
                });
        });
}

#[test]
fn propagation_barriers_preserve_child_taps_without_leaking_to_ancestors() {
    for (hold, consume) in [
        (None, false),
        (None, true),
        (Some(Duration::from_millis(500)), false),
        (Some(Duration::from_millis(500)), true),
    ] {
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut test = UiTest::new().content(|| {
            let fixture = blocked_tap_fixture(events.clone(), consume);
            if let Some(hold) = hold {
                fixture.hold(hold);
            }
        });
        test.frame();
        let point = PxPosition::from_f32_xy(10.0, 10.0);
        for x in [10.0, 13.0] {
            events.borrow_mut().clear();
            test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            test.frame();
            let moved = PxPosition::from_f32_xy(x, 10.0);
            test.pointer_move(MOUSE_POINTER_ID, moved);
            test.pointer_release(MOUSE_POINTER_ID, moved, PressKeyEventType::Left);
            test.frame();
            assert_eq!(
                events.borrow().as_slice(),
                [(1, "press"), (1, "release"), (1, "tap")]
            );
        }
        events.borrow_mut().clear();
        test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
        test.frame();
        let moved = PxPosition::from_f32_xy(90.0, 10.0);
        test.pointer_move(MOUSE_POINTER_ID, moved);
        test.pointer_release(MOUSE_POINTER_ID, moved, PressKeyEventType::Left);
        test.frame();
        // Beside the barrier nothing is kept from what lies around it.
        events.borrow_mut().retain(|(label, _)| *label == 1);
        assert_eq!(events.borrow().as_slice(), [(1, "press"), (1, "cancel")]);
        if let Some(hold) = hold {
            events.borrow_mut().clear();
            test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            test.frame();
            let moved = PxPosition::from_f32_xy(13.0, 10.0);
            test.pointer_move(MOUSE_POINTER_ID, moved);
            test.frame();
            test.advance(hold);
            test.pointer_release(MOUSE_POINTER_ID, moved, PressKeyEventType::Left);
            test.frame();
            assert_eq!(
                events.borrow().as_slice(),
                [(1, "press"), (1, "long"), (1, "release")]
            );
        }
        events.borrow_mut().clear();
        test.inject_pointer(
            PointerChange::new(
                test.frame_origin() + test.frame_time(),
                MOUSE_POINTER_ID,
                CursorEventContent::Scroll(ScrollEventContent {
                    delta_x: 0.0,
                    delta_y: 12.0,
                    unit: compost_ui::ScrollDeltaUnit::Pixel,
                    source: compost_ui::ScrollEventSource::Wheel,
                }),
                compost_ui::GestureState::TapCandidate,
            )
            .with_position(point),
        );
        test.frame();
        assert_eq!(events.borrow().as_slice(), [(0, "input"), (0, "input")]);
    }
}

#[compost_ui::compost]
fn consumed_motion_fixture(
    #[prop(skip_eq)] events: Rc<RefCell<Vec<(usize, &'static str)>>>,
    hold: Option<Duration>,
) {
    layout(Stack)
        .modifier(
            Modifier::new()
                .size(Dp(80.0), Dp(80.0))
                .pointer_input_once(|mut scope| async move {
                    loop {
                        let event = scope.await_pointer_event(PointerEventPass::Main).await;
                        if event.is_cancelled() {
                            return;
                        }
                        for mut change in event.changes {
                            if matches!(change.content, CursorEventContent::Moved(_)) {
                                change.consume();
                            }
                        }
                    }
                })
                .block_touch_propagation(),
        )
        .child(move || {
            let tap = tap_fixture(3, events.clone());
            if let Some(hold) = hold {
                tap.hold(hold);
            }
        });
}

#[test]
fn ancestor_consumption_after_child_main_cancels_taps_and_long_presses() {
    for hold in [None, Some(Duration::from_millis(500))] {
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut test = UiTest::new().content(|| {
            let fixture = consumed_motion_fixture(events.clone());
            if let Some(hold) = hold {
                fixture.hold(hold);
            }
        });
        test.frame();
        let point = PxPosition::from_f32_xy(10.0, 10.0);
        test.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
        test.frame();
        test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(11.0, 10.0));
        test.frame();
        test.advance(Duration::from_millis(500));
        test.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
        test.frame();
        assert_eq!(events.borrow().as_slice(), [(3, "press"), (3, "cancel")]);
    }
}

#[compost_ui::compost]
fn repeated_gesture_fixture(#[prop(skip_eq)] starts: Rc<RefCell<Vec<u64>>>) {
    layout(Stack).modifier(Modifier::new().size(Dp(80.0), Dp(80.0)).pointer_input_once(
        move |mut scope| {
            let starts = starts.clone();
            async move {
                scope
                    .await_each_gesture(move |mut scope| {
                        let starts = starts.clone();
                        async move {
                            if let Some(down) = scope
                                .await_first_down(
                                    PointerEventPass::Main,
                                    None,
                                    DownRequirement::Any,
                                )
                                .await
                            {
                                starts.borrow_mut().push(down.change.pointer_id);
                                scope.await_pointer_event(PointerEventPass::Main).await;
                            }
                        }
                    })
                    .await;
            }
        },
    ));
}

#[test]
fn completed_gesture_waits_for_every_observed_pointer_before_restarting() {
    let starts = Rc::new(RefCell::new(Vec::new()));
    let mut test = UiTest::new().content(|| repeated_gesture_fixture(starts.clone()));
    test.frame();
    let point = PxPosition::from_f32_xy(10.0, 10.0);
    test.pointer_press(1, point, PressKeyEventType::Left);
    test.frame();
    test.pointer_press(2, point, PressKeyEventType::Left);
    test.frame();
    test.pointer_release(1, point, PressKeyEventType::Left);
    test.frame();
    test.pointer_press(3, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(starts.borrow().as_slice(), [1]);
    test.pointer_release(2, point, PressKeyEventType::Left);
    test.pointer_release(3, point, PressKeyEventType::Left);
    test.frame();
    test.pointer_press(4, point, PressKeyEventType::Left);
    test.frame();
    assert_eq!(starts.borrow().as_slice(), [1, 4]);
}

#[compost_ui::compost]
fn latest_position_fixture(#[prop(skip_eq)] positions: Rc<RefCell<Vec<Option<PxPosition>>>>) {
    layout(Stack).modifier(Modifier::new().size(Dp(80.0), Dp(80.0)).pointer_input_once(
        move |mut scope| {
            let positions = positions.clone();
            async move {
                let Some(down) = scope
                    .await_first_down(PointerEventPass::Main, None, DownRequirement::Any)
                    .await
                else {
                    return;
                };
                if let LongPressResult::Triggered { position } = scope
                    .await_long_press_or_cancellation(
                        PointerEventPass::Main,
                        &down,
                        Duration::from_millis(500),
                        8.0,
                    )
                    .await
                {
                    positions.borrow_mut().push(position);
                }
            }
        },
    ));
}

#[test]
fn long_press_returns_the_latest_sample_within_slop() {
    let positions = Rc::new(RefCell::new(Vec::new()));
    let mut test = UiTest::new().content(|| latest_position_fixture(positions.clone()));
    test.frame();
    test.pointer_press(
        1,
        PxPosition::from_f32_xy(10.0, 10.0),
        PressKeyEventType::Left,
    );
    test.frame();
    let moved = PxPosition::from_f32_xy(13.0, 14.0);
    test.pointer_move(1, moved);
    test.frame();
    test.advance(Duration::from_millis(500));
    assert_eq!(positions.borrow().as_slice(), [Some(moved)]);
}

#[compost_ui::compost]
fn keyed_capture_fixture(
    key: compost_ui::State<i32>,
    revision: compost_ui::State<i32>,
    #[prop(skip_eq)] values: Rc<RefCell<Vec<(i32, i32)>>>,
) {
    let captured = revision.get();
    layout(Stack).modifier(Modifier::new().size(Dp(80.0), Dp(80.0)).pointer_input(
        key.get(),
        move |mut scope| {
            let values = values.clone();
            async move {
                detect_tap_gestures(&mut scope, TapGestureConfig::default(), |gesture| {
                    if matches!(gesture, TapGesture::Tapped(_, _)) {
                        values.borrow_mut().push((captured, revision.get()));
                    }
                })
                .await;
            }
        },
    ));
}

#[test]
fn stable_keys_keep_the_running_capture_while_state_reads_stay_live() {
    let values = Rc::new(RefCell::new(Vec::new()));
    let test = UiTest::new();
    let key = test.state(0);
    let revision = test.state(1);
    let mut test = test.content(|| keyed_capture_fixture(key, revision, values.clone()));
    test.frame();
    let point = PxPosition::from_f32_xy(10.0, 10.0);
    test.click_at(point);
    test.run(|| revision.set(2));
    test.frame();
    test.click_at(point);
    test.run(|| key.set(1));
    test.frame();
    test.click_at(point);
    assert_eq!(values.borrow().as_slice(), [(1, 1), (1, 2), (2, 2)]);
}

#[compost_ui::compost]
fn double_tap_fixture(#[prop(skip_eq)] told: Rc<RefCell<Vec<&'static str>>>) {
    let once = told.clone();
    let handlers = TapHandlers {
        on_tap: Some(CallbackWith::new(move |_: PxPosition| {
            once.borrow_mut().push("once");
        })),
        on_double_tap: Some(CallbackWith::new(move |_: PxPosition| {
            told.borrow_mut().push("twice");
        })),
    };
    let taps =
        Modifier::new()
            .size(Dp(80.0), Dp(80.0))
            .pointer_input_once(move |mut scope| async move {
                detect_double_tap_gestures(&mut scope, handlers).await;
            });
    layout(Stack).modifier(taps);
}

#[test]
fn a_second_tap_in_time_makes_one_double_tap_and_a_late_one_two_taps() {
    let told = Rc::new(RefCell::new(Vec::new()));
    let mut test = UiTest::new()
        .content(|| double_tap_fixture(told.clone()))
        .viewport(80, 80);
    test.frame();
    let tap = |test: &mut UiTest| {
        for content in [
            CursorEventContent::Pressed(PressKeyEventType::Left),
            CursorEventContent::Released(PressKeyEventType::Left),
        ] {
            let now = test.frame_origin() + test.frame_time();
            let state = compost_ui::GestureState::TapCandidate;
            let change = PointerChange::new(now, MOUSE_POINTER_ID, content, state);
            test.inject_pointer(change.with_position(PxPosition::from_f32_xy(9.0, 9.0)));
            test.frame();
        }
    };
    tap(&mut test);
    test.advance(Duration::from_millis(100));
    tap(&mut test);
    test.advance(Duration::from_millis(400));
    assert_eq!(*told.borrow(), ["twice"]);
    tap(&mut test);
    test.advance(Duration::from_millis(400));
    tap(&mut test);
    test.advance(Duration::from_millis(400));
    assert_eq!(*told.borrow(), ["twice", "once", "once"]);
}

#[compost_ui::compost]
fn followed_fixture(
    #[prop(skip_eq)] told: Rc<RefCell<Vec<[f32; 2]>>>,
    offset: compost_ui::State<f32>,
) {
    let follows = Modifier::new()
        .offset(Dp(f64::from(offset.get())), Dp::ZERO)
        .size(Dp(40.0), Dp(40.0))
        .pointer_input_once(move |mut scope| {
            let told = told.clone();
            async move {
                let pass = PointerEventPass::Main;
                let left = Some(PressKeyEventType::Left);
                let wanted = DownRequirement::Unconsumed;
                while let Some(down) = scope.await_first_down(pass, left, wanted).await {
                    let let_go = scope
                        .drag(&down, |drag| {
                            let by = drag.position_change;
                            offset.with_mut(|offset| *offset += by.x);
                            told.borrow_mut().push([drag.position.x, by.x]);
                        })
                        .await;
                    told.borrow_mut().push([f32::from(u8::from(let_go)), 0.0]);
                }
            }
        });
    layout(Stack).modifier(follows);
}

#[test]
fn what_moves_with_the_pointer_that_drags_it_is_told_of_the_pointers_own_way() {
    let told = Rc::new(RefCell::new(Vec::new()));
    let test = UiTest::new();
    let offset = test.state(0.0);
    let mut test = test
        .content(|| followed_fixture(told.clone(), offset))
        .viewport(200, 80);
    test.frame();
    let at = |x| PxPosition::from_f32_xy(x, 10.0);
    test.pointer_press(MOUSE_POINTER_ID, at(10.0), PressKeyEventType::Left);
    test.frame();
    for x in [30.0, 60.0] {
        test.pointer_move(MOUSE_POINTER_ID, at(x));
        test.frame();
    }
    test.pointer_release(MOUSE_POINTER_ID, at(60.0), PressKeyEventType::Left);
    test.frame();
    assert_eq!(*told.borrow(), [[30.0, 20.0], [40.0, 30.0], [1.0, 0.0]]);
}

#[compost_ui::compost]
fn crossed_fixture(#[prop(skip_eq)] told: Rc<RefCell<Vec<&'static str>>>) {
    let told = told.clone();
    let hears = Modifier::new()
        .size(Dp(40.0), Dp(40.0))
        .pointer_input((), move |mut scope| {
            let told = told.clone();
            async move {
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Main).await;
                    if event.is_cancelled() {
                        return;
                    }
                    if event.is_enter() {
                        told.borrow_mut().push("enter");
                    } else if event.is_exit() {
                        told.borrow_mut().push("exit");
                    }
                }
            }
        });
    layout(Stack).child(move || {
        layout(Stack).modifier(hears.clone());
    });
}

#[test]
fn a_detector_hears_the_pointer_come_and_go_once_each() {
    let told = Rc::new(RefCell::new(Vec::new()));
    let mut test = UiTest::new()
        .content(|| crossed_fixture(told.clone()))
        .viewport(200, 80);
    test.frame();
    for x in [10.0, 30.0, 60.0, 70.0, 20.0] {
        test.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(x, 10.0));
        test.frame();
    }
    assert_eq!(*told.borrow(), ["enter", "exit", "enter"]);
}

#[compost_ui::compost]
fn stacked_one(z: f32, on_click: compost_ui::Callback) {
    layout(Stack).modifier(
        Modifier::new()
            .size(Dp(40.0), Dp(40.0))
            .z_index(z)
            .clickable(crate::modifier::ClickableArgs {
                on_click,
                ..Default::default()
            }),
    );
}

#[compost_ui::compost]
fn stacked_fixture(
    z: compost_ui::State<f32>,
    #[prop(skip_eq)] told: Rc<RefCell<Vec<&'static str>>>,
) {
    let told = told.clone();
    layout(Stack).child(move || {
        let (first, second) = (told.clone(), told.clone());
        stacked_one(z.get(), move || first.borrow_mut().push("first"));
        stacked_one(0.0, move || second.borrow_mut().push("second"));
    });
}

#[test]
fn the_pointer_goes_to_what_is_drawn_above() {
    let told = Rc::new(RefCell::new(Vec::new()));
    let test = UiTest::new();
    let z = test.state(1.0);
    let mut test = test
        .content({
            let told = told.clone();
            move || {
                stacked_fixture(z, told.clone());
            }
        })
        .viewport(80, 80);
    test.frame();
    for to in [1.0, -1.0, 2.0] {
        test.run(|| z.set(to));
        test.frame();
        test.click_at(PxPosition::from_f32_xy(10.0, 10.0));
        test.frame();
    }
    assert_eq!(*told.borrow(), ["first", "second", "first"]);
}

type Followed = Rc<RefCell<Vec<(usize, TouchMove)>>>;

#[compost_ui::compost]
fn followed_touches(#[prop(skip_eq)] log: Followed) {
    let modifier = Modifier::new().size(Dp(100.0), Dp(100.0));
    layout(Stack).modifier(modifier.pointer_input_once(move |mut scope| {
        let log = log.clone();
        async move {
            let mut touches = Touches::default();
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Main).await;
                let went = touches.follow(&event);
                let held = touches.positions().count();
                assert_eq!(touches.is_empty(), held == 0);
                log.borrow_mut().push((held, went));
            }
        }
    }));
}

#[test]
fn two_touches_pan_by_their_middle_and_zoom_by_their_spread() {
    let moves = Rc::new(RefCell::new(Vec::new()));
    let log = moves.clone();
    let mut test = UiTest::new()
        .content(move || followed_touches(log.clone()))
        .viewport(100, 100);
    let at = PxPosition::from_f32_xy;
    test.frame();
    test.touch_start(1, at(20.0, 50.0));
    test.frame();
    test.touch_start(2, at(40.0, 50.0));
    test.frame();
    test.touch_move(2, at(80.0, 50.0));
    test.frame();
    test.touch_end(1);
    test.frame();
    test.touch_end(2);
    test.frame();
    let moves = moves.borrow();
    let (held, went) = (moves.iter().rev())
        .find(|(_, went)| went.zoom != 1.0)
        .expect("the touches parted");
    assert_eq!(*held, 2);
    assert_eq!(went.zoom, 3.0);
    assert_eq!(went.pan, at(20.0, 0.0));
    assert_eq!(went.centroid, at(50.0, 50.0));
    assert_eq!(moves.last().map(|(held, _)| *held), Some(0));
}

#[compost_ui::compost]
fn scaled_layer(#[prop(skip_eq)] log: Rc<RefCell<Vec<Option<PxPosition>>>>) {
    let layered = Modifier::new()
        .size(Dp(20.0), Dp(20.0))
        .graphics_layer(|| crate::modifier::GraphicsLayer {
            scale: 2.0,
            translation: PxPosition::from_f32_xy(10.0, 0.0),
            origin: [0.0, 0.0],
        })
        .pointer_input_once(move |mut scope| {
            let log = log.clone();
            async move {
                loop {
                    let event = scope.await_pointer_event(PointerEventPass::Main).await;
                    if event.is_press() {
                        log.borrow_mut().push(event.cursor_position);
                    }
                }
            }
        });
    layout(Stack).child(move || {
        layout(Stack).modifier(layered.clone());
    });
}

#[test]
fn a_scaled_layer_is_pressed_where_it_is_drawn() {
    let presses = Rc::new(RefCell::new(Vec::new()));
    let log = presses.clone();
    let mut test = UiTest::new()
        .content(move || scaled_layer(log.clone()))
        .viewport(100, 100);
    test.frame();
    for x in [5.0, 40.0, 55.0] {
        let at = PxPosition::from_f32_xy(x, 30.0);
        test.pointer_press(MOUSE_POINTER_ID, at, PressKeyEventType::Left);
        test.frame();
        test.pointer_release(MOUSE_POINTER_ID, at, PressKeyEventType::Left);
        test.frame();
    }
    assert_eq!(
        *presses.borrow(),
        [Some(PxPosition::from_f32_xy(15.0, 15.0))]
    );
}
