use std::collections::BTreeMap;

use crate::{
    AccessibilityActionHandler, AccessibilityNode, ComputedData, Constraint, CursorEventContent,
    FocusDirection, FocusRequester, FocusScopeNode, LayoutPolicy, LayoutResult, Modifier,
    PointerEventPass, PointerInput, PointerInputModifierNode, PressKeyEventType, Px, PxPosition,
    SemanticsModifierNode, State, accesskit::Role, compost, focus, layout::MeasureScope,
    modifier::FocusModifierExt as _, remember, testing::UiTest,
};

#[derive(Clone, Default, PartialEq)]
struct FixtureObservation {
    version: crate::testing::TestProbe<Option<State<u32>>>,
    leaf_version: crate::testing::TestProbe<Option<State<u32>>>,
    requesters: crate::testing::TestProbe<BTreeMap<usize, FocusRequester>>,
    scopes: crate::testing::TestProbe<Option<(FocusScopeNode, FocusScopeNode)>>,
    reverse: crate::testing::TestProbe<Option<State<bool>>>,
    hits: crate::testing::TestProbe<Vec<usize>>,
    armed: crate::testing::TestProbe<Option<State<bool>>>,
}

#[derive(Clone, PartialEq)]
struct Overlap;

impl LayoutPolicy for Overlap {
    fn measure(
        &self,
        scope: &mut MeasureScope<'_>,
    ) -> Result<LayoutResult, crate::MeasurementError> {
        let mut result = LayoutResult::new(ComputedData {
            width: Px(20),
            height: Px(20),
        });
        for child in scope.children() {
            child.measure(scope, &Constraint::exact(Px(20), Px(20)))?;
            result.place_child(child, PxPosition::ZERO);
        }
        Ok(result)
    }
}

#[derive(Clone, PartialEq)]
struct Tag {
    key: String,
    label: String,
}

impl SemanticsModifierNode for Tag {
    fn apply(&self, node: &mut AccessibilityNode, _: &mut Option<AccessibilityActionHandler>) {
        node.key = Some(self.key.clone());
        node.label = Some(self.label.clone());
        node.role = Some(Role::Button);
        node.focusable = true;
    }
}

