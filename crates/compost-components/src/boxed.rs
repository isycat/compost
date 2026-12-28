//! A container for stacking and aligning multiple children.
//!
//! ## Usage
//!
//! Use to create layered UIs, overlays, or composite controls.
use compost_ui::{
    ComputedData, Constraint, LayoutResult, MeasurementError, Modifier, Px, PxPosition, RenderSlot,
    RenderSlotWith, State, compost,
    layout::{MeasureScope, PlacementResult, PlacementScope},
    remember,
};
use smallvec::SmallVec;

use crate::alignment::Alignment;

pub(crate) fn center_offset(container: Px, child: Px) -> Px {
    let delta = container.0 - child.0;
    Px(delta.div_euclid(2) + delta.rem_euclid(2))
}

fn center_axis(container: Px, child: Px) -> f32 {
    center_offset(container, child).to_f32()
}

pub(crate) fn compute_child_offset(
    alignment: Alignment,
    container_w: Px,
    container_h: Px,
    child_w: Px,
    child_h: Px,
) -> (f32, f32) {
    match alignment {
        Alignment::TopStart => (0.0, 0.0),
        Alignment::TopCenter => (center_axis(container_w, child_w), 0.0),
        Alignment::TopEnd => ((container_w.0 - child_w.0) as f32, 0.0),
        Alignment::CenterStart => (0.0, center_axis(container_h, child_h)),
        Alignment::Center => (
            center_axis(container_w, child_w),
            center_axis(container_h, child_h),
        ),
        Alignment::CenterEnd => (
            (container_w.0 - child_w.0) as f32,
            center_axis(container_h, child_h),
        ),
        Alignment::BottomStart => (0.0, (container_h.0 - child_h.0) as f32),
        Alignment::BottomCenter => (
            center_axis(container_w, child_w),
            (container_h.0 - child_h.0) as f32,
        ),
        Alignment::BottomEnd => (
            (container_w.0 - child_w.0) as f32,
            (container_h.0 - child_h.0) as f32,
        ),
    }
}

/// # boxed
///
/// A container that overlays its children, aligning them relative to each
/// other.
///
/// ## Usage
///
/// Stack children on top of each other to create layered interfaces, such as a
/// badge on an icon or text over an image.
///
/// ## Parameters
///
/// - `alignment` — default alignment applied to children without parent data.
/// - `modifier` — modifier chain applied to the boxed container.
/// - `children` — child slot rendered inside the boxed container.
///
/// ## Examples
///
/// ```
/// use compost_components::{alignment::Alignment, boxed::boxed, md3::text::text};
/// use compost_foundation::modifier::ModifierExt as _;
/// use compost_ui::Modifier;
///
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// boxed().children(|| {
///     text("Background");
///     text("Foreground")
///         .modifier(Modifier::new().align(Alignment::Center));
/// });
/// # }
/// ```
#[compost]
pub fn boxed(
    alignment: Option<Alignment>,
    modifier: Option<Modifier>,
    children: Option<RenderSlot>,
    propagate_min_constraints: Option<bool>,
) {
    let alignment = alignment.unwrap_or_default();
    let modifier = modifier.unwrap_or_default();
    compost_ui::layout::layout(BoxedLayout {
        alignment,
        propagate_min_constraints: propagate_min_constraints.unwrap_or(false),
        constraints: None,
    })
    .modifier(modifier)
    .child(children.unwrap_or_else(RenderSlot::empty));
}

/// Stacks and aligns children whose composition depends on the available width or height.
/// The content receives the box's incoming constraints before child measurement.
#[compost]
pub fn box_with_constraints(
    content: RenderSlotWith<Constraint>,
    alignment: Option<Alignment>,
    propagate_min_constraints: Option<bool>,
    modifier: Option<Modifier>,
) {
    let constraints = remember(|| None::<Constraint>);
    let current = constraints.get();
    compost_ui::layout::layout(BoxedLayout {
        alignment: alignment.unwrap_or_default(),
        propagate_min_constraints: propagate_min_constraints.unwrap_or(false),
        constraints: Some(constraints),
    })
    .modifier(modifier.unwrap_or_default())
    .child(move || {
        if let Some(current) = current {
            content.render(current);
        }
    });
}

