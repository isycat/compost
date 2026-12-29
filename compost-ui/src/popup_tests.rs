use crate::{
    AccessibilityActionHandler, AccessibilityNode, ComputedData, Constraint, CursorEventContent,
    DrawModifierContent, DrawModifierContext, DrawModifierNode, FloatRect, FocusRequester,
    KeyboardInput, KeyboardInputModifierNode, LayoutPolicy, LayoutResult, Modifier,
    PlacementModifierNode, PointerEventPass, PointerInput, PointerInputModifierNode,
    PressKeyEventType, Px, PxPosition, SemanticsModifierNode, State,
    accesskit::Role,
    compost,
    layout::{MeasureScope, layout},
    modifier::FocusModifierExt as _,
    popup::{PopupPositionInput, PopupPositionPolicy, WindowOrigin, menu_trigger, popup},
    remember,
    system_back::{BackSwipeEdge, SystemBackEvent},
    testing::{TestProbe, UiTest},
    winit::keyboard::{Key, NamedKey},
};

#[derive(Clone, PartialEq)]
struct Fixed(i32, i32);

impl LayoutPolicy for Fixed {
    fn measure(
        &self,
        scope: &mut MeasureScope<'_>,
    ) -> Result<LayoutResult, crate::MeasurementError> {
        let mut result = LayoutResult::new(ComputedData {
            width: Px(self.0),
            height: Px(self.1),
        });
        for child in scope.children() {
            child.measure(scope, &Constraint::NONE)?;
            result.place_child(child, PxPosition::ZERO);
        }
        Ok(result)
    }
}

/// Stacks children vertically, optionally leaving the first one unplaced.
#[derive(Clone, PartialEq)]
struct Column(bool);

impl LayoutPolicy for Column {
    fn measure(
        &self,
        scope: &mut MeasureScope<'_>,
    ) -> Result<LayoutResult, crate::MeasurementError> {
        let mut result = LayoutResult::new(ComputedData::ZERO);
        let mut y = Px(0);
        let mut width = Px(0);
        for (index, child) in scope.children().into_iter().enumerate() {
            let size = child.measure(scope, &Constraint::NONE)?.size();
            if index > 0 || self.0 {
                result.place_child(child, PxPosition::new(Px(0), y));
            }
            y += size.height;
            width = width.max(size.width);
        }
        result.size = ComputedData { width, height: y };
        Ok(result)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct ClipChildren;

impl DrawModifierNode for ClipChildren {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        ctx.render_input.metadata_mut().set_clips_children(true);
        content.draw(ctx.render_input);
    }
}

#[derive(PartialEq)]
struct Offset(State<i32>);

impl PlacementModifierNode for Offset {
    fn transform_position(&self, position: PxPosition) -> PxPosition {
        position + PxPosition::new(Px(self.0.get()), Px(0))
    }
}

/// Places the popup below the anchor's start edge.
#[derive(Clone, Copy, PartialEq)]
struct Below;

impl PopupPositionPolicy for Below {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let anchor = input.anchor.window_bounds();
        PxPosition::from_f32_xy(anchor.x, anchor.y + anchor.height)
    }
}

type Log = TestProbe<Vec<&'static str>>;

struct Press(&'static str, Log);

impl PointerInputModifierNode for Press {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        if input.pass != PointerEventPass::Main {
            return;
        }
        for change in input.pointer_changes.iter_mut() {
            if !change.is_consumed() && matches!(change.content, CursorEventContent::Pressed(_)) {
                self.1.with_mut(|log| log.push(self.0));
                change.consume();
            }
        }
    }
}

struct Hover(TestProbe<usize>);

impl PointerInputModifierNode for Hover {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        if input.pass == PointerEventPass::Main && input.cursor_position_rel.is_some() {
            self.0.with_mut(|count| *count += 1);
        }
    }
}