struct Pointer(Option<usize>, crate::testing::TestProbe<Vec<usize>>);
impl PointerInputModifierNode for Pointer {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        if input.pass != PointerEventPass::Main {
            return;
        }
        for change in input.pointer_changes.iter_mut() {
            if !change.is_consumed() && matches!(change.content, CursorEventContent::Pressed(_)) {
                if let Some(index) = self.0 {
                    self.1.with_mut(|hits| hits.push(index));
                }
                change.consume();
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct RevisionedOverlap(u32);

impl LayoutPolicy for RevisionedOverlap {
    fn measure(
        &self,
        scope: &mut MeasureScope<'_>,
    ) -> Result<LayoutResult, crate::MeasurementError> {
        Overlap.measure(scope)
    }
}

#[compost]
fn versioned_control(version: u32, probe: FixtureObservation) {
    crate::layout::layout(RevisionedOverlap(version)).modifier(
        Modifier::new()
            .push_semantics(Tag {
                key: "edited".to_owned(),
                label: format!("Version {version}"),
            })
            .push_pointer_input(Pointer(None, probe.hits.clone())),
    );
}

#[compost]
fn sibling_control(index: usize, probe: FixtureObservation) {
    let requester = remember(FocusRequester::new).get();
    probe.requesters.with_mut(|requesters| {
        requesters.insert(index, requester);
    });
    crate::layout::layout(Overlap).modifier(
        Modifier::new()
            .push_semantics(Tag {
                key: format!("sibling-{index}"),
                label: format!("Sibling {index}"),
            })
            .push_pointer_input(Pointer(Some(index), probe.hits.clone()))
            .focus_target()
            .focus_requester(requester),
    );
}

#[compost]
fn sibling_controls(probe: FixtureObservation) {
    crate::layout::layout(Overlap).child(move || {
        let probe = probe.clone();
        for index in 0..2 {
            let probe = probe.clone();
            crate::key(index, move || {
                sibling_control(index, probe.clone());
            });
        }
    });
}

#[compost]
fn label_fixture(probe: FixtureObservation) {
    let version = remember(|| 0_u32);
    probe.version.set(Some(version));
    let version = version.get();
    crate::layout::layout(Overlap).child(move || {
        let probe = probe.clone();
        versioned_control(version, probe.clone());
        sibling_controls(probe.clone());
    });
}

#[test]
fn updating_a_label_preserves_sibling_accessibility_and_focus() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new()
        .content(|| label_fixture(probe.clone()))
        .viewport(100, 100);
    session.frame();
    let (sibling, _) = session.accessibility_node("Sibling 1");
    assert!(session.accessibility_action(sibling, crate::accesskit::Action::Focus));
    session.frames(1);
    assert_eq!(session.accessibility_snapshot().unwrap().focus, sibling);
    probe.version.get().expect("Version state").set(1);
    session.advance(std::time::Duration::from_millis(16));
    assert_eq!(
        semantic_reading_order(&session),
        ["Version 1", "Sibling 0", "Sibling 1"]
    );
    let (sibling, _) = session.accessibility_node("Sibling 1");
    assert_eq!(session.accessibility_snapshot().unwrap().focus, sibling);
}

#[compost]
fn child_control(
    version: State<u32>,
    parent: State<u32>,
    child_updates_parent: bool,
    probe: FixtureObservation,
) {
    let version = version.get();
    if child_updates_parent && version == 1 {
        parent.set(2);
    }
    crate::layout::layout(Overlap).modifier(
        Modifier::new()
            .push_semantics(Tag {
                key: "nested-child".to_owned(),
                label: format!("Leaf {version}"),
            })
            .push_pointer_input(Pointer(Some(42), probe.hits.clone())),
    );
}

#[compost]
fn nested_child(
    version: State<u32>,
    parent: State<u32>,
    child_updates_parent: bool,
    probe: FixtureObservation,
) {
    crate::layout::layout(Overlap).child(move || {
        let probe = probe.clone();
        child_control(version, parent, child_updates_parent, probe.clone());
    });
}

#[compost]
fn nested_state_fixture(
    parent_updates_child: bool,
    child_updates_parent: bool,
    probe: FixtureObservation,
) {
    let parent = remember(|| 0_u32);
    let leaf = remember(|| 0_u32);
    probe.version.set(Some(parent));
    probe.leaf_version.set(Some(leaf));
    let version = parent.get();
    if parent_updates_child && version > 0 {
        leaf.set(version);
    }
    crate::layout::layout(Overlap).child(move || {
        let probe = probe.clone();
        versioned_control(version, probe.clone());
        nested_child(leaf, parent, child_updates_parent, probe.clone());
    });
}

fn check_nested_state_updates(parent_updates_child: bool, child_updates_parent: bool) {
    let probe = FixtureObservation::default();

    let mut session = UiTest::new()
        .content(|| nested_state_fixture(parent_updates_child, child_updates_parent, probe.clone()))
        .viewport(100, 100);
    session.frame();
    probe
        .version
        .get()
        .expect("test fixture entry exists")
        .set(1);
    if !parent_updates_child {
        probe
            .leaf_version
            .get()
            .expect("test fixture entry exists")
            .set(1);
    }
    session.advance(std::time::Duration::from_millis(16));
    let labels = semantic_reading_order(&session);
    assert!(labels.iter().any(|label| label == "Version 1"));
    assert!(labels.iter().any(|label| label == "Leaf 1"));
    let position = PxPosition::from_f32_xy(10.0, 10.0);
    session.pointer_press(crate::MOUSE_POINTER_ID, position, PressKeyEventType::Left);
    session.frames(1);
    assert_eq!(probe.hits.with(Clone::clone), [42]);
    if child_updates_parent {
        let labels = semantic_reading_order(&session);
        assert!(labels.iter().any(|label| label == "Version 2"));
        assert!(labels.iter().any(|label| label == "Leaf 2"));
    }
}

#[test]
fn nested_controls_reflect_independent_state_updates() {
    check_nested_state_updates(false, false);
}

#[test]
fn child_label_reflects_state_set_by_its_parent() {
    check_nested_state_updates(true, false);
}

#[test]
fn child_state_changes_are_visible_to_the_parent_on_the_next_frame() {
    check_nested_state_updates(true, true);
}

#[compost]
fn ordered_branch(index: usize, probe: FixtureObservation) {
    crate::layout::layout(Overlap).child(move || {
        let probe = probe.clone();
        sibling_control(index, probe.clone());
    });
}

#[compost]
fn ordered_fixture(probe: FixtureObservation) {
    let reverse = remember(|| false);
    probe.reverse.set(Some(reverse));
    let reverse = reverse.get();
    crate::layout::layout(Overlap).child(move || {
        let probe = probe.clone();
        for index in if reverse { [1_usize, 0] } else { [0_usize, 1] } {
            let probe = probe.clone();
            crate::key(index, move || {
                ordered_branch(index, probe.clone());
            });
        }
    });
}

#[derive(Clone, PartialEq)]
struct PlacementOrder(State<bool>);

impl LayoutPolicy for PlacementOrder {
    fn measure(
        &self,
        scope: &mut MeasureScope<'_>,
    ) -> Result<LayoutResult, crate::MeasurementError> {
        let mut result = LayoutResult::new(ComputedData {
            width: Px(20),
            height: Px(20),
        });
        let children = scope.children();
        for &child in &children {
            child.measure(scope, &Constraint::exact(Px(20), Px(20)))?;
        }
        for index in if self.0.get() { [1, 0] } else { [0, 1] } {
            result.place_child(children[index], PxPosition::ZERO);
        }
        Ok(result)
    }
}

#[compost]
fn placement_order_fixture(probe: FixtureObservation) {
    let reverse = remember(|| false);
    probe.reverse.set(Some(reverse));
    crate::layout::layout(PlacementOrder(reverse)).child(move || {
        let probe = probe.clone();
        ordered_branch(0, probe.clone());
        ordered_branch(1, probe.clone());
    });
}

#[test]
fn focus_traversal_follows_placement_order() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new()
        .content(|| placement_order_fixture(probe.clone()))
        .viewport(100, 100);
    session.frame();
    let (first, second) = probe.requesters.with(|items| (items[&0], items[&1]));
    assert!(focus::move_focus(FocusDirection::Next));
    assert!(first.is_focused());
    session.advance(std::time::Duration::from_millis(8));
    probe
        .reverse
        .get()
        .expect("test fixture entry exists")
        .set(true);
    session.advance(std::time::Duration::from_millis(8));
    focus::clear_focus(true);
    assert!(focus::move_focus(FocusDirection::Next));
    assert!(second.is_focused());
}

fn semantic_reading_order(session: &crate::testing::UiTest) -> Vec<String> {
    session
        .inspect_accessibility()
        .expect("Accessibility snapshot")
        .reading_order()
        .filter_map(|(_, node)| node.label().map(str::to_owned))
        .collect()
}

#[test]
fn reordering_updates_pointer_targets_reading_order_and_focus_traversal() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new()
        .content(|| ordered_fixture(probe.clone()))
        .viewport(100, 100);
    session.frame();
    assert_eq!(semantic_reading_order(&session), ["Sibling 0", "Sibling 1"]);
    let (first, second) = probe.requesters.with(|items| (items[&0], items[&1]));
    assert!(focus::move_focus(FocusDirection::Next));
    assert!(first.is_focused());
    session.advance(std::time::Duration::from_millis(8));
    probe.reverse.get().expect("Reverse state").set(true);
    session.advance(std::time::Duration::from_millis(8));
    assert_eq!(semantic_reading_order(&session), ["Sibling 1", "Sibling 0"]);
    focus::clear_focus(true);
    assert!(focus::move_focus(FocusDirection::Next));
    assert!(
        second.is_focused(),
        "Traversal follows the new sibling order"
    );
    let position = PxPosition::from_f32_xy(10.0, 10.0);
    session.pointer_press(crate::MOUSE_POINTER_ID, position, PressKeyEventType::Left);
    session.frames(1);
    assert_eq!(
        probe.hits.with(Clone::clone),
        [0],
        "The new last sibling must be the topmost pointer consumer"
    );
}