#[derive(Clone, PartialEq)]
struct BoxedLayout {
    alignment: Alignment,
    propagate_min_constraints: bool,
    constraints: Option<State<Option<Constraint>>>,
}

impl compost_ui::LayoutPolicy for BoxedLayout {
    fn place(
        &self,
        scope: &PlacementScope<'_>,
        _inner: &PlacementResult,
    ) -> Option<PlacementResult> {
        let size = scope.size();
        let mut result = LayoutResult::new(size);
        for child in scope.children() {
            let alignment = child
                .parent_data::<compost_foundation::modifier::AlignmentParentData>()
                .map_or(self.alignment, |data| data.alignment);
            let child_size = child.size();
            let (x, y) = compute_child_offset(
                alignment,
                size.width,
                size.height,
                child_size.width,
                child_size.height,
            );
            result.place_child(child, PxPosition::from_f32_xy(x, y));
        }
        Some(result.into_placement_result())
    }

    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        if let Some(constraints) = self.constraints {
            input.resolve_content_constraints(constraints);
        }
        let parent = *input.parent_constraint().as_ref();
        let ordinary = if self.propagate_min_constraints {
            parent
        } else {
            input.parent_constraint().without_min()
        };
        let mut size = ComputedData::min_from_constraint(&parent);
        let mut children = SmallVec::<[_; 8]>::new();
        for child in input.children() {
            let alignment = child
                .parent_data::<compost_foundation::modifier::AlignmentParentData>(input)
                .map_or(self.alignment, |data| data.alignment);
            let measured = if child
                .parent_data::<compost_foundation::modifier::MatchParentSize>(input)
                .is_some()
            {
                None
            } else {
                let measured = child.measure(input, &ordinary)?.size();
                size.width = size.width.max(measured.width);
                size.height = size.height.max(measured.height);
                Some(measured)
            };
            children.push((child, alignment, measured));
        }
        size.width = parent.width.clamp(size.width);
        size.height = parent.height.clamp(size.height);
        let exact = Constraint::exact(size.width, size.height);
        let mut result = LayoutResult::new(size);
        for (child, alignment, measured) in children {
            let child_size = match measured {
                Some(measured) => measured,
                None => child.measure(input, &exact)?.size(),
            };
            let (x, y) = compute_child_offset(
                alignment,
                size.width,
                size.height,
                child_size.width,
                child_size.height,
            );
            result.place_child(child, PxPosition::from_f32_xy(x, y));
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use compost_foundation::modifier::{ClickableArgs, ModifierExt as _, SemanticsArgs};
    use compost_ui::{
        AxisConstraint, Callback, ComputedData, Dp, FloatRect, LayoutCoordinates, LayoutResult,
        MeasurementError, Modifier, NoopDrawModifier, Px, compost,
        layout::{MeasureScope, layout},
        modifier::FocusModifierExt as _,
        testing::{TestProbe, UiTest},
    };

    use crate::alignment::Alignment;

    use super::boxed;

    #[compost]
    fn constrained_touch_targets(
        layout_bounds: TestProbe<Vec<FloatRect>>,
        actions: TestProbe<Vec<&'static str>>,
    ) {
        crate::md3::theme::material_theme().child(move || {
            let layout_bounds = layout_bounds.clone();
            let actions = actions.clone();
            crate::column::column().children(move || {
                let record = layout_bounds.clone();
                let click = actions.clone();
                boxed()
                    .modifier(Modifier::new().size(Dp(40.0), Dp(40.0)).clip_to_bounds())
                    .children(move || {
                        let record = record.clone();
                        let click = click.clone();
                        crate::md3::button::button()
                            .modifier(
                                Modifier::new()
                                    .required_size(Dp(48.0), Dp(48.0))
                                    .on_layout_coordinates(move |coords: LayoutCoordinates| {
                                        record
                                            .with_mut(|bounds| bounds.push(coords.window_bounds()));
                                    }),
                            )
                            .accessibility_label("Required button")
                            .on_click(move || click.with_mut(|actions| actions.push("button")))
                            .child(|| {});
                    });
                let record = layout_bounds.clone();
                let toggle = actions.clone();
                boxed()
                    .modifier(Modifier::new().size(Dp(40.0), Dp(40.0)).clip_to_bounds())
                    .children(move || {
                        let record = record.clone();
                        let toggle = toggle.clone();
                        crate::md3::switch::switch(false)
                            .modifier(Modifier::new().on_layout_coordinates(
                                move |coords: LayoutCoordinates| {
                                    record.with_mut(|bounds| bounds.push(coords.window_bounds()));
                                },
                            ))
                            .accessibility_label("Constrained switch")
                            .on_toggle(move |_| toggle.with_mut(|actions| actions.push("switch")));
                    });
                fixed_test_box()
                    .width(12)
                    .height(12)
                    .tag("after_touch_targets".into());
            });
        });
    }

    #[test]
    fn constrained_controls_center_actual_size_without_displacing_siblings() {
        let layout_bounds = TestProbe::default();
        let actions = TestProbe::default();
        let mut ui = UiTest::new()
            .viewport(100, 120)
            .content(|| constrained_touch_targets(layout_bounds.clone(), actions.clone()));
        ui.frames(2).node("after_touch_targets").position(0, 80);

        let bounds = layout_bounds.get();
        assert!(bounds.contains(&FloatRect {
            x: -4.0,
            y: -4.0,
            width: 48.0,
            height: 48.0
        }));
        assert!(
            bounds.iter().any(|bounds| {
                bounds.y == 36.0 && bounds.height == 48.0 && bounds.x + bounds.width / 2.0 == 20.0
            }),
            "{bounds:?}"
        );

        let (button, node) = ui.accessibility_node("Required button");
        let button_bounds = node.bounds().unwrap();
        assert_eq!(
            (
                button_bounds.x0,
                button_bounds.y0,
                button_bounds.x1,
                button_bounds.y1
            ),
            (0.0, 0.0, 40.0, 40.0)
        );
        assert!(ui.accessibility_action(button, compost_ui::accesskit::Action::Focus));
        ui.frame();
        assert!(actions.get().is_empty());

        ui.click_at(compost_ui::PxPosition::from_f32_xy(20.0, 20.0));
        ui.click_at(compost_ui::PxPosition::from_f32_xy(20.0, 60.0));
        assert_eq!(actions.get(), ["button", "switch"]);
    }

    #[derive(Clone, PartialEq)]
    struct FixedTestLayout {
        width: i32,
        height: i32,
    }

    impl compost_ui::LayoutPolicy for FixedTestLayout {
        fn measure(&self, _input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
            Ok(LayoutResult::new(ComputedData {
                width: Px::new(self.width),
                height: Px::new(self.height),
            }))
        }
    }

    #[compost]
    fn fixed_test_box(
        modifier: Option<Modifier>,
        tag: Option<String>,
        width: Option<i32>,
        height: Option<i32>,
    ) {
        let modifier = modifier.unwrap_or_default();
        let tag = tag.unwrap_or_default();
        let width = width.unwrap_or_default();
        let height = height.unwrap_or_default();

        compost_ui::layout::layout(FixedTestLayout { width, height })
            .draw(NoopDrawModifier)
            .modifier(modifier.then(Modifier::new().semantics(SemanticsArgs {
                test_tag: Some(tag),
                ..SemanticsArgs::clear()
            })));
    }

    #[compost]
    fn boxed_layout_case() {
        boxed()
            .alignment(Alignment::TopStart)
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(Px::new(100))),
                Some(AxisConstraint::exact(Px::new(80))),
            ))
            .children(|| {
                boxed_start_box();
                layout(compost_ui::layout::Stack)
                    .modifier(Modifier::new().align(Alignment::BottomEnd))
                    .child(|| {
                        boxed_end_box();
                    });
            });
    }

    #[compost]
    fn boxed_start_box() {
        fixed_test_box()
            .tag("boxed_start".to_string())
            .width(20)
            .height(10);
    }

    #[compost]
    fn boxed_end_box() {
        fixed_test_box()
            .tag("boxed_end".to_string())
            .width(30)
            .height(15);
    }

    #[compost]
    fn boxed_center_case() {
        boxed()
            .alignment(Alignment::Center)
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(Px::new(101))),
                Some(AxisConstraint::exact(Px::new(81))),
            ))
            .children(|| {
                fixed_test_box()
                    .tag("boxed_center".to_string())
                    .width(20)
                    .height(10);
            });
    }

    #[compost]
    fn boxed_forwarded_parent_data_case() {
        boxed()
            .alignment(Alignment::TopStart)
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(Px::new(100))),
                Some(AxisConstraint::exact(Px::new(80))),
            ))
            .children(|| {
                fixed_test_box()
                    .modifier(Modifier::new().align(Alignment::Center))
                    .tag("boxed_forwarded".to_string())
                    .width(20)
                    .height(10);
            });
    }

    #[test]
    fn matching_layers_take_the_final_box_size_without_growing_its_content() {
        use compost_ui::{Dp, testing::UiTest};
        let tag = |name: &str| SemanticsArgs {
            test_tag: Some(name.to_string()),
            ..SemanticsArgs::clear()
        };
        for (factor, width, height) in [(1.0, 43, 27), (1.5, 65, 41)] {
            let ui = UiTest::new()
                .viewport(320, 180)
                .scale_factor(factor)
                .content(move || {
                    boxed().children(move || {
                        boxed()
                            .modifier(Modifier::new().semantics(tag("wrap")))
                            .children(move || {
                                boxed().modifier(
                                    Modifier::new()
                                        .match_parent_size()
                                        .semantics(tag("behind"))
                                        .size(Dp(150.0), Dp(90.0)),
                                );
                                boxed().modifier(Modifier::new().size(Dp(43.0), Dp(27.0)));
                                boxed().modifier(
                                    Modifier::new().match_parent_size().semantics(tag("front")),
                                );
                            });
                    });
                })
                .frame();
            for name in ["wrap", "behind", "front"] {
                ui.node(name).rect(0, 0, width, height);
            }
        }
    }

    #[test]
    fn constrained_box_and_weighted_row_place_children_at_fractional_density() {
        use super::box_with_constraints;
        use crate::{column::column, row::row};
        use compost_ui::{Dp, testing::UiTest};

        let tag = |name: &str| SemanticsArgs {
            test_tag: Some(name.to_string()),
            ..SemanticsArgs::clear()
        };
        for (factor, panel, corner, cells) in [
            (
                1.0,
                (27, 101, 31),
                (74, 43, 27, 15),
                [(0, 33), (34, 33), (68, 33)],
            ),
            (
                1.5,
                (41, 152, 47),
                (111, 65, 41, 23),
                [(0, 50), (52, 49), (103, 49)],
            ),
        ] {
            let frame = UiTest::new()
                .viewport(320, 180)
                .scale_factor(factor)
                .content(move || {
                    boxed()
                        .modifier(Modifier::new().fill_max_size())
                        .children(move || {
                            column().children(move || {
                                boxed().modifier(Modifier::new().size(Dp(43.0), Dp(27.0)));
                                box_with_constraints(move |_| {
                                    boxed().modifier(
                                        Modifier::new()
                                            .align(Alignment::BottomEnd)
                                            .size(Dp(27.0), Dp(15.0))
                                            .semantics(tag("corner")),
                                    );
                                })
                                .modifier(
                                    Modifier::new()
                                        .size(Dp(101.0), Dp(31.0))
                                        .semantics(tag("fixed")),
                                );
                                row()
                                    .modifier(Modifier::new().width(Dp(101.0)))
                                    .item_spacing(Dp(1.0))
                                    .children(move || {
                                        for name in ["cell0", "cell1", "cell2"] {
                                            boxed().modifier(
                                                Modifier::new()
                                                    .weight(1.0)
                                                    .height(Dp(12.0))
                                                    .semantics(tag(name)),
                                            );
                                        }
                                    });
                            });
                        });
                })
                .frame();
            frame.node("fixed").rect(0, panel.0, panel.1, panel.2);
            frame
                .node("corner")
                .rect(corner.0, corner.1, corner.2, corner.3);
            for (name, (left, width)) in ["cell0", "cell1", "cell2"].into_iter().zip(cells) {
                frame.node(name).rect(
                    left,
                    panel.0 + panel.2,
                    width,
                    if factor == 1.0 { 12 } else { 18 },
                );
            }
        }
    }

    #[test]
    fn boxed_honors_child_alignment_override() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(120, 100)
            .content(boxed_layout_case)
            .frame();
        layout.node("boxed_start").rect(0, 0, 20, 10);
        layout.node("boxed_end").rect(70, 65, 30, 15);
    }

    #[test]
    fn boxed_uses_default_alignment_for_children_without_parent_data() {
        compost_ui::testing::UiTest::new()
            .viewport(120, 100)
            .content(boxed_center_case)
            .frame()
            .node("boxed_center")
            .rect(41, 36, 20, 10);
    }

    #[test]
    fn boxed_honors_alignment_on_wrapped_children() {
        compost_ui::testing::UiTest::new()
            .viewport(120, 100)
            .content(boxed_forwarded_parent_data_case)
            .frame()
            .node("boxed_forwarded")
            .rect(40, 35, 20, 10);
    }

    /// Shows one of its children.
    #[derive(Clone, Copy, PartialEq)]
    struct Only(usize);

    impl compost_ui::LayoutPolicy for Only {
        fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
            let given = *scope.parent_constraint().as_ref();
            let child = scope.children()[self.0];
            let size = child.measure(scope, &given)?.size();
            let mut result = LayoutResult::new(size);
            result.place_child(child, compost_ui::PxPosition::ZERO);
            Ok(result)
        }
    }

    #[compost]
    fn hidden_and_shown(at: compost_ui::State<(usize, usize)>) {
        let (shown, page) = at.get();
        layout(Only(shown)).child(move || {
            boxed().children(move || {
                compost_ui::key(page, || {
                    crate::spacer::spacer()
                        .modifier(Modifier::new().size(Dp(10.0 + page as f64), Dp(5.0)));
                });
            });
            boxed().children(move || {
                if shown == 1 {
                    super::box_with_constraints(|_| {
                        crate::spacer::spacer().modifier(Modifier::new().size(Dp(30.0), Dp(5.0)));
                    });
                }
            });
        });
    }

    #[test]
    fn what_changed_while_hidden_is_measured_when_shown_again() {
        let ui = UiTest::new().viewport(100, 100);
        let at = ui.state((0, 0));
        let mut ui = ui.content(move || {
            boxed()
                .modifier(Modifier::new().semantics(SemanticsArgs {
                    test_tag: Some("shown".into()),
                    ..SemanticsArgs::default()
                }))
                .children(move || {
                    hidden_and_shown(at);
                });
        });
        ui.frame().node("shown").width(10);
        // The hidden child changes in a frame that is laid out twice, for the constraints
        // the other one asks for.
        ui.run(|| at.set((1, 5)));
        ui.frame().node("shown").width(30);
        ui.run(|| at.set((0, 5)));
        ui.frame().node("shown").width(15);
    }
    #[compost]
    fn sized_by(size: compost_ui::CallbackWith<f64, Modifier>) {
        boxed().modifier(size.call(10.0));
    }

    #[compost]
    fn sized_times(times: compost_ui::State<f64>) {
        let times = times.get();
        sized_by(move |size: f64| {
            Modifier::new()
                .width(Dp(size * times))
                .semantics(SemanticsArgs {
                    test_tag: Some("sized".into()),
                    ..SemanticsArgs::default()
                })
        });
    }

    #[test]
    fn what_asks_a_callback_as_it_is_built_is_built_again_when_the_callback_changes() {
        let ui = UiTest::new().viewport(100, 100);
        let times = ui.state(1.0);
        let mut ui = ui.content(move || {
            sized_times(times);
        });
        ui.frame().node("sized").width(10);
        ui.run(|| times.set(3.0));
        ui.frame().node("sized").width(30);
    }

    #[compost]
    fn larger_than_its_place(heard: TestProbe<Vec<&'static str>>) {
        let (inside, around) = (heard.clone(), heard);
        let inside = Callback::new(move || inside.with_mut(|heard| heard.push("inner")));
        let around = Callback::new(move || around.with_mut(|heard| heard.push("around")));
        let clicks = |on_click| ClickableArgs {
            on_click,
            ..ClickableArgs::default()
        };
        let inner = Modifier::new()
            .size(Dp(10.0), Dp(10.0))
            .required_size(Dp(20.0), Dp(20.0))
            .clickable(clicks(inside));
        boxed()
            .modifier(
                Modifier::new()
                    .clickable(clicks(around))
                    .padding_all(Dp(20.0)),
            )
            .children(move || {
                boxed().modifier(inner.clone());
            });
    }

    /// A required size larger than what is around it leaves is drawn past that, and pressed there too.
    #[test]
    fn what_is_required_larger_than_its_place_is_pressed_where_it_stands() {
        let heard = TestProbe::new(Vec::new());
        let mut ui = UiTest::new()
            .viewport(100, 60)
            .content(|| larger_than_its_place(heard.clone()));
        ui.frames(2);
        // The place is from 20 to 30, and what is in it from 15 to 35.
        for x in [17.0, 25.0, 33.0, 38.0, 12.0] {
            ui.click_at(compost_ui::PxPosition::from_f32_xy(x, 25.0));
            ui.frames(1);
        }
        assert_eq!(heard.get(), ["inner", "inner", "inner", "around", "around"]);
    }

    /// Compose's popup stands by its parent as the parent's children see it.
    #[test]
    fn a_popup_stands_by_its_anchor_within_the_padding() {
        use compost_ui::popup::{PopupPositionInput, PopupPositionPolicy, popup};

        #[derive(Clone, Copy, PartialEq)]
        struct Below;

        impl PopupPositionPolicy for Below {
            fn position(&self, input: &PopupPositionInput) -> compost_ui::PxPosition {
                let anchor = input.anchor.window_bounds();
                compost_ui::PxPosition::from_f32_xy(anchor.x, anchor.y + anchor.height)
            }
        }

        let shown = TestProbe::new(FloatRect::ZERO);
        let seen = shown.clone();
        let mut ui = UiTest::new().viewport(200, 100).content(move || {
            let seen = seen.clone();
            boxed()
                .modifier(
                    Modifier::new()
                        .padding_all(Dp(20.0))
                        .size(Dp(50.0), Dp(10.0)),
                )
                .children(move || {
                    let seen = seen.clone();
                    popup(Below).child(move || {
                        let seen = seen.clone();
                        boxed().modifier(
                            Modifier::new()
                                .size(Dp(30.0), Dp(30.0))
                                .on_layout_coordinates(move |here: LayoutCoordinates| {
                                    seen.set(here.window_bounds());
                                }),
                        );
                    });
                });
        });
        ui.frames(2);
        let shown = shown.get();
        assert_eq!([shown.x, shown.y], [20.0, 30.0]);
    }
}