#[derive(Clone, PartialEq)]
struct Label(&'static str);

impl SemanticsModifierNode for Label {
    fn apply(&self, node: &mut AccessibilityNode, _: &mut Option<AccessibilityActionHandler>) {
        node.label = Some(self.0.to_owned());
        node.role = Some(Role::Button);
        node.focusable = true;
    }
}

#[derive(Clone, Default, PartialEq)]
struct Probe {
    log: Log,
    hover: TestProbe<usize>,
    open: TestProbe<Option<State<bool>>>,
    offset: TestProbe<Option<State<i32>>>,
    anchor_placed: TestProbe<Option<State<bool>>>,
    modal: TestProbe<Option<State<bool>>>,
    background: TestProbe<Option<FocusRequester>>,
}

fn press(ui: &mut UiTest, x: i32, y: i32) {
    ui.pointer_press(
        crate::MOUSE_POINTER_ID,
        PxPosition::new(Px(x), Px(y)),
        PressKeyEventType::Left,
    );
    ui.frame();
}

fn bounds(ui: &UiTest, name: &str) -> Option<FloatRect> {
    ui.inspect_components()
        .nodes()
        .iter()
        .find(|node| node.name() == name)
        .and_then(|node| node.bounds())
}

#[compost]
fn panel(log: Log) {
    layout(Fixed(100, 50)).modifier(
        Modifier::new()
            .push_semantics(Label("Panel"))
            .push_pointer_input(Press("panel", log))
            .focus_target(),
    );
}

#[compost]
fn field(probe: Probe) {
    let open = remember(|| true);
    let offset = remember(|| 0);
    let modal = remember(|| false);
    probe.open.set(Some(open));
    probe.offset.set(Some(offset));
    probe.modal.set(Some(modal));
    let log = probe.log.clone();
    layout(Fixed(40, 20))
        .draw(ClipChildren)
        .modifier(
            Modifier::new()
                .push_placement(Offset(offset))
                .push_pointer_input(Press("field", probe.log.clone())),
        )
        .child(move || {
            if open.get() {
                field_menu(log.clone(), open, modal.get());
            }
        });
}

#[compost]
fn field_menu(log: Log, open: State<bool>, modal: bool) {
    let dismissed = log.clone();
    popup(Below)
        .modal(modal)
        .on_dismiss_request(move || {
            crate::focus::defer_keyboard_until_layout();
            dismissed.with_mut(|log| log.push("dismiss"));
            open.set(false);
        })
        .child(move || panel(log.clone()));
}

#[compost]
fn sibling(probe: Probe) {
    let background = remember(FocusRequester::new).get();
    probe.background.set(Some(background));
    layout(Fixed(200, 100)).modifier(
        Modifier::new()
            .push_semantics(Label("Sibling"))
            .push_pointer_input(Press("sibling", probe.log.clone()))
            .push_pointer_input(Hover(probe.hover.clone()))
            .focus_target()
            .focus_requester(background),
    );
}

#[compost]
fn screen(probe: Probe) {
    let anchor_placed = remember(|| true);
    probe.anchor_placed.set(Some(anchor_placed));
    layout(Column(anchor_placed.get())).child(move || {
        field(probe.clone());
        sibling(probe.clone());
    });
}

fn screen_test(probe: &Probe) -> UiTest<'static> {
    let content = probe.clone();
    let mut ui = UiTest::new()
        .viewport(300, 200)
        .content(move || screen(content.clone()));
    ui.frame();
    ui
}

#[test]
fn popup_measures_against_the_window_and_wins_hits_over_later_siblings() {
    let probe = Probe::default();
    let mut ui = screen_test(&probe);

    // The clipping anchor is 40 px wide and its later sibling starts at y = 20.
    assert_eq!(
        bounds(&ui, "panel"),
        Some(FloatRect::from_position_size(
            PxPosition::new(Px(0), Px(20)),
            crate::PxSize::new(Px(100), Px(50)),
        ))
    );
    press(&mut ui, 80, 40);
    assert_eq!(probe.log.take(), vec!["panel"]);
}

#[test]
fn popup_follows_its_anchor_and_hides_while_the_anchor_is_unplaced() {
    let probe = Probe::default();
    let mut ui = screen_test(&probe);

    let offset = probe.offset.get().expect("offset");
    ui.run(|| offset.set(30));
    ui.frame();
    assert_eq!(bounds(&ui, "panel").map(|rect| rect.x), Some(30.0));

    let anchor_placed = probe.anchor_placed.get().expect("anchor placement");
    ui.run(|| anchor_placed.set(false));
    ui.frame();
    assert_eq!(bounds(&ui, "panel"), None);
    press(&mut ui, 50, 30);
    assert_eq!(probe.log.take(), vec!["sibling"]);
}

