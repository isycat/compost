//! A vertical layout component.
//!
//! ## Usage
//!
//! Use to stack children vertically.
use compost_ui::{Dp, Modifier, RenderSlot, compost};

use crate::{
    alignment::{CrossAxisAlignment, MainAxisAlignment},
    layout_flex::{FlexAxis, FlexLayout},
};

/// # column
///
/// A layout component that arranges its children in a vertical column.
///
/// ## Usage
///
/// Stack components vertically, with options for alignment and flexible
/// spacing.
///
/// ## Parameters
///
/// - `modifier` — modifier chain applied to the column container.
/// - `main_axis_alignment` — alignment along the vertical axis.
/// - `cross_axis_alignment` — alignment along the horizontal axis.
/// - `item_spacing` — fixed space between adjacent children.
/// - `children` — child slot rendered inside the column.
///
/// ## Examples
///
/// ```
/// use compost_components::{column::column, spacer::spacer, md3::text::text};
/// use compost_foundation::modifier::ModifierExt as _;
/// use compost_ui::Modifier;
///
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// column().children(|| {
///     text("First item");
///     spacer().modifier(Modifier::new().weight(1.0));
///     text("Last item");
/// });
/// # }
/// ```
#[compost]
pub fn column(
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
        axis: FlexAxis::Vertical,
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

    use super::column;

    #[derive(Clone, PartialEq)]
    struct FixedTestLayout {
        width: i32,
        height: i32,
    }

    #[derive(Clone, PartialEq)]
    struct FillHeightTestLayout {
        width: i32,
    }

    impl compost_ui::LayoutPolicy for FixedTestLayout {
        fn measure(&self, _input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
            Ok(LayoutResult::new(ComputedData {
                width: Px::new(self.width),
                height: Px::new(self.height),
            }))
        }
    }

    impl compost_ui::LayoutPolicy for FillHeightTestLayout {
        fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
            let height = input
                .parent_constraint()
                .height()
                .resolve_max()
                .expect("FillHeightTestLayout requires a bounded height constraint");

            Ok(LayoutResult::new(ComputedData {
                width: Px::new(self.width),
                height,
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
    fn fill_height_test_box(tag: Option<String>, width: Option<i32>) {
        let tag = tag.unwrap_or_default();
        let width = width.unwrap_or_default();

        compost_ui::layout::layout(FillHeightTestLayout { width })
            .draw(NoopDrawModifier)
            .modifier(Modifier::new().semantics(SemanticsArgs {
                test_tag: Some(tag),
                ..SemanticsArgs::clear()
            }));
    }

    #[compost]
    fn column_layout_case() {
        column()
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(Px::new(100))),
                Some(AxisConstraint::exact(Px::new(60))),
            ))
            .main_axis_alignment(MainAxisAlignment::Start)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(|| {
                column_first_box();
                column_second_box();
            });
    }

    #[compost]
    fn column_first_box() {
        fixed_test_box()
            .tag("column_first".to_string())
            .width(20)
            .height(10);
    }

    #[compost]
    fn column_second_box() {
        fixed_test_box()
            .tag("column_second".to_string())
            .width(40)
            .height(15);
    }

    #[compost]
    fn column_weighted_case() {
        column()
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(Px::new(60))),
                Some(AxisConstraint::exact(Px::new(90))),
            ))
            .main_axis_alignment(MainAxisAlignment::Start)
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .children(|| {
                fixed_test_box()
                    .tag("column_weighted_fixed".to_string())
                    .width(20)
                    .height(10);
                layout(compost_ui::layout::Stack)
                    .modifier(Modifier::new().weight(1.0))
                    .child(|| {
                        fill_height_test_box()
                            .tag("column_weighted_fill".to_string())
                            .width(15);
                    });
            });
    }

    #[test]
    fn column_centers_children_on_cross_axis() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(120, 80)
            .content(column_layout_case)
            .frame();
        layout.node("column_first").rect(40, 0, 20, 10);
        layout.node("column_second").rect(30, 10, 40, 15);
    }

    #[test]
    fn column_allocates_remaining_height_to_weighted_child() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(100, 100)
            .content(column_weighted_case)
            .frame();
        layout.node("column_weighted_fixed").rect(0, 0, 20, 10);
        layout.node("column_weighted_fill").rect(0, 10, 15, 80);
    }

    #[test]
    fn fill_max_height_uses_the_space_below_fixed_children() {
        let layout = compost_ui::testing::UiTest::new()
            .viewport(100, 94)
            .content(|| {
                column()
                    .modifier(Modifier::new().fill_max_size())
                    .item_spacing(Dp(4.0))
                    .children(|| {
                        sized_test_box()
                            .tag("header".into())
                            .width(Dp(30.0))
                            .height(Dp(16.0));
                        fill_height_test_box().tag("viewport".into()).width(30);
                    });
            })
            .frame();
        layout.node("header").rect(0, 0, 30, 16);
        layout.node("viewport").rect(0, 20, 30, 74);
    }

    #[compost]
    fn sized_test_box(tag: Option<String>, width: Option<Dp>, height: Option<Dp>) {
        let tag = tag.unwrap_or_default();
        let width = width.unwrap_or(Dp(0.0));
        let height = height.unwrap_or(Dp(0.0));

        layout(compost_ui::layout::Stack)
            .draw(NoopDrawModifier)
            .modifier(
                Modifier::new()
                    .size(width, height)
                    .semantics(SemanticsArgs {
                        test_tag: Some(tag),
                        ..SemanticsArgs::clear()
                    }),
            );
    }

    #[compost]
    fn column_center_sized_case() {
        column()
            .modifier(Modifier::new().fill_max_width())
            .main_axis_alignment(MainAxisAlignment::Start)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .children(|| {
                sized_test_box()
                    .tag("column_center_sized".to_string())
                    .width(Dp(32.0))
                    .height(Dp(4.0));
            });
    }

    #[compost]
    fn column_stretch_sized_case() {
        column()
            .modifier(Modifier::new().fill_max_width())
            .main_axis_alignment(MainAxisAlignment::Start)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .children(|| {
                sized_test_box()
                    .tag("column_stretch_sized".to_string())
                    .width(Dp(32.0))
                    .height(Dp(4.0));
            });
    }

    #[test]
    fn column_measures_center_aligned_sized_child_intrinsically() {
        compost_ui::testing::UiTest::new()
            .viewport(100, 60)
            .content(column_center_sized_case)
            .frame()
            .node("column_center_sized")
            .rect(34, 0, 32, 4);
    }

    #[test]
    fn column_stretches_sized_child_to_container_width() {
        compost_ui::testing::UiTest::new()
            .viewport(100, 60)
            .content(column_stretch_sized_case)
            .frame()
            .node("column_stretch_sized")
            .rect(0, 0, 100, 4);
    }
}