#[compost]
fn optional_pointer_fixture(probe: FixtureObservation) {
    let armed = remember(|| true);
    probe.armed.set(Some(armed));
    let modifier = Modifier::new().push_semantics(Tag {
        key: "optional-pointer".into(),
        label: "Pointer target".into(),
    });
    let modifier = if armed.get() {
        modifier.push_pointer_input(Pointer(Some(0), probe.hits))
    } else {
        modifier
    };
    crate::layout::layout(Overlap).modifier(modifier);
}

#[compost]
fn overlap_root(probe: FixtureObservation) {
    crate::layout::layout(Overlap).child(move || optional_pointer_fixture(probe.clone()));
}

#[test]
fn a_control_receives_presses_only_while_its_handler_is_attached() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new()
        .content(|| {
            let probe = probe.clone();
            overlap_root(probe);
        })
        .viewport(100, 100);
    session.frame();
    let position = PxPosition::from_f32_xy(10.0, 10.0);
    let button = PressKeyEventType::Left;
    for (enabled, hits) in [(true, 1), (false, 1), (true, 2)] {
        probe
            .armed
            .get()
            .expect("test fixture entry exists")
            .set(enabled);
        session.pointer_press(crate::MOUSE_POINTER_ID, position, button);
        session.pointer_release(crate::MOUSE_POINTER_ID, position, button);
        session.frames(1);
        assert_eq!(semantic_reading_order(&session), ["Pointer target"]);
        assert_eq!(probe.hits.with(Vec::len), hits);
    }
}