#[test]
fn outside_press_dismisses_and_reaches_content_beneath_a_non_modal_popup() {
    let probe = Probe::default();
    let mut ui = screen_test(&probe);

    press(&mut ui, 150, 90);
    assert_eq!(probe.log.take(), vec!["dismiss", "sibling"]);
    assert_eq!(bounds(&ui, "panel"), None);
}

#[test]
fn modal_popup_consumes_outside_presses_and_hides_background_hover() {
    let probe = Probe::default();
    let mut ui = screen_test(&probe);
    let modal = probe.modal.get().expect("modality");
    ui.run(|| modal.set(true));
    ui.frame();

    ui.pointer_move(crate::MOUSE_POINTER_ID, PxPosition::new(Px(150), Px(90)));
    ui.frame();
    assert_eq!(probe.hover.get(), 0);
    press(&mut ui, 150, 90);
    assert_eq!(probe.log.take(), vec!["dismiss"]);
}

struct Release(Log);

impl PointerInputModifierNode for Release {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        if input.pass == PointerEventPass::Main
            && input
                .pointer_changes
                .iter()
                .any(|change| matches!(change.content, CursorEventContent::Released(_)))
        {
            self.0.with_mut(|log| log.push("release"));
        }
    }
}

#[compost]
fn menu_button(probe: Probe, first: bool, open: bool) {
    let name = if first { "current" } else { "other" };
    let focus = remember(FocusRequester::new).get();
    if !first {
        probe.background.set(Some(focus));
    }
    // The trigger belongs to the wrapper, but its face handles the press.
    layout(Fixed(200, 50))
        .modifier(menu_trigger(Modifier::new(), first && open))
        .child(move || {
            layout(Fixed(200, 50)).modifier(
                Modifier::new()
                    .focus_target()
                    .focus_requester(focus)
                    .push_pointer_input(Hover(probe.hover.clone()))
                    .push_pointer_input(Release(probe.log.clone()))
                    .push_pointer_input(Press(name, probe.log.clone())),
            );
        });
}

#[compost]
fn ordinary_button(probe: Probe) {
    layout(Fixed(200, 100)).modifier(
        Modifier::new()
            .push_pointer_input(Hover(probe.hover.clone()))
            .push_pointer_input(Release(probe.log.clone()))
            .push_pointer_input(Press("sibling", probe.log.clone())),
    );
}

#[compost]
fn menu_bar(probe: Probe, menu: bool) {
    let open = remember(|| true);
    layout(Column(true)).child(move || {
        menu_button(probe.clone(), true, open.get());
        menu_button(probe.clone(), false, open.get());
        ordinary_button(probe.clone());
        if open.get() {
            let log = probe.log.clone();
            let dismissed = log.clone();
            let layer = popup(WindowOrigin);
            let layer = if menu {
                layer.menu(true)
            } else {
                layer.modal(true)
            };
            layer
                .on_dismiss_request(move || {
                    dismissed.with_mut(|log| log.push("dismiss"));
                    open.set(false);
                })
                .child(move || panel(log.clone()));
        }
    });
}

fn menu_test(probe: &Probe, menu: bool) -> UiTest<'static> {
    let content = probe.clone();
    let mut ui = UiTest::new()
        .viewport(300, 250)
        .content(move || menu_bar(content.clone(), menu));
    ui.frame();
    ui
}

#[test]
fn a_menu_allows_hover_and_one_press_to_switch_to_another_menu() {
    let probe = Probe::default();
    let mut ui = menu_test(&probe, true);
    ui.pointer_move(crate::MOUSE_POINTER_ID, PxPosition::new(Px(150), Px(75)));
    ui.frame();
    assert!(probe.hover.get() > 0);
    ui.click_at(PxPosition::new(Px(150), Px(75)));
    assert_eq!(probe.log.take(), vec!["dismiss", "other", "release"]);
    let other = probe.background.get().unwrap();
    assert!(ui.run(|| other.is_focused()));
}

