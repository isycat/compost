//! A horizontal layout component.
//!
//! ## Usage
//!
//! Use to stack children horizontally.
use compost_ui::{Dp, Modifier, RenderSlot, compost};

use crate::{
    alignment::{CrossAxisAlignment, MainAxisAlignment},
    layout_flex::{FlexAxis, FlexLayout},
};

/// # row
///
/// A layout component that arranges its children in a horizontal row.
///
/// ## Usage
///
/// Stack components horizontally, with options for alignment and flexible
/// spacing.
///
/// ## Parameters
///
/// - `modifier` — modifier chain applied to the row container.
/// - `main_axis_alignment` — alignment along the horizontal axis.
/// - `cross_axis_alignment` — alignment along the vertical axis.
/// - `item_spacing` — fixed space between adjacent children.
/// - `children` — child slot rendered inside the row.
///
/// ## Examples
///
/// ```
/// use compost_components::{row::row, spacer::spacer, md3::text::text};
/// use compost_foundation::modifier::ModifierExt as _;
/// use compost_ui::Modifier;
///
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// row().children(|| {
///     text("First");
///     spacer().modifier(Modifier::new().weight(1.0));
///     text("Last");
/// });
/// # }
/// ```
#[compost]
pub fn row(
    modifier: Option<Modifier>,
    main_axis_alignment: Option<MainAxisAlignment>,
    cross_axis_alignment: Option<CrossAxisAlignment>,
    item_spacing: Option<Dp>,
    children: Option<RenderSlot>,
) {
    let modifier = modifier.unwrap_or_default();
    let main_axis_alignment = main_axis_alignment.unwrap_or_default();
    let cross_axis_alignment = cross_axis_alignment.unwrap_or_default();
    compost_ui::layout::layout(FlexLayout {
        axis: FlexAxis::Horizontal,
        main_axis_alignment,
        cross_axis_alignment,
        item_spacing: item_spacing.unwrap_or(Dp::ZERO),
    })
    .modifier(modifier)
    .child(children.unwrap_or_else(RenderSlot::empty));
}

#[cfg(test)]
mod tests {
    use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
    use compost_ui::{
        AxisConstraint, ComputedData, Dp, LayoutResult, MeasurementError, Modifier,
        NoopDrawModifier, Px, compost,
        layout::{MeasureScope, layout},
    };

    use crate::alignment::{CrossAxisAlignment, MainAxisAlignment};

    use super::row;

    #[derive(Clone, PartialEq)]
    struct FixedTestLayout {
        width: i32,
        height: i32,
    }

    #[derive(Clone, PartialEq)]
    struct FillWidthTestLayout {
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

    impl compost_ui::LayoutPolicy for FillWidthTestLayout {
        fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
            let width = input
                .parent_constraint()
                .width()
                .resolve_max()
                .expect("FillWidthTestLayout requires a bounded width constraint");

            Ok(LayoutResult::new(ComputedData {
                width,
                height: Px::new(self.height),
            }))
        }
    }

    #[compost]
    fn fixed_test_box(tag: Option<String>, width: Option<i32>, height: Option<i32>) {
        let tag = tag.unwrap_or_default();
        let width = width.unwrap_or_default();
        let height = height.unwrap_or_default();

        compost_ui::layout::layout(FixedTestLayout { width, height })
            .draw(NoopDrawModifier)
            .modifier(Modifier::new().semantics(SemanticsArgs {
                test_tag: Some(tag),
                ..SemanticsArgs::clear()
            }));
    }

    #[compost]
    fn fill_width_test_box(tag: Option<String>, height: Option<i32>) {
        let tag = tag.unwrap_or_default();
        let height = height.unwrap_or_default();

        compost_ui::layout::layout(FillWidthTestLayout { height })
            .draw(NoopDrawModifier)
            .modifier(Modifier::new().semantics(SemanticsArgs {
                test_tag: Some(tag),
                ..SemanticsArgs::clear()
            }));
    }

