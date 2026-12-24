//! Shared measurement and placement for rows and columns.

use compost_foundation::modifier::{AlignmentParentData, WeightParentData};
use compost_ui::{
    AxisConstraint, ComputedData, Constraint, Dp, LayoutPolicy, LayoutResult, MeasurementError, Px,
    PxPosition,
    layout::{LayoutPlacementTarget, MeasureScope, PlacementResult, PlacementScope},
};
use smallvec::{SmallVec, smallvec};

use crate::alignment::{CrossAxisAlignment, MainAxisAlignment};

pub(crate) fn cross_axis_child_constraint(
    container_cross: AxisConstraint,
    alignment: CrossAxisAlignment,
) -> AxisConstraint {
    match alignment {
        CrossAxisAlignment::Stretch => container_cross,
        _ => container_cross.without_min(),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FlexAxis {
    Horizontal,
    Vertical,
}

impl FlexAxis {
    fn dimensions<T>(self, main: T, cross: T) -> (T, T) {
        match self {
            Self::Horizontal => (main, cross),
            Self::Vertical => (cross, main),
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct FlexLayout {
    pub axis: FlexAxis,
    pub main_axis_alignment: MainAxisAlignment,
    pub cross_axis_alignment: CrossAxisAlignment,
    pub item_spacing: Dp,
}

impl LayoutPolicy for FlexLayout {
    fn measure_eq(&self, other: &Self) -> bool {
        self.axis == other.axis
            && self.item_spacing == other.item_spacing
            && (self.cross_axis_alignment == CrossAxisAlignment::Stretch)
                == (other.cross_axis_alignment == CrossAxisAlignment::Stretch)
    }

    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        if self.axis == FlexAxis::Horizontal && input.is_min_intrinsic_height() {
            return self.measure_min_intrinsic_row_height(input);
        }
        if self.axis == FlexAxis::Horizontal
            && (input.is_max_intrinsic_width() || input.is_min_intrinsic_width())
            && input.parent_constraint().width().max.is_none()
        {
            return self.measure_intrinsic_row_width(input);
        }
        let children = input.children();
        let parent = input.parent_constraint();
        let (main, cross) = self.axis.dimensions(parent.width(), parent.height());
        let cross_constraint = |child: &compost_ui::layout::LayoutChild,
                                scope: &MeasureScope<'_>| {
            if self.cross_axis_alignment == CrossAxisAlignment::Stretch
                && child.parent_data::<AlignmentParentData>(scope).is_some()
            {
                cross.without_min()
            } else {
                cross_axis_child_constraint(cross, self.cross_axis_alignment)
            }
        };
        let spacing = self.item_spacing.to_px();
        let mut sizes: SmallVec<[ComputedData; 8]> = smallvec![ComputedData::ZERO; children.len()];
        let mut weighted: SmallVec<[(usize, WeightParentData); 8]> = SmallVec::new();
        let mut fixed_space = Px::ZERO;
        let mut last_spacing = Px::ZERO;
        let mut cross_size = Px::ZERO;
        let mut total_weight = 0.0;

        for (index, child) in children.iter().enumerate() {
            if let Some(weight) = child
                .parent_data::<WeightParentData>(input)
                .filter(|data| data.weight > 0.0)
            {
                weighted.push((index, weight));
                total_weight += weight.weight;
                continue;
            }
            let remaining = main
                .max
                .map(|max| max.saturating_sub(fixed_space).max(Px::ZERO));
            let (width, height) = self.axis.dimensions(
                AxisConstraint::new(Px::ZERO, remaining),
                cross_constraint(child, input),
            );
            let size = child
                .measure(input, &Constraint::new(width, height))?
                .size();
            sizes[index] = size;
            let (child_main, child_cross) = self.axis.dimensions(size.width, size.height);
            last_spacing = remaining.map_or(spacing, |remaining| {
                spacing.min((remaining - child_main).max(Px::ZERO))
            });
            fixed_space = fixed_space
                .saturating_add(child_main)
                .saturating_add(last_spacing);
            cross_size = cross_size.max(child_cross);
        }

        let mut weighted_space = Px::ZERO;
        if weighted.is_empty() {
            fixed_space = fixed_space.saturating_sub(last_spacing);
        } else {
            let target = main.max.unwrap_or(main.min);
            let weighted_spacing = px_mul(spacing, weighted.len() - 1);
            let remaining = target
                .saturating_sub(fixed_space)
                .saturating_sub(weighted_spacing)
                .max(Px::ZERO);
            let unit = remaining.to_f32() / total_weight;
            let share = |weight: f32| Px((unit * weight + 0.5).floor() as i32);
            let mut remainder = weighted
                .iter()
                .fold(i64::from(remaining.0), |remainder, (_, data)| {
                    remainder - i64::from(share(data.weight).0)
                });
            for (index, data) in weighted {
                let correction = remainder.signum();
                remainder -= correction;
                let allocation = share(data.weight)
                    .saturating_add(Px(correction as i32))
                    .max(Px::ZERO);
                let child_main_constraint = if data.fill {
                    AxisConstraint::exact(allocation)
                } else {
                    AxisConstraint::at_most(allocation)
                };
                let (width, height) = self.axis.dimensions(
                    child_main_constraint,
                    cross_constraint(&children[index], input),
                );
                let size = children[index]
                    .measure(input, &Constraint::new(width, height))?
                    .size();
                sizes[index] = size;
                let (child_main, child_cross) = self.axis.dimensions(size.width, size.height);
                weighted_space = weighted_space.saturating_add(child_main);
                cross_size = cross_size.max(child_cross);
            }
            weighted_space = weighted_space
                .saturating_add(weighted_spacing)
                .max(Px::ZERO)
                .min(
                    main.max
                        .unwrap_or(Px::MAX)
                        .saturating_sub(fixed_space)
                        .max(Px::ZERO),
                );
        }

        let (width, height) = self.axis.dimensions(
            main.clamp(fixed_space.saturating_add(weighted_space)),
            cross.clamp(cross_size),
        );
        Ok(
            self.place_children(&children, &sizes, ComputedData { width, height }, |child| {
                child.parent_data::<AlignmentParentData>(input)
            }),
        )
    }

    fn place(
        &self,
        scope: &PlacementScope<'_>,
        _inner: &PlacementResult,
    ) -> Option<PlacementResult> {
        let children = scope.children();
        let sizes: SmallVec<[ComputedData; 8]> =
            children.iter().map(|child| child.size()).collect();
        Some(
            self.place_children(&children, &sizes, scope.size(), |child| {
                child.parent_data::<AlignmentParentData>()
            })
            .into_placement_result(),
        )
    }
}

impl FlexLayout {
    fn measure_intrinsic_row_width(
        &self,
        input: &mut MeasureScope<'_>,
    ) -> Result<LayoutResult, MeasurementError> {
        let children = input.children();
        let width = input.parent_constraint().width();
        let height = input.parent_constraint().height();
        let mut occupied = px_mul(self.item_spacing.to_px(), children.len().saturating_sub(1));
        let mut tallest = Px::ZERO;
        let mut total_weight = 0.0;
        let mut natural_unit = 0.0_f32;
        let constraint = Constraint::new(AxisConstraint::NONE, height.without_min());
        for child in children {
            let size = child.probe(input, &constraint)?.size();
            tallest = tallest.max(size.height);
            match child.parent_data::<WeightParentData>(input) {
                Some(data) if data.weight > 0.0 => {
                    total_weight += data.weight;
                    natural_unit = natural_unit.max(size.width.to_f32() / data.weight);
                }
                _ => occupied = occupied.saturating_add(size.width),
            }
        }
        occupied = occupied.saturating_add(Px((natural_unit * total_weight).round() as i32));
        Ok(LayoutResult::new(ComputedData {
            width: width.clamp(occupied),
            height: height.clamp(tallest),
        }))
    }

    fn measure_min_intrinsic_row_height(
        &self,
        input: &mut MeasureScope<'_>,
    ) -> Result<LayoutResult, MeasurementError> {
        let children = input.children();
        let width = input.parent_constraint().width();
        let height = input.parent_constraint().height();
        let spacing = px_mul(self.item_spacing.to_px(), children.len().saturating_sub(1));
        let mut occupied = width.max.map_or(spacing, |max| spacing.min(max));
        let mut minimum_height = Px::ZERO;
        let mut weighted = SmallVec::<[(_, f32); 8]>::new();
        let mut total_weight = 0.0;
        for child in children {
            if let Some(data) = child
                .parent_data::<WeightParentData>(input)
                .filter(|data| data.weight > 0.0)
            {
                total_weight += data.weight;
                weighted.push((child, data.weight));
            } else {
                let natural_width = child.probe(input, &Constraint::NONE)?.width;
                let available = width.max.map_or(natural_width, |max| {
                    natural_width.min(max.saturating_sub(occupied).max(Px::ZERO))
                });
                occupied = occupied.saturating_add(available);
                let constraint =
                    Constraint::new(AxisConstraint::at_most(available), AxisConstraint::NONE);
                minimum_height = minimum_height.max(child.probe(input, &constraint)?.height);
            }
        }
        if total_weight > 0.0 {
            let unit = width.max.map(|max| {
                (max.saturating_sub(occupied).max(Px::ZERO).to_f32() / total_weight).round()
            });
            let mut natural_unit = 0.0_f32;
            for (child, weight) in weighted {
                let available = unit.map(|unit| Px((unit * weight).round() as i32));
                let constraint = Constraint::new(
                    AxisConstraint::new(Px::ZERO, available),
                    AxisConstraint::NONE,
                );
                let measured = child.probe(input, &constraint)?;
                minimum_height = minimum_height.max(measured.height);
                natural_unit = natural_unit.max(measured.width.to_f32() / weight);
            }
            let weighted_width = match width.max {
                Some(max) => max.saturating_sub(occupied),
                None => Px((natural_unit * total_weight).round() as i32),
            };
            occupied = occupied.saturating_add(weighted_width);
        }
        Ok(LayoutResult::new(ComputedData {
            width: width.clamp(occupied),
            height: height.clamp(minimum_height),
        }))
    }

    fn place_children<T: LayoutPlacementTarget>(
        &self,
        children: &[T],
        sizes: &[ComputedData],
        size: ComputedData,
        alignment: impl Fn(&T) -> Option<AlignmentParentData>,
    ) -> LayoutResult {
        let (main, cross) = self.axis.dimensions(size.width, size.height);
        let spacing = self.item_spacing.to_px();
        let content = sizes.iter().fold(Px::ZERO, |total, size| {
            total.saturating_add(self.axis.dimensions(size.width, size.height).0)
        });
        let (mut current, extra_spacing) = main_axis_offsets(
            main,
            content.saturating_add(px_mul(spacing, sizes.len().saturating_sub(1))),
            self.main_axis_alignment,
            sizes.len(),
        );
        let mut result = LayoutResult::new(size);
        for (child, size) in children.iter().zip(sizes) {
            let (child_main, child_cross) = self.axis.dimensions(size.width, size.height);
            let cross_offset = alignment(child).map_or_else(
                || cross_axis_offset(child_cross, cross, self.cross_axis_alignment),
                |data| {
                    let (width, height) = self.axis.dimensions(main, cross);
                    let (x, y) = crate::boxed::compute_child_offset(
                        data.alignment,
                        width,
                        height,
                        size.width,
                        size.height,
                    );
                    self.axis.dimensions(x, y).1
                },
            );
            if spacing != Px::ZERO {
                current = current.min((main - child_main).to_f32());
            }
            let (x, y) = self
                .axis
                .dimensions((current + 0.5).floor(), (cross_offset + 0.5).floor());
            result.place_child(*child, PxPosition::from_f32_xy(x, y));
            current += child_main.to_f32() + spacing.to_f32() + extra_spacing;
        }
        result
    }
}

pub(crate) fn main_axis_offsets(
    container: Px,
    children_total: Px,
    alignment: MainAxisAlignment,
    child_count: usize,
) -> (f32, f32) {
    let available_space = container
        .saturating_sub(children_total)
        .max(Px::ZERO)
        .to_f32();
    if child_count == 1 && alignment == MainAxisAlignment::SpaceBetween {
        (0.0, 0.0)
    } else {
        alignment_offsets(available_space, child_count, alignment)
    }
}

pub(crate) fn cross_axis_offset(
    child_cross: Px,
    container_cross: Px,
    alignment: CrossAxisAlignment,
) -> f32 {
    match alignment {
        CrossAxisAlignment::Start | CrossAxisAlignment::Stretch => 0.0,
        CrossAxisAlignment::Center => (container_cross.0 - child_cross.0).max(0) as f32 / 2.0,
        CrossAxisAlignment::End => (container_cross.0 - child_cross.0).max(0) as f32,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod drawing_tests;

pub(crate) fn px_mul(px: Px, times: usize) -> Px {
    if times == 0 {
        return Px::ZERO;
    }
    px_from_i64(px.0 as i64 * times as i64)
}

pub(crate) fn px_from_i64(value: i64) -> Px {
    if value > i64::from(i32::MAX) {
        Px(i32::MAX)
    } else if value < i64::from(i32::MIN) {
        Px(i32::MIN)
    } else {
        Px(value as i32)
    }
}

pub(crate) fn alignment_offsets(
    available_space: f32,
    count: usize,
    alignment: MainAxisAlignment,
) -> (f32, f32) {
    match alignment {
        MainAxisAlignment::Start => (0.0, 0.0),
        MainAxisAlignment::Center => (available_space / 2.0, 0.0),
        MainAxisAlignment::End => (available_space, 0.0),
        MainAxisAlignment::SpaceEvenly => {
            if count > 0 {
                let s = available_space / (count as f32 + 1.0);
                (s, s)
            } else {
                (0.0, 0.0)
            }
        }
        MainAxisAlignment::SpaceBetween => {
            if count > 1 {
                (0.0, available_space / (count as f32 - 1.0))
            } else if count == 1 {
                (available_space / 2.0, 0.0)
            } else {
                (0.0, 0.0)
            }
        }
        MainAxisAlignment::SpaceAround => {
            if count > 0 {
                let s = available_space / (count as f32);
                (s / 2.0, s)
            } else {
                (0.0, 0.0)
            }
        }
    }
}