#[test]
fn the_current_menu_button_and_ordinary_controls_only_dismiss() {
    for y in [25, 150] {
        let probe = Probe::default();
        let mut ui = menu_test(&probe, true);
        ui.pointer_move(crate::MOUSE_POINTER_ID, PxPosition::new(Px(150), Px(y)));
        ui.frame();
        assert_eq!(probe.hover.get(), 0);
        ui.click_at(PxPosition::new(Px(150), Px(y)));
        assert_eq!(probe.log.take(), vec!["dismiss"]);
    }
}

#[test]
fn a_dialog_blocks_even_a_closed_menu_button() {
    let probe = Probe::default();
    let mut ui = menu_test(&probe, false);
    ui.pointer_move(crate::MOUSE_POINTER_ID, PxPosition::new(Px(150), Px(75)));
    ui.frame();
    assert_eq!(probe.hover.get(), 0);
    press(&mut ui, 150, 75);
    assert_eq!(probe.log.take(), vec!["dismiss"]);
}

#[compost]
fn scrim(probe: Probe) {
    layout(Fixed(300, 250))
        .modifier(Modifier::new().push_pointer_input(Press("scrim", probe.log.clone())))
        .child(move || {
            let log = probe.log.clone();
            let dismissed = log.clone();
            popup(WindowOrigin)
                .menu(true)
                .on_dismiss_request(move || dismissed.with_mut(|log| log.push("dismiss")))
                .child(move || panel(log.clone()));
        });
}

#[compost]
fn covered_button(probe: Probe) {
    layout(Fixed(300, 250)).child(move || {
        menu_button(probe.clone(), false, false);
        scrim(probe.clone());
    });
}

#[test]
fn a_menu_cannot_switch_to_a_trigger_behind_a_dialog_scrim() {
    let probe = Probe::default();
    let content = probe.clone();
    let mut ui = UiTest::new()
        .viewport(300, 250)
        .content(move || covered_button(content.clone()));
    ui.frame();
    let point = PxPosition::new(Px(150), Px(25));
    ui.pointer_move(crate::MOUSE_POINTER_ID, point);
    ui.frame();
    let hover = probe.hover.get();
    ui.click_at(point);
    assert_eq!((hover, probe.log.take()), (0, vec!["dismiss"]));
}

#[test]
fn non_modal_popup_hides_content_beneath_it_from_hover() {
    let probe = Probe::default();
    let mut ui = screen_test(&probe);

    ui.pointer_move(crate::MOUSE_POINTER_ID, PxPosition::new(Px(80), Px(40)));
    ui.frame();
    assert_eq!(probe.hover.get(), 0);

    ui.pointer_move(crate::MOUSE_POINTER_ID, PxPosition::new(Px(150), Px(90)));
    ui.frame();
    assert!(probe.hover.get() > 0);
}

#[test]
fn escape_and_system_back_request_dismissal() {
    let probe = Probe::default();
    let mut ui = screen_test(&probe);
    ui.press_key(winit::keyboard::NamedKey::Escape);
    ui.frame();
    assert_eq!(probe.log.take(), vec!["dismiss"]);

    let open = probe.open.get().expect("open state");
    ui.run(|| open.set(true));
    ui.frame();
    ui.dispatch_system_back(crate::system_back::SystemBackEvent::Committed);
    ui.frame();
    assert_eq!(probe.log.take(), vec!["dismiss"]);
}

#[derive(Clone, Copy, PartialEq)]
struct RoutingSettings {
    modal: bool,
    isolate: bool,
    dismiss_on_escape: bool,
    child_consumes_escape: bool,
}

#[derive(Clone, Default, PartialEq)]
struct RoutingProbe {
    log: Log,
    open: TestProbe<Option<State<bool>>>,
    anchor: TestProbe<Option<FocusRequester>>,
    popup: TestProbe<Option<FocusRequester>>,
}

#[derive(Clone, PartialEq)]
struct RouteKey {
    key: NamedKey,
    log: Log,
    event: &'static str,
    consume: bool,
    window_wide: bool,
}

