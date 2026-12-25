//! Layout modifiers for sizing, padding, and constraints.
//!
//! ## Usage
//!
//! Apply padding, sizing, or minimum touch target adjustments to component
//! subtrees.

use std::any::TypeId;

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, Dp, LayoutModifier, LayoutModifierChild,
    LayoutModifierInput, LayoutResult, MeasurementError, ParentDataMap, ParentDataModifierNode,
    PlacementModifierNode, Px, PxPosition,
};

use crate::alignment::Alignment;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct MinIntrinsicHeightModifierNode;

impl LayoutModifier for MinIntrinsicHeightModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent = input.layout_input.parent_constraint();
        let height = parent
            .height()
            .clamp(child.min_intrinsic_height(parent.width().max)?);
        let size = child.measure(&Constraint::new(parent.width(), height))?;
        child.place(PxPosition::ZERO);
        Ok(LayoutResult::new(size))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct MaxIntrinsicWidthModifierNode;

impl LayoutModifier for MaxIntrinsicWidthModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent = input.layout_input.parent_constraint();
        let width = parent
            .width()
            .clamp(child.max_intrinsic_width(parent.height().max)?);
        let size = child.measure(&Constraint::new(
            AxisConstraint::exact(width),
            parent.height(),
        ))?;
        child.place(PxPosition::ZERO);
        Ok(LayoutResult::new(size))
    }
}

/// Controls whether minimum interactive size wrappers are enforced.
#[derive(Clone, PartialEq, Copy, Debug)]
pub struct MinimumInteractiveComponentEnforcement {
    /// When true, `minimum_interactive_component_size` expands to the minimum
    /// size.
    pub enabled: bool,
}

impl Default for MinimumInteractiveComponentEnforcement {
    fn default() -> Self {
        Self { enabled: true }
    }
}

pub use compost_ui::Insets as Padding;

fn resolve_axis_constraint(
    parent: AxisConstraint,
    override_axis: Option<AxisConstraint>,
    fill_parent_max: Option<f32>,
    enforce_incoming: bool,
) -> AxisConstraint {
    if let Some(fraction) = fill_parent_max {
        return parent.max.map_or(parent, |max| {
            let width = if fraction == 1.0 {
                max
            } else {
                Px((max.0 as f32 * fraction).round() as i32)
            };
            AxisConstraint::exact(parent.clamp(width))
        });
    }

    match override_axis {
        None => parent,
        Some(axis) if enforce_incoming => constrain_axis_to_parent(axis, parent),
        Some(axis) => axis.intersect(AxisConstraint::new(axis.min, parent.max)),
    }
}