#[derive(Clone, PartialEq)]
struct Hint(String);
impl SemanticsModifierNode for Hint {
    fn apply(&self, node: &mut AccessibilityNode, _: &mut Option<AccessibilityActionHandler>) {
        node.role = Some(Role::Group);
        node.tooltip = Some(self.0.clone());
        node.merge_descendants = true;
    }
}

#[compost]
fn conditional_description(probe: FixtureObservation) {
    let visible = remember(|| false);
    probe.reverse.set(Some(visible));
    let modifier = if visible.get() {
        Modifier::new()
            .push_semantics(Hint("Help text".into()))
            .push_semantics(Tag {
                key: "conditional-description".into(),
                label: "Help host".into(),
            })
    } else {
        Modifier::new()
    };
    crate::layout::layout(Overlap).modifier(modifier);
}

#[test]
fn toggling_help_adds_and_removes_its_accessible_tooltip() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new().content(|| conditional_description(probe.clone()));
    session.frame();
    assert!(semantic_reading_order(&session).is_empty());
    let visible = probe.reverse.get().expect("Visibility state");
    visible.set(true);
    session.advance(std::time::Duration::from_millis(16));
    assert_eq!(
        session.accessibility_node("Help host").1.tooltip(),
        Some("Help text")
    );
    visible.set(false);
    session.advance(std::time::Duration::from_millis(16));
    assert!(semantic_reading_order(&session).is_empty());
}

#[compost]
fn scoped_fixture(probe: FixtureObservation) {
    let changed = remember(|| false);
    probe.reverse.set(Some(changed));
    let changed = changed.get();
    let scopes = remember(|| (FocusScopeNode::new(), FocusScopeNode::new())).get();
    probe.scopes.set(Some(scopes));
    crate::layout::layout(Overlap)
        .modifier(
            Modifier::new()
                .focus_scope(Some(if changed { scopes.1 } else { scopes.0 }))
                .push_semantics(Hint(
                    if changed {
                        "Updated hint"
                    } else {
                        "First hint"
                    }
                    .to_owned(),
                )),
        )
        .child(move || {
            let probe = probe.clone();
            ordered_branch(0, probe.clone());
        });
}