impl KeyboardInputModifierNode for RouteKey {
    fn is_window_shortcut_handler(&self) -> bool {
        self.window_wide
    }

    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        input.keyboard_events.retain(|event| {
            if event.state.is_pressed() && event.logical_key == Key::Named(self.key) {
                self.log.with_mut(|log| log.push(self.event));
                !self.consume
            } else {
                true
            }
        });
    }
}

#[compost]
fn keyboard_routing_screen(probe: RoutingProbe, settings: RoutingSettings) {
    let open = remember(|| false);
    probe.open.set(Some(open));
    let local = RouteKey {
        key: NamedKey::Escape,
        log: probe.log.clone(),
        event: "ancestor Escape",
        consume: true,
        window_wide: false,
    };
    let shortcut = RouteKey {
        key: NamedKey::F1,
        log: probe.log.clone(),
        event: "window shortcut",
        consume: true,
        window_wide: true,
    };
    layout(Fixed(300, 200))
        .modifier(
            Modifier::new()
                .push_keyboard_preview_input(shortcut)
                .push_keyboard_preview_input(local),
        )
        .child(move || {
            keyboard_routing_anchor(probe.clone());
            if open.get() {
                unrelated_escape_popup(probe.log.clone());
                keyboard_routing_popup(open, probe.clone(), settings);
            }
        });
}

#[compost]
fn keyboard_routing_anchor(probe: RoutingProbe) {
    let requester = remember(FocusRequester::new).get();
    probe.anchor.set(Some(requester));
    layout(Fixed(100, 25)).modifier(
        Modifier::new()
            .focus_requester(requester)
            .focus_target()
            .push_semantics(Label("Anchor")),
    );
}

#[compost]
fn unrelated_escape_popup(log: Log) {
    popup(WindowOrigin)
        .on_dismiss_request(move || log.with_mut(|log| log.push("other dismissed")))
        .child(|| {
            layout(Fixed(100, 100));
        });
}

#[compost]
fn keyboard_routing_popup(open: State<bool>, probe: RoutingProbe, settings: RoutingSettings) {
    let log = probe.log.clone();
    let child = RouteKey {
        key: NamedKey::Escape,
        log: probe.log.clone(),
        event: "popup Escape",
        consume: settings.child_consumes_escape,
        window_wide: false,
    };
    popup(Below)
        .modal(settings.modal)
        .isolate_keyboard_input(settings.isolate)
        .dismiss_on_escape(settings.dismiss_on_escape)
        .on_dismiss_request(move || {
            log.with_mut(|log| log.push("popup dismissed"));
            open.set(false);
        })
        .child(move || {
            let requester = remember(FocusRequester::new).get();
            probe.popup.set(Some(requester));
            layout(Fixed(60, 25)).modifier(
                Modifier::new()
                    .focus_requester(requester)
                    .focus_target()
                    .push_semantics(Label("Popup field"))
                    .push_keyboard_preview_input(child.clone()),
            );
        });
}

fn keyboard_routing_test(probe: &RoutingProbe, settings: RoutingSettings) -> UiTest<'static> {
    let fixture = probe.clone();
    let mut ui = UiTest::new()
        .viewport(300, 200)
        .content(move || keyboard_routing_screen(fixture.clone(), settings));
    ui.frame();
    ui.run(|| probe.anchor.get().expect("anchor focus").request_focus());
    ui.frame();
    ui.on_node_with_label("Anchor").assert_focused();
    ui.run(|| probe.open.get().expect("open state").set(true));
    ui.frame();
    ui.run(|| probe.popup.get().expect("popup focus").request_focus());
    ui.frame();
    ui.on_node_with_label("Popup field").assert_focused();
    ui
}

fn issue_key(ui: &mut UiTest, key: NamedKey) {
    ui.press_key(key);
    ui.frame();
}

#[derive(Clone, Copy)]
struct OpenOnEnter(State<bool>);

impl KeyboardInputModifierNode for OpenOnEnter {
    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        input.keyboard_events.retain(|event| {
            if event.state.is_pressed() && event.logical_key == Key::Named(NamedKey::Enter) {
                self.0.set(true);
                crate::focus::defer_keyboard_until_layout();
                return false;
            }
            true
        });
    }
}