    #[compost]
    fn row_layout_case() {
        row()
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(Px::new(100))),
                Some(AxisConstraint::exact(Px::new(30))),
            ))
            .main_axis_alignment(MainAxisAlignment::Start)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .children(|| {
                row_fixed_box();
                layout(compost_ui::layout::Stack)
                    .modifier(Modifier::new().weight(1.0))
                    .child(|| {
                        row_weighted_content_box();
                    });
            });
    }

    #[compost]
    fn row_fixed_box() {
        fixed_test_box()
            .tag("row_fixed".to_string())
            .width(20)
            .height(10);
    }

    #[compost]
    fn row_weighted_content_box() {
        fill_width_test_box()
            .tag("row_weighted_content".to_string())
            .height(10);
    }

    #[compost]
    fn row_alignment_case() {
        row()
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(Px::new(100))),
                Some(AxisConstraint::exact(Px::new(30))),
            ))
            .main_axis_alignment(MainAxisAlignment::Center)
            .cross_axis_alignment(CrossAxisAlignment::End)
            .children(|| {
                fixed_test_box()
                    .tag("row_center_first".to_string())
                    .width(20)
                    .height(10);
                fixed_test_box()
                    .tag("row_center_second".to_string())
                    .width(10)
                    .height(12);
            });
    }

    #[test]
    fn row_allocates_remaining_width_to_weighted_child() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(120, 60)
            .content(row_layout_case)
            .frame();
        layout.node("row_fixed").rect(0, 0, 20, 10);
        layout.node("row_weighted_content").rect(20, 0, 80, 10);
    }

    #[compost]
    fn weighted_test_box(tag: String, fill: bool) {
        layout(compost_ui::layout::Stack)
            .draw(NoopDrawModifier)
            .modifier(
                Modifier::new()
                    .weight_with_fill(1.0, fill)
                    .size(Dp(10.0), Dp(18.0))
                    .semantics(SemanticsArgs {
                        test_tag: Some(tag),
                        ..SemanticsArgs::clear()
                    }),
            );
    }

    #[test]
    fn row_distributes_rounded_weight_and_allows_natural_width() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(101, 28)
            .content(|| {
                row()
                    .modifier(Modifier::new().fill_max_width())
                    .children(|| {
                        weighted_test_box("first".to_string(), true);
                        weighted_test_box("second".to_string(), true);
                        weighted_test_box("third".to_string(), false);
                    });
            })
            .frame();
        layout.node("first").rect(0, 0, 33, 18);
        layout.node("second").rect(33, 0, 34, 18);
        layout.node("third").rect(67, 0, 10, 18);
    }

    #[test]
    fn row_honors_main_and_cross_axis_alignment() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(120, 60)
            .content(row_alignment_case)
            .frame();
        layout.node("row_center_first").rect(35, 20, 20, 10);
        layout.node("row_center_second").rect(55, 18, 10, 12);
    }

    #[compost]
    fn constrained_unweighted_case(weighted: bool) {
        row()
            .modifier(Modifier::new().constrain(Some(AxisConstraint::exact(Px(100))), None))
            .children(move || {
                fixed_test_box()
                    .tag("reserved".to_string())
                    .width(20)
                    .height(10);
                fill_width_test_box()
                    .tag("remaining".to_string())
                    .height(10);
                if weighted {
                    layout(compost_ui::layout::Stack)
                        .modifier(Modifier::new().weight(1.0))
                        .child(|| {
                            fill_width_test_box()
                                .tag("exhausted".to_string())
                                .height(10);
                        });
                } else {
                    fill_width_test_box()
                        .tag("exhausted".to_string())
                        .height(10);
                }
            });
    }

    #[test]
    fn unweighted_children_receive_only_the_remaining_row_width() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(120, 60)
            .content(|| constrained_unweighted_case(false))
            .frame();
        layout.node("reserved").rect(0, 0, 20, 10);
        layout.node("remaining").rect(20, 0, 80, 10);
        layout.node("exhausted").rect(100, 0, 0, 10);
    }

    #[test]
    fn unweighted_children_cannot_overallocate_before_weighted_children() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(120, 60)
            .content(|| constrained_unweighted_case(true))
            .frame();
        layout.node("reserved").rect(0, 0, 20, 10);
        layout.node("remaining").rect(20, 0, 80, 10);
        layout.node("exhausted").rect(100, 0, 0, 10);
    }

    #[compost]
    fn intrinsic_portrait_row(capped: bool) {
        let tag = |name: &str| SemanticsArgs {
            test_tag: Some(name.to_string()),
            ..SemanticsArgs::clear()
        };
        let modifier = Modifier::new().fill_max_width();
        let modifier = if capped {
            modifier.size_in(None, None, None, Some(Dp(32.0)))
        } else {
            modifier
        };
        row()
            .modifier(modifier.min_intrinsic_height().semantics(tag("card")))
            .children(move || {
                crate::boxed::boxed()
                    .modifier(
                        Modifier::new()
                            .fill_max_height()
                            .aspect_ratio(16.0 / 9.0)
                            .semantics(tag("portrait")),
                    )
                    .children(move || {
                        crate::spacer::spacer().modifier(
                            Modifier::new()
                                .size(Dp(250.0), Dp(250.0))
                                .match_parent_size()
                                .semantics(tag("art")),
                        );
                    });
                crate::spacer::spacer().modifier(Modifier::new().size(Dp(20.0), Dp(47.0)));
                crate::spacer::spacer().modifier(Modifier::new().weight(1.0));
            });
    }

    #[test]
    fn natural_width_gives_every_row_the_widest_ones_width() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(320, 180)
            .content(|| {
                crate::boxed::boxed().children(|| {
                    crate::column::column()
                        .modifier(
                            Modifier::new()
                                .max_intrinsic_width()
                                .semantics(SemanticsArgs {
                                    test_tag: Some("menu".into()),
                                    ..SemanticsArgs::clear()
                                }),
                        )
                        .children(|| {
                            for (label, key) in [(40.0, 10.0), (90.0, 20.0)] {
                                row().modifier(Modifier::new().fill_max_width()).children(
                                    move || {
                                        crate::spacer::spacer().modifier(
                                            Modifier::new().size(Dp(label), Dp(10.0)).weight(1.0),
                                        );
                                        crate::spacer::spacer().modifier(
                                            Modifier::new().size(Dp(key), Dp(10.0)).semantics(
                                                SemanticsArgs {
                                                    test_tag: Some(format!("key {key}")),
                                                    ..SemanticsArgs::clear()
                                                },
                                            ),
                                        );
                                    },
                                );
                            }
                        });
                });
            })
            .frame();
        layout.node("menu").rect(0, 0, 110, 20);
        layout.node("key 10").rect(100, 0, 10, 10);
        layout.node("key 20").rect(90, 10, 20, 10);
    }

    #[test]
    fn intrinsic_height_fits_content_and_fill_height_then_sizes_portrait() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(320, 180)
            .content(|| {
                crate::boxed::boxed().children(|| intrinsic_portrait_row(false));
            })
            .frame();
        layout.node("card").rect(0, 0, 320, 47);
        layout.node("portrait").rect(0, 0, 84, 47);
        layout.node("art").rect(0, 0, 84, 47);
    }

    #[test]
    fn intrinsic_height_respects_the_parent_height_limit() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(320, 180)
            .content(|| {
                crate::boxed::boxed().children(|| intrinsic_portrait_row(true));
            })
            .frame();
        layout.node("card").rect(0, 0, 320, 32);
        layout.node("portrait").rect(0, 0, 57, 32);
        layout.node("art").rect(0, 0, 57, 32);
    }
}
