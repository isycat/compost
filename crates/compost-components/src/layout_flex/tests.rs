use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
use compost_ui::{
    AxisConstraint, ComputedData, Dp, LayoutPolicy, LayoutResult, MeasurementError, Modifier, Px,
    RenderSlot, State, compost, layout::MeasureScope, remember, testing::UiTest,
};

use crate::{
    alignment::{Alignment, CrossAxisAlignment, MainAxisAlignment},
    boxed::boxed,
    column::column,
    modifier::ModifierExt as _,
    row::row,
};

#[compost]
fn aligned_children_fixture(
    vertical: bool,
    parent: compost_ui::testing::TestProbe<Option<State<CrossAxisAlignment>>>,
) {
    let alignment = remember(|| CrossAxisAlignment::Start);
    parent.with_mut(|saved| *saved = Some(alignment));
    let children = RenderSlot::new(|| {
        for (tag, aligned) in [("explicit", true), ("inherited", false)] {
            let mut frame = Modifier::new().size(Dp(12.0), Dp(10.0));
            if aligned {
                frame = frame.align(Alignment::BottomEnd).align(Alignment::TopStart);
            }
            boxed().modifier(frame.semantics(SemanticsArgs {
                test_tag: Some(tag.into()),
                ..SemanticsArgs::clear()
            }));
        }
    });
    let frame = Modifier::new().size(Dp(100.0), Dp(50.0));
    if vertical {
        column()
            .modifier(frame)
            .cross_axis_alignment(alignment.get())
            .children_shared(children);
    } else {
        row()
            .modifier(frame)
            .cross_axis_alignment(alignment.get())
            .children_shared(children);
    }
}

#[test]
fn child_alignment_overrides_the_parent_on_the_cross_axis() {
    for vertical in [false, true] {
        let parent = compost_ui::testing::TestProbe::default();
        let mut session = UiTest::new().viewport(120, 80).content(|| {
            aligned_children_fixture(vertical, parent.clone());
        });
        for centered in [false, true] {
            let frame = session.frame();
            if vertical {
                frame.node("explicit").position(88, 0);
                frame
                    .node("inherited")
                    .position(if centered { 44 } else { 0 }, 10);
            } else {
                frame.node("explicit").position(0, 40);
                frame
                    .node("inherited")
                    .position(12, if centered { 20 } else { 0 });
            }
            parent.get().unwrap().set(CrossAxisAlignment::Center);
        }
    }
}

#[derive(Clone)]
struct Inputs {
    ink: bool,
    end: bool,
    stretch: bool,
    weight: f32,
    reverse: bool,
    count: u32,
}

#[derive(Clone, Copy, Default)]
struct FixtureHandles {
    inputs: Option<State<Inputs>>,
    width: Option<State<Dp>>,
}

#[compost]
fn padded_constraint_fixture(
    vertical: bool,
    observed: compost_ui::testing::TestProbe<FixtureHandles>,
) {
    let width = remember(|| Dp(16.0));
    observed.with_mut(|handles| handles.width = Some(width));
    let children = RenderSlot::new(move || {
        boxed().modifier(Modifier::new().size(width.get(), width.get()));
        boxed()
            .modifier(
                Modifier::new()
                    .size(Dp(60.0), Dp(40.0))
                    .padding_all(Dp(5.0)),
            )
            .children(|| {
                leaf().id(77);
            });
    });
    if vertical {
        column().children_shared(children);
    } else {
        row().children_shared(children);
    }
}

#[test]
fn fixed_size_wrappers_keep_child_size_and_update_its_origin() {
    for vertical in [false, true] {
        let observed = compost_ui::testing::TestProbe::default();
        let mut session = UiTest::new()
            .content(|| {
                padded_constraint_fixture(vertical, observed.clone());
            })
            .viewport(200, 200);
        session
            .frame()
            .node("flex-77")
            .size(20, 10)
            .position(if vertical { 5 } else { 21 }, if vertical { 21 } else { 5 });
        observed.get().width.unwrap().set(Dp(24.0));
        session
            .frames(1)
            .node("flex-77")
            .size(20, 10)
            .position(if vertical { 5 } else { 29 }, if vertical { 29 } else { 5 });
        session
            .frames(1)
            .node("flex-77")
            .size(20, 10)
            .position(if vertical { 5 } else { 29 }, if vertical { 29 } else { 5 });
    }
}

#[derive(Clone, PartialEq)]
struct Leaf;

impl LayoutPolicy for Leaf {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        Ok(LayoutResult::new(ComputedData {
            width: scope.parent_constraint().width().clamp(Px(20)),
            height: scope.parent_constraint().height().clamp(Px(10)),
        }))
    }
}

#[compost]
fn leaf(id: Option<u32>, weight: Option<f32>) {
    compost_ui::layout::layout(Leaf).modifier(
        Modifier::new()
            .weight(weight.unwrap_or(0.0))
            .semantics(SemanticsArgs {
                test_tag: Some(format!("flex-{}", id.unwrap_or(0))),
                ..SemanticsArgs::clear()
            }),
    );
}