#[compost]
fn effect_focused_popup(observed: Log) {
    let open = remember(|| false);
    let anchor = remember(FocusRequester::new).get();
    crate::launch_once(async move {
        anchor.request_focus();
    });
    layout(Fixed(300, 200))
        .modifier(
            Modifier::new()
                .focus_requester(anchor)
                .focus_target()
                .push_keyboard_input(OpenOnEnter(open)),
        )
        .child(move || {
            if open.get() {
                let field = remember(FocusRequester::new).get();
                let key = RouteKey {
                    key: NamedKey::ArrowDown,
                    log: observed.clone(),
                    event: "field Down",
                    consume: true,
                    window_wide: false,
                };
                popup(Below).child(move || {
                    crate::launch_once(async move {
                        field.request_focus();
                    });
                    layout(Fixed(60, 25)).modifier(
                        Modifier::new()
                            .focus_requester(field)
                            .focus_target()
                            .push_keyboard_input(key.clone()),
                    );
                });
            }
        });
}

#[test]
fn opening_a_popup_preserves_the_next_key_for_its_effect_focused_field() {
    let log = Log::default();
    let mut ui = UiTest::new()
        .viewport(300, 200)
        .content(|| effect_focused_popup(log.clone()));
    ui.frames(3);
    ui.press_key(NamedKey::Enter);
    ui.press_key(NamedKey::ArrowDown);
    ui.frames(3);
    assert_eq!(log.take(), ["field Down"]);
}

#[test]
fn modal_escape_runs_popup_preview_before_dismissal_and_restores_focus() {
    let probe = RoutingProbe::default();
    let mut ui = keyboard_routing_test(
        &probe,
        RoutingSettings {
            modal: true,
            isolate: false,
            dismiss_on_escape: true,
            child_consumes_escape: false,
        },
    );
    issue_key(&mut ui, NamedKey::F1);
    assert_eq!(probe.log.take(), vec!["window shortcut"]);
    issue_key(&mut ui, NamedKey::Escape);
    assert_eq!(probe.log.take(), vec!["popup Escape", "popup dismissed"]);
    ui.on_node_with_label("Anchor").assert_focused();
    issue_key(&mut ui, NamedKey::Escape);
    assert_eq!(probe.log.take(), vec!["ancestor Escape"]);
}

#[test]
fn focused_popup_handler_can_consume_escape_before_dismissal() {
    let probe = RoutingProbe::default();
    let mut ui = keyboard_routing_test(
        &probe,
        RoutingSettings {
            modal: false,
            isolate: true,
            dismiss_on_escape: true,
            child_consumes_escape: true,
        },
    );
    issue_key(&mut ui, NamedKey::Escape);
    assert_eq!(probe.log.take(), vec!["popup Escape"]);
    ui.on_node_with_label("Popup field").assert_focused();
}

#[test]
fn escape_does_not_fall_through_a_focused_popup_with_dismissal_disabled() {
    let probe = RoutingProbe::default();
    let mut ui = keyboard_routing_test(
        &probe,
        RoutingSettings {
            modal: false,
            isolate: true,
            dismiss_on_escape: false,
            child_consumes_escape: false,
        },
    );
    issue_key(&mut ui, NamedKey::Escape);
    assert_eq!(probe.log.take(), vec!["popup Escape"]);
    ui.on_node_with_label("Popup field").assert_focused();
}

#[test]
fn ordinary_nonmodal_popup_preserves_ancestor_key_preview() {
    let probe = RoutingProbe::default();
    let mut ui = keyboard_routing_test(
        &probe,
        RoutingSettings {
            modal: false,
            isolate: false,
            dismiss_on_escape: true,
            child_consumes_escape: false,
        },
    );
    issue_key(&mut ui, NamedKey::Escape);
    assert_eq!(probe.log.take(), vec!["ancestor Escape"]);
    ui.on_node_with_label("Popup field").assert_focused();
}

#[compost]
fn spaced_popup(rects: TestProbe<Vec<FloatRect>>) {
    layout(Column(true)).child(move || {
        back_leaf();
        let rects = rects.clone();
        layout(Fixed(100, 20))
            .modifier(Modifier::new().layout_coordinate_space())
            .child(move || {
                let rects = rects.clone();
                popup(Below).child(move || {
                    let rects = rects.clone();
                    layout(Fixed(100, 50)).modifier(
                        Modifier::new()
                            .on_layout_rect_in_space(move |rect| rects.with_mut(|r| r.push(rect))),
                    );
                });
            });
    });
}