#[test]
fn a_control_uses_its_updated_focus_scope_and_accessible_description() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new()
        .content(|| scoped_fixture(probe.clone()))
        .viewport(100, 100);
    session.frame();
    let requester = probe.requesters.with(|items| items[&0]);
    let (old_scope, new_scope) = probe.scopes.get().expect("Remembered focus scopes");
    requester.request_focus();
    assert!(old_scope.has_focus());
    assert!(!new_scope.has_focus());
    session.advance(std::time::Duration::from_millis(8));
    assert_eq!(
        session.accessibility_node("Sibling 0").1.description(),
        Some("First hint")
    );
    probe.reverse.get().expect("Changed state").set(true);
    session.advance(std::time::Duration::from_millis(8));
    requester.request_focus();
    assert!(requester.is_focused());
    assert!(
        new_scope.has_focus(),
        "Retained target must attach to the replacement scope"
    );
    assert!(!old_scope.has_focus());
    assert_eq!(
        session.accessibility_node("Sibling 0").1.description(),
        Some("Updated hint"),
        "Sibling description follows its current focus scope"
    );
}

#[compost]
fn optional_leaf(visible: State<bool>) {
    if visible.get() {
        crate::layout::layout(Overlap).modifier(Modifier::new().push_semantics(Tag {
            key: "optional".into(),
            label: "Optional".into(),
        }));
    }
}

#[compost]
fn optional_leaf_host(probe: FixtureObservation) {
    let visible = remember(|| true);
    probe.armed.set(Some(visible));
    crate::layout::layout(Overlap).child(move || optional_leaf(visible));
}

#[test]
fn a_call_that_stops_emitting_its_node_still_observes_its_state() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new()
        .content(|| optional_leaf_host(probe.clone()))
        .viewport(100, 100);
    session.frame();
    let visible = probe.armed.get().expect("visibility state");
    for shown in [false, true, false, true] {
        visible.set(shown);
        session.advance(std::time::Duration::from_millis(8));
        assert_eq!(
            semantic_reading_order(&session),
            if shown {
                vec!["Optional"]
            } else {
                Vec::<&str>::new()
            },
        );
    }
}

#[compost]
fn tagged_leaf(label: String) {
    crate::layout::layout(Overlap).modifier(Modifier::new().push_semantics(Tag {
        key: label.clone(),
        label,
    }));
}

#[compost]
fn leading_content_host(probe: FixtureObservation) {
    let version = remember(|| 0_u32);
    probe.version.set(Some(version));
    crate::layout::layout(Overlap).child(move || {
        tagged_leaf("Before".to_owned());
        crate::layout::layout(RevisionedOverlap(version.get())).child(|| {
            tagged_leaf("Inside".to_owned());
        });
    });
}

#[test]
fn updating_nested_content_preserves_reading_order() {
    let probe = FixtureObservation::default();
    let mut session = UiTest::new()
        .content(|| leading_content_host(probe.clone()))
        .viewport(100, 100);
    session.frame();
    let version = probe.version.get().expect("version state");
    for revision in 1..3 {
        version.set(revision);
        session.advance(std::time::Duration::from_millis(8));
        assert_eq!(semantic_reading_order(&session), ["Before", "Inside"]);
    }
}

#[compost]
fn nested_cursors(outer: Modifier) {
    crate::layout::layout(Overlap).modifier(outer).child(|| {
        use crate::modifier::CursorModifierExt as _;

        let pointer = Modifier::new().hover_cursor_icon(winit::window::CursorIcon::Pointer);
        crate::layout::layout(RevisionedOverlap(0))
            .modifier(pointer)
            .child(|| {
                tagged_leaf("Leaf".to_owned());
            });
    });
}

#[test]
fn an_overriding_cursor_icon_stands_in_for_those_within_it() {
    use winit::window::CursorIcon;

    use crate::modifier::CursorModifierExt as _;

    let shown = |outer: fn(Modifier) -> Modifier| {
        let mut ui = UiTest::new().viewport(100, 100).content(move || {
            nested_cursors(outer(Modifier::new()));
        });
        ui.frame();
        ui.pointer_move(crate::cursor::MOUSE_POINTER_ID, PxPosition::ZERO);
        ui.frame();
        ui.cursor_icon()
    };
    assert_eq!(
        shown(|outer| outer.hover_cursor_icon(CursorIcon::NsResize)),
        CursorIcon::Pointer
    );
    assert_eq!(
        shown(|outer| outer.override_cursor_icon(CursorIcon::NsResize)),
        CursorIcon::NsResize
    );
}