#[compost]
fn fixture(vertical: bool, observed: compost_ui::testing::TestProbe<FixtureHandles>) {
    let inputs = remember(|| Inputs {
        ink: false,
        end: false,
        stretch: false,
        weight: 0.0,
        reverse: false,
        count: 2,
    });
    observed.with_mut(|handles| handles.inputs = Some(inputs));
    let current = inputs.get();
    let children = RenderSlot::new(move || {
        let current = inputs.get();
        for index in 0..current.count {
            let id = if current.reverse {
                current.count - index - 1
            } else {
                index
            };
            leaf().id(id).weight(if id == 0 {
                current.weight
            } else if current.weight > 0.0 {
                1.0
            } else {
                0.0
            });
        }
    });
    let cross = if current.stretch {
        CrossAxisAlignment::Stretch
    } else if current.end {
        CrossAxisAlignment::End
    } else {
        CrossAxisAlignment::Start
    };
    let main = if current.end {
        MainAxisAlignment::End
    } else {
        MainAxisAlignment::Start
    };
    let modifier = Modifier::new()
        .background(if current.ink {
            compost_ui::Color::BLACK
        } else {
            compost_ui::Color::WHITE
        })
        .constrain(
            Some(AxisConstraint::exact(Px(if vertical { 60 } else { 100 }))),
            Some(AxisConstraint::exact(Px(if vertical { 100 } else { 60 }))),
        );
    if vertical {
        column()
            .modifier(modifier)
            .main_axis_alignment(main)
            .cross_axis_alignment(cross)
            .children_shared(children);
    } else {
        row()
            .modifier(modifier)
            .main_axis_alignment(main)
            .cross_axis_alignment(cross)
            .children_shared(children);
    }
}

#[test]
fn flex_alignment_updates_positions_sizes_and_structure() {
    for vertical in [false, true] {
        let observed = compost_ui::testing::TestProbe::default();
        let mut session = UiTest::new()
            .content(|| {
                fixture(vertical, observed.clone());
            })
            .viewport(240, 180);
        session.frame().node("flex-0").rect(0, 0, 20, 10);
        let inputs = observed.get().inputs.unwrap();
        inputs.with_mut(|inputs| inputs.ink = true);
        session
            .advance(std::time::Duration::from_millis(8))
            .node("flex-0")
            .position(0, 0);
        inputs.with_mut(|inputs| inputs.end = true);
        let snapshot = session.advance(std::time::Duration::from_nanos(8_666_667));
        snapshot.node("flex-0").position(
            if vertical { 40 } else { 60 },
            if vertical { 80 } else { 50 },
        );
        inputs.with_mut(|inputs| inputs.stretch = true);
        let snapshot = session.frames(1);
        snapshot.node("flex-0").size(
            if vertical { 60 } else { 20 },
            if vertical { 10 } else { 60 },
        );
        inputs.with_mut(|inputs| {
            inputs.stretch = false;
            inputs.end = false;
            inputs.weight = 2.0;
        });
        let snapshot = session.frames(1);
        snapshot.node("flex-0").size(
            if vertical { 20 } else { 67 },
            if vertical { 67 } else { 10 },
        );
        snapshot.node("flex-1").size(
            if vertical { 20 } else { 33 },
            if vertical { 33 } else { 10 },
        );
        inputs.with_mut(|inputs| inputs.reverse = true);
        let snapshot = session.frames(1);
        snapshot.node("flex-1").position(0, 0);
        snapshot
            .node("flex-0")
            .position(if vertical { 0 } else { 33 }, if vertical { 33 } else { 0 });
        inputs.with_mut(|inputs| inputs.count = 3);
        let snapshot = session.frames(1);
        snapshot.node("flex-2").position(0, 0);
        snapshot
            .node("flex-0")
            .size(
                if vertical { 20 } else { 50 },
                if vertical { 50 } else { 10 },
            )
            .position(if vertical { 0 } else { 50 }, if vertical { 50 } else { 0 });
        inputs.with_mut(|inputs| inputs.count = 1);
        session
            .frames(1)
            .node("flex-0")
            .size(
                if vertical { 20 } else { 100 },
                if vertical { 100 } else { 10 },
            )
            .position(0, 0);
    }
}

#[test]
fn one_child_with_space_between_stands_at_the_start() {
    use crate::flow_row::flow_row;

    let mark = || {
        boxed().modifier(
            Modifier::new()
                .size(Dp(30.0), Dp(10.0))
                .semantics(SemanticsArgs {
                    test_tag: Some("only".into()),
                    ..SemanticsArgs::clear()
                }),
        );
    };
    let across = || Modifier::new().width(Dp(100.0));
    let mut rows = UiTest::new().viewport(120, 80).content(move || {
        row()
            .modifier(across())
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .children(mark);
    });
    rows.frame().node("only").position(0, 0);
    let mut lines = UiTest::new().viewport(120, 80).content(move || {
        flow_row()
            .modifier(across())
            .main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .children(mark);
    });
    lines.frame().node("only").position(0, 0);
}