#[test]
fn popup_content_reports_its_rect_in_the_anchor_coordinate_space() {
    let rects = TestProbe::default();
    let content = rects.clone();
    let mut ui = UiTest::new()
        .viewport(300, 200)
        .content(move || spaced_popup(content.clone()));
    ui.frame();
    assert_eq!(
        rects.take(),
        vec![FloatRect::from_position_size(
            PxPosition::new(Px(0), Px(20)),
            crate::PxSize::new(Px(100), Px(50)),
        )]
    );
}

type BackLog = TestProbe<Vec<(String, Option<SystemBackEvent>)>>;

#[compost]
fn back_leaf() {
    layout(Fixed(20, 20)).modifier(Modifier::new());
}

#[compost]
fn back_popup(name: String, log: BackLog, open: State<bool>, inner: Option<State<bool>>) {
    let preview = (name.clone(), log.clone());
    let dismissed = (name, log.clone());
    popup(WindowOrigin)
        .on_back_preview(move |event| {
            preview
                .1
                .with_mut(|log| log.push((preview.0.clone(), Some(event))));
        })
        .on_dismiss_request(move || {
            dismissed
                .1
                .with_mut(|log| log.push((dismissed.0.clone(), None)));
            open.set(false);
        })
        .child(move || {
            back_leaf();
            if let Some(inner) = inner
                && inner.get()
            {
                back_popup("inner".to_owned(), log.clone(), inner);
            }
        });
}

#[compost]
fn back_layers(log: BackLog, inner_open: TestProbe<Option<State<bool>>>) {
    let outer = remember(|| true);
    let inner = remember(|| false);
    inner_open.set(Some(inner));
    layout(Fixed(10, 10)).child(move || {
        if outer.get() {
            back_popup("outer".to_owned(), log.clone(), outer).inner(inner);
        }
    });
}

#[test]
fn predictive_back_stays_with_its_starting_popup_and_commits_through_the_preview() {
    let log = BackLog::default();
    let inner_open = TestProbe::default();
    let content = (log.clone(), inner_open.clone());
    let mut ui = UiTest::new()
        .viewport(100, 100)
        .content(move || back_layers(content.0.clone(), content.1.clone()));
    ui.frame();

    let started = SystemBackEvent::Started(BackSwipeEdge::Left);
    let progress = SystemBackEvent::Progress {
        progress: 0.5,
        edge: BackSwipeEdge::Left,
    };
    ui.dispatch_system_back(started);
    let inner = inner_open.get().expect("inner state");
    ui.run(|| inner.set(true));
    ui.frame();
    ui.dispatch_system_back(progress);
    ui.dispatch_system_back(SystemBackEvent::Cancelled);
    ui.frame();
    let entries = |entries: &[(&str, Option<SystemBackEvent>)]| {
        entries
            .iter()
            .map(|&(name, event)| (name.to_owned(), event))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        log.take(),
        entries(&[
            ("outer", Some(started)),
            ("outer", Some(progress)),
            ("outer", Some(SystemBackEvent::Cancelled)),
        ])
    );

    ui.dispatch_system_back(SystemBackEvent::Committed);
    ui.frame();
    assert_eq!(
        log.take(),
        entries(&[("inner", Some(SystemBackEvent::Committed)), ("inner", None)])
    );
    ui.dispatch_system_back(SystemBackEvent::Committed);
    ui.frame();
    assert_eq!(
        log.take(),
        entries(&[("outer", Some(SystemBackEvent::Committed)), ("outer", None)])
    );
}