/// As in Compose, a requester goes to the first below that takes the focus, and changes nothing else.
#[test]
fn a_requester_on_what_takes_no_focus_finds_the_first_below_it() {
    use focus::FocusState::Active;

    let mut targets = Vec::new();
    let seen = SeenFocus::default();
    let ui = UiTest::new();
    ui.run(|| targets.extend((0..4).map(|_| FocusRequester::new())));
    let shown = targets.clone();
    let mut ui = ui
        .viewport(100, 100)
        .content(|| requested_group(shown.clone(), seen.clone()));
    ui.frames(2);
    ui.run(|| targets[0].request_focus());
    ui.frames(2);
    assert!(targets[2].is_focused());
    assert_eq!(seen.take(), [(1, Active), (0, Active)]);
}

type SeenFocus = crate::testing::TestProbe<Vec<(usize, focus::FocusState)>>;

/// A leaf, then a group with the first of `targets` and the other leaves in it.
#[compost]
fn requested_group(targets: Vec<FocusRequester>, seen: SeenFocus) {
    let watch = move |at: usize, seen: SeenFocus| {
        Modifier::new().on_focus_changed(move |now: focus::FocusState| {
            seen.with_mut(|seen| seen.push((at, now)));
        })
    };
    crate::layout::layout(Overlap)
        .modifier(watch(0, seen.clone()))
        .child(move || {
            focus_leaf(targets[1]);
            let targets = targets.clone();
            crate::layout::layout(Overlap)
                .modifier(watch(1, seen.clone()).focus_requester(targets[0]))
                .child(move || {
                    focus_leaf(targets[2]);
                    focus_leaf(targets[3]);
                });
        });
}

#[compost]
fn focus_leaf(target: FocusRequester) {
    crate::layout::layout(Overlap).modifier(Modifier::new().focus_requester(target).focus_target());
}

#[compost]
fn watched_group(at: usize, targets: Vec<FocusRequester>, seen: SeenFocus) {
    crate::layout::layout(Overlap)
        .modifier(
            Modifier::new().on_focus_changed(move |now: focus::FocusState| {
                seen.with_mut(|seen| seen.push((at, now)));
            }),
        )
        .child(move || {
            for (at, &target) in targets.iter().enumerate() {
                crate::key(at, || {
                    focus_leaf(target);
                });
            }
        });
}

#[compost]
fn watched_groups(groups: Vec<Vec<FocusRequester>>, seen: SeenFocus) {
    crate::layout::layout(Overlap).child(move || {
        for (at, group) in groups.iter().enumerate() {
            crate::key(at, || {
                watched_group(at, group.clone(), seen.clone());
            });
        }
    });
}

#[test]
fn a_node_that_only_watches_focus_hears_of_the_focus_below_it() {
    use focus::FocusState::{Active, Inactive};

    let mut targets = Vec::new();
    let seen = SeenFocus::default();
    let ui = UiTest::new();
    ui.run(|| targets.extend((0..3).map(|_| FocusRequester::new())));
    let groups = [vec![targets[0], targets[1]], vec![targets[2]]];
    let watching = seen.clone();
    let mut ui = ui.viewport(100, 100).content(move || {
        watched_groups(groups.to_vec(), watching.clone());
    });
    ui.frames(2);
    let mut told = |does: &dyn Fn()| {
        ui.run(does);
        ui.frames(2);
        seen.take()
    };
    assert_eq!(told(&|| targets[0].request_focus()), [(0, Active)]);
    // From one to the other within the same group nothing changes for it.
    assert_eq!(told(&|| targets[1].request_focus()), []);
    assert_eq!(
        told(&|| targets[2].request_focus()),
        [(0, Inactive), (1, Active)]
    );
    assert_eq!(told(&|| focus::clear_focus(false)), [(1, Inactive)]);
}