fn constrain_axis_to_parent(axis: AxisConstraint, parent: AxisConstraint) -> AxisConstraint {
    AxisConstraint::new(
        parent.clamp(axis.min),
        axis.max.map(|max| parent.clamp(max)).or(parent.max),
    )
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct PaddingModifierNode {
    pub padding: Padding,
}

impl LayoutModifier for PaddingModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let left_px: Px = self.padding.left.into();
        let top_px: Px = self.padding.top.into();
        let right_px: Px = self.padding.right.into();
        let bottom_px: Px = self.padding.bottom.into();

        let parent_constraint = input.layout_input.parent_constraint();
        let constraint = Constraint::new(
            parent_constraint.width() - (left_px + right_px),
            parent_constraint.height() - (top_px + bottom_px),
        );
        let child_size = child.measure(&constraint)?;
        child.place(PxPosition::new(left_px, top_px));
        Ok(LayoutResult::new(ComputedData {
            width: child_size.width + left_px + right_px,
            height: child_size.height + top_px + bottom_px,
        }))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct OffsetModifierNode {
    pub x: Dp,
    pub y: Dp,
}

impl PlacementModifierNode for OffsetModifierNode {
    fn transform_position(&self, position: PxPosition) -> PxPosition {
        position.offset(self.x.into(), self.y.into())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct WrapContentHeightModifierNode {
    pub alignment: Alignment,
    pub unbounded: bool,
}

impl LayoutModifier for WrapContentHeightModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent = input.layout_input.parent_constraint();
        let height = parent.height();
        let child_height =
            AxisConstraint::new(Px::ZERO, if self.unbounded { None } else { height.max });
        let size = child.measure(&Constraint::new(parent.width(), child_height))?;
        let available = height.clamp(size.height);
        let extra = (available - size.height).0;
        let y = match self.alignment {
            Alignment::TopStart | Alignment::TopCenter | Alignment::TopEnd => 0,
            Alignment::CenterStart | Alignment::Center | Alignment::CenterEnd => {
                extra.div_euclid(2) + extra.rem_euclid(2)
            }
            Alignment::BottomStart | Alignment::BottomCenter | Alignment::BottomEnd => extra,
        };
        child.place(PxPosition::new(Px::ZERO, Px(y)));
        Ok(LayoutResult::new(ComputedData {
            width: size.width,
            height: available,
        }))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct AspectRatioModifierNode {
    pub ratio: f32,
}

impl AspectRatioModifierNode {
    fn constraints(self, width: AxisConstraint, height: AxisConstraint) -> Constraint {
        let by_width = |w: Px| (w, Px((w.0 as f32 / self.ratio).round() as i32));
        let by_height = |h: Px| (Px((h.0 as f32 * self.ratio).round() as i32), h);
        let candidates = [
            width.max.map(by_width),
            height.max.map(by_height),
            Some(by_width(width.min)),
            Some(by_height(height.min)),
        ];
        let mut positive = candidates
            .into_iter()
            .flatten()
            .filter(|&(w, h)| w > Px::ZERO && h > Px::ZERO);
        let size = positive
            .clone()
            .find(|&(w, h)| width.clamp(w) == w && height.clamp(h) == h)
            .or_else(|| positive.next());
        match size {
            Some((w, h)) => Constraint::new(w, h),
            None => Constraint::new(width, height),
        }
    }
}

impl LayoutModifier for AspectRatioModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent = input.layout_input.parent_constraint();
        let size = child.measure(&self.constraints(parent.width(), parent.height()))?;
        child.place(PxPosition::ZERO);
        Ok(LayoutResult::new(size))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ConstraintModifierNode {
    pub width_override: Option<AxisConstraint>,
    pub height_override: Option<AxisConstraint>,
    pub fill_width: Option<f32>,
    pub fill_height: Option<f32>,
    pub enforce_incoming: bool,
}

impl LayoutModifier for ConstraintModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent_width = input.layout_input.parent_constraint().width();
        let parent_height = input.layout_input.parent_constraint().height();
        let constraint = Constraint::new(
            resolve_axis_constraint(
                parent_width,
                self.width_override,
                self.fill_width,
                self.enforce_incoming,
            ),
            resolve_axis_constraint(
                parent_height,
                self.height_override,
                self.fill_height,
                self.enforce_incoming,
            ),
        );
        let actual = child.measure(&constraint)?;
        let mut size = actual;
        if self.width_override.is_some() || self.fill_width.is_some() {
            size.width = constraint.width.clamp(actual.width);
        }
        if self.height_override.is_some() || self.fill_height.is_some() {
            size.height = constraint.height.clamp(actual.height);
        }
        child.place(PxPosition::new(
            (size.width - actual.width) / 2,
            (size.height - actual.height) / 2,
        ));
        Ok(LayoutResult::new(size))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct RequiredSizeModifierNode {
    pub width: Option<AxisConstraint>,
    pub height: Option<AxisConstraint>,
}

impl LayoutModifier for RequiredSizeModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        // Required size bypasses the incoming bounds: the declared size is
        // measured as-is, unlike `size` which clamps into the parent interval.
        let parent = input.layout_input.parent_constraint();
        let constraint = Constraint::new(
            self.width.unwrap_or_else(|| parent.width()),
            self.height.unwrap_or_else(|| parent.height()),
        );
        let child_size = child.measure(&constraint)?;
        child.place(PxPosition::ZERO);
        Ok(LayoutResult::new(child_size))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct DefaultMinSizeModifierNode {
    pub min_width: Dp,
    pub min_height: Dp,
}

impl LayoutModifier for DefaultMinSizeModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent = input.layout_input.parent_constraint();
        let width = default_min_axis(parent.width(), self.min_width);
        let height = default_min_axis(parent.height(), self.min_height);
        let child_size = child.measure(&Constraint::new(width, height))?;
        child.place(PxPosition::ZERO);
        Ok(LayoutResult::new(child_size))
    }
}

/// Applies a default minimum only when the incoming axis leaves the minimum
/// open, so an explicit size declared further out always wins.
fn default_min_axis(parent: AxisConstraint, default_min: Dp) -> AxisConstraint {
    if parent.min != Px::ZERO {
        return parent;
    }

    let default_min: Px = default_min.into();
    let min = parent.max.map_or(default_min, |max| default_min.min(max));
    AxisConstraint::new(min, parent.max)
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct MinimumInteractiveModifierNode;

impl LayoutModifier for MinimumInteractiveModifierNode {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        const MIN_SIZE: Dp = Dp(48.0);
        let parent_constraint = Constraint::new(
            input.layout_input.parent_constraint().width(),
            input.layout_input.parent_constraint().height(),
        );
        let child_size = child.measure(&parent_constraint)?;
        if input.layout_input.is_intrinsic() {
            child.place(PxPosition::ZERO);
            return Ok(LayoutResult::new(child_size));
        }
        let min_px: Px = MIN_SIZE.into();
        let width = child_size
            .width
            .max(min_px)
            .max(parent_constraint.width.min);
        let height = child_size
            .height
            .max(min_px)
            .max(parent_constraint.height.min);
        let center = |extra: Px| extra - extra / 2;
        let x = center(width - child_size.width);
        let y = center(height - child_size.height);
        child.place(PxPosition::new(x, y));
        Ok(LayoutResult::new(ComputedData { width, height }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// Parent data carrying relative layout weight for row and column containers.
pub struct WeightParentData {
    /// Relative weight used by weighted parent layouts.
    pub weight: f32,
    /// Whether the child must occupy its full share of the available space.
    pub fill: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// A child's requested alignment in its parent.
pub struct AlignmentParentData {
    /// Rows and columns use the component perpendicular to their main axis.
    pub alignment: Alignment,
}

/// The name a node has for the layout around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutId(pub std::sync::Arc<str>);

/// Requests the final dimensions of the enclosing box during child measurement.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MatchParentSize;

impl ParentDataModifierNode for MatchParentSize {
    fn single_value(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn equivalent(&self, other: &dyn ParentDataModifierNode) -> bool {
        (other as &dyn std::any::Any).is::<Self>()
    }

    fn apply_parent_data(&self, map: &mut ParentDataMap) {
        map.insert(TypeId::of::<Self>(), Box::new(*self));
    }
}

#[cfg(test)]
mod tests {
    use compost_ui::{AxisConstraint, Px};

    use super::{AspectRatioModifierNode, constrain_axis_to_parent, resolve_axis_constraint};

    #[test]
    fn fractional_fill_rounds_and_respects_parent_width() {
        let parent = AxisConstraint::new(Px(24), Some(Px(101)));
        assert_eq!(
            resolve_axis_constraint(parent, None, Some(0.5), false),
            AxisConstraint::exact(Px(51))
        );
        assert_eq!(
            resolve_axis_constraint(parent, None, Some(0.1), false),
            AxisConstraint::exact(Px(24))
        );
        let unbounded = AxisConstraint::new(Px(24), None);
        assert_eq!(
            resolve_axis_constraint(unbounded, None, Some(0.5), false),
            unbounded
        );
    }

    #[test]
    fn aspect_ratio_rounds_at_device_resolution_and_respects_the_limiting_axis() {
        let portrait = AspectRatioModifierNode {
            ratio: 235.0 / 272.0,
        };
        for (width, height) in [(96, 111), (144, 167)] {
            let result = portrait.constraints(Px(width).into(), AxisConstraint::NONE);
            assert_eq!(result, compost_ui::Constraint::new(Px(width), Px(height)));
        }
        let landscape = AspectRatioModifierNode { ratio: 2.0 };
        let size = landscape.constraints(
            AxisConstraint::at_most(Px(90)),
            AxisConstraint::at_most(Px(30)),
        );
        assert_eq!(size, compost_ui::Constraint::new(Px(60), Px(30)));
        assert_eq!(
            landscape.constraints(AxisConstraint::NONE, AxisConstraint::NONE),
            compost_ui::Constraint::NONE
        );
    }

    #[test]
    fn constrain_clamps_target_into_tight_parent() {
        let parent = AxisConstraint::exact(Px::new(100));

        assert_eq!(
            constrain_axis_to_parent(AxisConstraint::exact(Px::new(50)), parent),
            AxisConstraint::exact(Px::new(100))
        );
        assert_eq!(
            constrain_axis_to_parent(AxisConstraint::exact(Px::new(150)), parent),
            AxisConstraint::exact(Px::new(100))
        );
    }

    #[test]
    fn constrain_keeps_target_inside_loose_parent() {
        let parent = AxisConstraint::new(Px::ZERO, Some(Px::new(200)));

        assert_eq!(
            constrain_axis_to_parent(AxisConstraint::exact(Px::new(50)), parent),
            AxisConstraint::exact(Px::new(50))
        );
    }
}