#[test]
fn modal_popup_takes_focus_hides_background_semantics_and_restores_focus() {
    let probe = Probe::default();
    let mut ui = screen_test(&probe);
    let background = probe.background.get().expect("background requester");
    ui.run(|| background.request_focus());
    ui.frame();
    assert!(ui.run(|| background.is_focused()));

    let modal = probe.modal.get().expect("modality");
    ui.run(|| modal.set(true));
    ui.frame();
    assert!(!ui.run(|| background.is_focused()));
    let labels: Vec<_> = ui
        .accessibility_snapshot()
        .expect("accessibility tree")
        .nodes
        .into_iter()
        .filter_map(|(_, node)| node.label().map(str::to_owned))
        .collect();
    assert!(labels.iter().any(|label| label == "Panel"));
    assert!(!labels.iter().any(|label| label == "Sibling"));

    ui.run(|| background.request_focus());
    ui.frame();
    assert!(!ui.run(|| background.is_focused()));

    let open = probe.open.get().expect("open state");
    ui.run(|| open.set(false));
    ui.frames(2);
    assert!(ui.run(|| background.is_focused()));
}

#[derive(Clone, Default, PartialEq)]
struct StackProbe {
    log: Log,
    first_modal: TestProbe<Option<State<bool>>>,
    second_open: TestProbe<Option<State<bool>>>,
}

#[compost]
fn layer(second: bool, log: Log, modal: bool) {
    let name = if second { "second" } else { "first" };
    popup(WindowOrigin).modal(modal).child(move || {
        layout(Fixed(50, 50))
            .modifier(Modifier::new().push_pointer_input(Press(name, log.clone())));
    });
}

#[compost]
fn stacked(probe: StackProbe) {
    let first_modal = remember(|| false);
    let second_open = remember(|| false);
    probe.first_modal.set(Some(first_modal));
    probe.second_open.set(Some(second_open));
    layout(Fixed(100, 100)).child(move || {
        if second_open.get() {
            layer(true, probe.log.clone(), false);
        }
        layer(false, probe.log.clone(), first_modal.get());
    });
}

#[test]
fn sibling_popups_stack_by_modality_then_opening_order() {
    let probe = StackProbe::default();
    let content = probe.clone();
    let mut ui = UiTest::new()
        .viewport(100, 100)
        .content(move || stacked(content.clone()));
    ui.frame();

    // Declared earlier but opened later, so it stacks above.
    let second_open = probe.second_open.get().expect("second popup");
    ui.run(|| second_open.set(true));
    ui.frame();
    press(&mut ui, 10, 10);
    assert_eq!(probe.log.take(), vec!["second"]);

    let first_modal = probe.first_modal.get().expect("first modality");
    ui.run(|| first_modal.set(true));
    ui.frame();
    press(&mut ui, 10, 10);
    assert_eq!(probe.log.take(), vec!["first"]);
}

#[compost]
fn focus_spot(requester: FocusRequester) {
    layout(Fixed(20, 20)).modifier(Modifier::new().focus_requester(requester).focus_target());
}

#[compost]
fn keeping_group(within: [FocusRequester; 2]) {
    layout(Column(true))
        .modifier(
            Modifier::new()
                .focus_properties(crate::FocusProperties::new().keeps_focus(true))
                .focus_group(None),
        )
        .child(move || {
            for requester in within {
                crate::key(requester, || {
                    focus_spot(requester);
                });
            }
        });
}

#[compost]
fn beside_a_keeping_group(
    within: [FocusRequester; 2],
    beside: FocusRequester,
    over: FocusRequester,
) {
    layout(Column(true)).child(move || {
        keeping_group(within);
        focus_spot(beside);
        popup(Below).child(move || {
            focus_spot(over);
        });
    });
}

#[test]
fn a_group_that_keeps_the_focus_gives_it_up_to_a_popup_alone() {
    let ui = UiTest::new();
    let [first, second, beside, over] = ui.run(|| std::array::from_fn(|_| FocusRequester::new()));
    let mut ui = ui
        .viewport(200, 200)
        .content(move || beside_a_keeping_group([first, second], beside, over));
    ui.frames(3);
    let mut focused_after = |asks: FocusRequester| {
        ui.run(|| asks.request_focus());
        ui.frames(2);
        ui.run(|| asks.is_focused())
    };
    assert!(focused_after(beside));
    assert!(focused_after(first));
    assert!(!focused_after(beside));
    assert!(focused_after(second));
    assert!(focused_after(over));
    assert!(focused_after(beside));
}
