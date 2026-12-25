//! An interactive slider component for selecting a value in a range.
//!
//! ## Usage
//!
//! Use to allow users to select a value from a continuous range.
use std::{cell::Cell, ops::RangeInclusive};

use compost_foundation::{
    modifier::{InteractionState, InteractionVisualState, ModifierExt as _},
    pointer_gestures::{DragGestureConfig, detect_drag_gestures},
};
use compost_ui::{
    AccessibilityActionHandler, AccessibilityNode, AxisConstraint, Callback, CallbackWith, Color,
    ComputedData, Constraint, CursorEventContent, DownRequirement, Dp, FocusProperties,
    FocusRequester, LayoutResult, MOUSE_POINTER_ID, MeasurementError, Modifier, PointerEventPass,
    PointerInput, PointerInputModifierNode, PressKeyEventType, Px, PxPosition, PxSize,
    SemanticsModifierNode, State,
    accessibility::AccessibilityPadding,
    accesskit::{Action, Role},
    compost,
    layout::{LayoutPlacementTarget, MeasureScope, PlacementResult, PlacementScope, Stack, layout},
    modifier::{CursorModifierExt as _, FocusModifierExt as _, ModifierCapabilityExt as _},
    remember, use_context,
};

use crate::{
    image_vector::TintMode,
    md3::{
        icon::icon,
        theme::{MaterialAlpha, MaterialColorScheme, MaterialTheme},
    },
    painter::Painter,
    res::I18N,
};

use axis::{SliderAxis, SliderMeasureScope};
use indicator::ValueIndicator;
use interaction::{
    RangeSliderHandleWidths, RangeSliderInteraction, SliderKeyboardModel,
    SliderKeyboardModifierNode, apply_range_slider_semantics, apply_slider_semantics,
    cursor_within_bounds, handle_range_slider_state, snap_fraction,
};
use layout::{
    CenteredSliderLayout, RangeSliderLayout, SliderLayout, fallback_component_width,
    range_slider_layout, resolve_component_width, slider_content_height,
    slider_layout_with_handle_width,
};
use render::{slider_handle, slider_tick, split_tracks, stop_indicator};

pub use indicator::SliderValueIndicatorVisibility;

mod axis;
mod indicator;
mod interaction;
mod layout;
#[cfg(test)]
mod orientation_tests;
mod render;

const ACCESSIBILITY_STEP: f32 = 0.05;
const MIN_TOUCH_TARGET: Dp = Dp(40.0);
const HANDLE_GAP: Dp = Dp(6.0);
const STOP_INDICATOR_DIAMETER: Dp = Dp(4.0);

fn pressed_thumb_width(diameter: Dp) -> Px {
    (diameter / 2.0_f64).to_px().max(Px(1))
}

/// The physical axis used by a slider.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderOrientation {
    /// Values increase from left to right unless the direction is reversed.
    #[default]
    Horizontal,
    /// Values increase from top to bottom unless the direction is reversed.
    Vertical,
}

/// A slider value in the configured range, supplied directly or observed from state.
#[derive(Clone, Copy, PartialEq)]
pub enum SliderValue {
    /// A value supplied when the component is composed.
    Fixed(f32),
    /// A value observed from state. Accept change requests by updating this state in `on_change`.
    Observed(State<f32>),
}

impl From<f32> for SliderValue {
    fn from(value: f32) -> Self {
        Self::Fixed(value)
    }
}

impl From<State<f32>> for SliderValue {
    fn from(value: State<f32>) -> Self {
        Self::Observed(value)
    }
}

fn default_value_label(value: f32) -> String {
    format!("{:.0}", (value * 100.0).round())
}

#[derive(Clone, Copy, PartialEq)]
struct SliderValueRange {
    start: f32,
    end: f32,
    explicit: bool,
}

impl Default for SliderValueRange {
    fn default() -> Self {
        Self {
            start: 0.0,
            end: 1.0,
            explicit: false,
        }
    }
}

impl SliderValueRange {
    fn new(range: Option<RangeInclusive<f32>>) -> Self {
        let Some(range) = range else {
            return Self::default();
        };
        let (start, end) = range.into_inner();
        assert!(
            start.is_finite() && end.is_finite() && start <= end,
            "slider value range must have finite, ordered endpoints"
        );
        Self {
            start,
            end,
            explicit: true,
        }
    }

    fn fraction(self, value: f32, steps: usize) -> f32 {
        if self.start == self.end {
            return 0.0;
        }
        let start = f64::from(self.start);
        let span = f64::from(self.end) - start;
        snap_fraction(((f64::from(value) - start) / span) as f32, steps)
    }

    fn value(self, fraction: f32) -> f32 {
        if fraction <= 0.0 {
            return self.start;
        }
        if fraction >= 1.0 {
            return self.end;
        }
        let start = f64::from(self.start);
        let span = f64::from(self.end) - start;
        (start + span * f64::from(fraction)) as f32
    }

    fn label(self, fraction: f32) -> String {
        if self.explicit {
            self.value(fraction).to_string()
        } else {
            default_value_label(fraction)
        }
    }

    fn is_change(self, current: f32, next: f32) -> bool {
        if self.explicit {
            self.value(current) != self.value(next)
        } else {
            (current - next).abs() > f32::EPSILON
        }
    }
}

fn tick_fractions(steps: usize) -> Vec<f32> {
    if steps == 0 {
        return Vec::new();
    }
    let denom = steps as f32 + 1.0;
    (0..=steps + 1).map(|i| i as f32 / denom).collect()
}

#[derive(Clone, PartialEq)]
struct RangeThumbAccessibility {
    axis: SliderAxis,
    key: &'static str,
    label: Option<String>,
    description: Option<String>,
    fallback_description: String,
    steps: usize,
    disabled: bool,
    value: f32,
    min: f32,
    max: f32,
    value_label: Option<String>,
    keyboard_model: SliderKeyboardModel,
    space_held: State<bool>,
    on_change: CallbackWith<f32>,
}

#[derive(Clone)]
struct RangeSliderThumbProps {
    thumb_layout: SliderLayout,
    handle_width: Px,
    colors: SliderColors,
    focus: FocusRequester,
    accessibility: RangeThumbAccessibility,
}

fn range_thumb_label(args: &RangeSliderConfig, start: bool) -> String {
    let override_label = if start {
        &args.start_accessibility_label
    } else {
        &args.end_accessibility_label
    };
    if let Some(label) = override_label {
        return label.clone();
    }
    let edge = I18N.text(if start { "md3-start" } else { "md3-end" });
    match &args.accessibility_label {
        Some(label) => I18N.format(
            "md3-range-labeled-thumb",
            [("label", label.as_str().into()), ("edge", edge.into())],
        ),
        None => I18N.format("md3-range-thumb", [("edge", edge.into())]),
    }
}

fn apply_range_thumb_semantics(
    accessibility: &mut AccessibilityNode,
    action_handler: &mut Option<AccessibilityActionHandler>,
    args: &RangeThumbAccessibility,
) {
    accessibility.role = Some(Role::Slider);
    accessibility.orientation = Some(args.axis.accessibility_orientation());
    accessibility.key = Some(args.key.to_string());
    accessibility.label = args.label.clone();
    accessibility.description = Some(
        args.description
            .as_ref()
            .map(|description| format!("{description} ({})", args.fallback_description))
            .unwrap_or_else(|| args.fallback_description.to_string()),
    );
    accessibility.numeric_value = Some(args.value as f64);
    accessibility.value = args.value_label.clone();
    accessibility.min_numeric_value = Some(args.min as f64);
    accessibility.max_numeric_value = Some(args.max as f64);
    accessibility.focusable = !args.disabled;
    accessibility.disabled = args.disabled;
    accessibility.actions.clear();

    if args.disabled {
        *action_handler = None;
        return;
    }

    accessibility.actions.push(Action::Increment);
    accessibility.actions.push(Action::Decrement);

    let delta = if args.steps == 0 {
        ACCESSIBILITY_STEP
    } else {
        1.0 / (args.steps as f32 + 1.0)
    };
    let value = args.value;
    let min = args.min;
    let max = args.max;
    let steps = args.steps;
    let on_change = args.on_change;
    *action_handler = Some(Box::new(move |action| {
        let next = match action {
            Action::Increment => value + delta,
            Action::Decrement => value - delta,
            _ => return,
        };
        let next = snap_fraction(next, steps).clamp(min, max);
        if (next - value).abs() > f32::EPSILON {
            on_change.call(next);
        }
    }));
}

#[compost]
fn range_slider_thumb(
    thumb_layout: Option<SliderLayout>,
    handle_width: Option<Px>,
    colors: Option<SliderColors>,
    focus: Option<FocusRequester>,
    accessibility: Option<RangeThumbAccessibility>,
    indicator: Option<ValueIndicator>,
) {
    let thumb_layout = thumb_layout.expect("range_slider_thumb requires thumb layout to be set");
    let handle_width = handle_width.unwrap_or(Px::ZERO);
    let colors = colors.expect("range_slider_thumb requires colors to be set");
    let focus = focus.expect("range_slider_thumb requires focus to be set");
    let accessibility = accessibility.expect("range_slider_thumb requires accessibility to be set");
    let modifier = apply_range_thumb_pointer_modifier(
        Modifier::new()
            .focus_requester(focus)
            .focus_target()
            .focus_properties(
                FocusProperties::new()
                    .can_focus(!accessibility.disabled)
                    .can_request_focus(!accessibility.disabled),
            ),
        accessibility,
    );

    layout(Stack).modifier(modifier).child(move || {
        slider_handle()
            .layout(thumb_layout)
            .width(handle_width)
            .colors(colors)
            .focused(focus.is_focus_visible())
            .indicator_optional(indicator.clone());
    });
}

#[derive(Clone)]
struct FocusTargetModifier {
    requester: FocusRequester,
    disabled: bool,
}

impl FocusTargetModifier {
    fn build(self) -> Modifier {
        Modifier::new()
            .focus_requester(self.requester)
            .focus_target()
            .focus_properties(
                FocusProperties::new()
                    .can_focus(!self.disabled)
                    .can_request_focus(!self.disabled),
            )
    }
}

struct RangeSliderThumbSemanticsModifierNode {
    accessibility: RangeThumbAccessibility,
}

impl SemanticsModifierNode for RangeSliderThumbSemanticsModifierNode {
    fn apply(
        &self,
        accessibility: &mut AccessibilityNode,
        action_handler: &mut Option<AccessibilityActionHandler>,
    ) {
        apply_range_thumb_semantics(accessibility, action_handler, &self.accessibility);
    }
}

fn apply_range_thumb_pointer_modifier(
    base: Modifier,
    accessibility: RangeThumbAccessibility,
) -> Modifier {
    base.push_keyboard_input(SliderKeyboardModifierNode {
        axis: accessibility.axis,
        model: accessibility.keyboard_model,
        steps: accessibility.steps,
        disabled: accessibility.disabled,
        space_held: accessibility.space_held,
        on_change: accessibility.on_change,
        on_change_finished: None,
        value_range: SliderValueRange::default(),
    })
    .push_semantics(RangeSliderThumbSemanticsModifierNode { accessibility })
}

#[derive(Clone)]
struct SliderPointerModifierNode {
    controller: State<SliderController>,
    args: State<SliderConfig>,
}

impl PointerInputModifierNode for SliderPointerModifierNode {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        let hovered = !self.args.with(|args| args.disabled)
            && cursor_within_bounds(input.cursor_position_rel, &input.computed_data);
        self.controller.with(|state| state.set_hovered(hovered));
    }
}

impl SliderPointerModifierNode {
    fn change_at(&self, position: f32, length: Px, dragging: bool) {
        let args = self.args.get();
        let thumb = if dragging
            || self
                .controller
                .with(|state| state.visual_state(&args).is_pressed())
        {
            pressed_thumb_width(args.thumb_diameter)
        } else {
            args.thumb_diameter.to_px()
        };
        let maximum = (length.to_f32() - thumb.to_f32() / 2.0).max(0.0);
        let minimum = (thumb.to_f32() / 2.0).min(maximum);
        let fraction = if maximum > minimum {
            snap_fraction((position - minimum) / (maximum - minimum), args.steps)
        } else {
            0.0
        };
        let value = args.value_range.value(fraction);
        let current = args.value_state.map_or_else(
            || args.value_range.value(args.current_value()),
            |value| value.get(),
        );
        if current != value {
            args.on_change.call(value);
        }
    }

    async fn detect(self, mut scope: compost_ui::PointerInputScope) {
        if self.args.with(|args| args.disabled) {
            return;
        }
        let axis = self.args.with(|args| args.axis);
        while let Some(mut down) = scope
            .await_first_down(
                PointerEventPass::Main,
                Some(PressKeyEventType::Left),
                DownRequirement::Unconsumed,
            )
            .await
        {
            let Some(position) = down.local_position else {
                continue;
            };
            let length = axis.main_length(ComputedData {
                width: down.size.width,
                height: down.size.height,
            });
            let press = axis.input_main(position, length);
            let slop = if down.change.pointer_id == MOUSE_POINTER_ID {
                Dp(0.125)
            } else {
                Dp(18.0)
            }
            .to_pixels_f32();
            self.controller.with(|state| state.focus.request_focus());
            down.change.consume();
            let mut gesture = SliderPointerGesture {
                slider: &self,
                drag_slop: None,
            };
            'gesture: loop {
                let event = scope.await_pointer_event(PointerEventPass::Main).await;
                if event.is_cancelled() {
                    return;
                }
                let length = axis.main_length(ComputedData {
                    width: event.size.width,
                    height: event.size.height,
                });
                for mut change in event.changes.iter().cloned() {
                    if change.pointer_id != down.change.pointer_id {
                        continue;
                    }
                    if change.is_consumed() {
                        break 'gesture;
                    }
                    match change.content {
                        CursorEventContent::Moved(position) => {
                            let local = event.local_to_window.inverse_point(position);
                            let main = axis.input_main(local, length);
                            let travel = main - press;
                            if let Some(slop) = gesture.drag_slop {
                                self.change_at(main - slop, length, true);
                            } else if travel.abs() >= slop {
                                let slop = slop.copysign(travel);
                                self.change_at(main - slop, length, false);
                                gesture.drag_slop = Some(slop);
                                self.controller
                                    .with(|state| state.set_pointer_dragging(true));
                            } else if !event.is_pointer_inside() {
                                break 'gesture;
                            } else {
                                continue;
                            }
                            change.consume();
                        }
                        CursorEventContent::Released(PressKeyEventType::Left) => {
                            if gesture.drag_slop.is_none() && event.is_pointer_inside() {
                                self.change_at(press, length, false);
                                gesture.finish();
                            }
                            change.consume();
                            break 'gesture;
                        }
                        CursorEventContent::Cancelled(PressKeyEventType::Left) => break 'gesture,
                        _ => {}
                    }
                }
            }
        }
    }
}

struct SliderPointerGesture<'a> {
    slider: &'a SliderPointerModifierNode,
    drag_slop: Option<f32>,
}

impl SliderPointerGesture<'_> {
    fn finish(&self) {
        if self.slider.args.is_alive()
            && let Some(finish) = self.slider.args.with(|args| args.on_change_finished)
        {
            finish.call();
        }
    }
}

impl Drop for SliderPointerGesture<'_> {
    fn drop(&mut self) {
        if self.drag_slop.is_some() {
            if self.slider.controller.is_alive() {
                self.slider
                    .controller
                    .with(|state| state.set_pointer_dragging(false));
            }
            self.finish();
        }
    }
}

struct SliderPointerBuild {
    controller: State<SliderController>,
    args: SliderConfig,
}

impl compost_ui::BuildModifierNode for SliderPointerBuild {
    fn materialize(&self, context: &mut compost_ui::ModifierBuildContext) -> Option<Modifier> {
        let args = context.state(|| self.args.clone());
        if args.with(|current| current != &self.args) {
            args.set(self.args.clone());
        }
        let node = SliderPointerModifierNode {
            controller: self.controller,
            args,
        };
        Some(
            Modifier::new()
                .push_pointer_input(node.clone())
                .pointer_input(
                    (self.controller, self.args.disabled, self.args.axis),
                    move |scope| node.clone().detect(scope),
                ),
        )
    }
}

struct SliderSemanticsModifierNode {
    args: SliderConfig,
    size: State<PxSize>,
}

impl SemanticsModifierNode for SliderSemanticsModifierNode {
    fn observes_state(&self) -> bool {
        true
    }

    fn apply(
        &self,
        accessibility: &mut AccessibilityNode,
        action_handler: &mut Option<AccessibilityActionHandler>,
    ) {
        apply_slider_semantics(
            accessibility,
            action_handler,
            &self.args,
            self.args.current_value(),
            &self.args.on_change,
        );
        let size = self.size.get();
        let cross = match self.args.axis.orientation {
            SliderOrientation::Horizontal => size.height,
            SliderOrientation::Vertical => size.width,
        };
        let excess = (cross - slider_content_height(self.args.size)).max(Px::ZERO);
        let start = excess / 2;
        let end = excess - start;
        let leading_and_trailing = Dp(10.0).to_px();
        accessibility.bounds_padding = Some(match self.args.axis.orientation {
            SliderOrientation::Horizontal => AccessibilityPadding {
                left: leading_and_trailing,
                top: -start,
                right: leading_and_trailing,
                bottom: -end,
            },
            SliderOrientation::Vertical => AccessibilityPadding {
                left: -start,
                top: leading_and_trailing,
                right: -end,
                bottom: leading_and_trailing,
            },
        });
    }
}

fn apply_slider_pointer_modifier(
    base: Modifier,
    controller: State<SliderController>,
    args: SliderConfig,
    keyboard_model: SliderKeyboardModel,
    space_held: State<bool>,
    size: State<PxSize>,
) -> Modifier {
    let modifier = if !args.disabled {
        base.hover_cursor_icon(compost_ui::winit::window::CursorIcon::Pointer)
    } else {
        base
    };
    // Its semantics stand out from the whole node, whatever `modifier` lays out within that.
    Modifier::new()
        .on_layout_size_changed(move |whole: PxSize| {
            size.set_if_changed(whole);
        })
        .then(modifier)
        .minimum_interactive_component_size()
        .push_keyboard_input(SliderKeyboardModifierNode {
            axis: args.axis,
            model: keyboard_model,
            steps: args.steps,
            disabled: args.disabled,
            space_held,
            on_change: args.on_change,
            on_change_finished: args.on_change_finished,
            value_range: args.value_range,
        })
        .push_semantics(SliderSemanticsModifierNode {
            args: args.clone(),
            size,
        })
        .push_build(SliderPointerBuild { controller, args })
}

#[derive(Clone)]
struct RangeSliderPointerModifierNode {
    state: State<RangeSliderInteraction>,
    args: State<RangeSliderConfig>,
}

impl PointerInputModifierNode for RangeSliderPointerModifierNode {
    fn on_pointer_input(&self, input: PointerInput<'_>) {
        self.apply(
            input.cursor_position_rel,
            input.computed_data,
            false,
            false,
            false,
        );
    }
}

impl RangeSliderPointerModifierNode {
    fn apply(
        &self,
        cursor: Option<PxPosition>,
        size: ComputedData,
        pressed: bool,
        dragged: bool,
        released: bool,
    ) {
        let args = self.args.get();
        let resolved_layout = range_slider_layout(&args, args.axis.main_length(size));
        let base_handle_width = args.thumb_diameter.to_px();
        let pressed_handle_width = pressed_thumb_width(args.thumb_diameter);
        let (start_interacting, end_interacting) = self.state.with(|state| {
            (
                state.is_dragging_start || state.focus_start.is_focused(),
                state.is_dragging_end || state.focus_end.is_focused(),
            )
        });
        let start_handle_width = if start_interacting {
            pressed_handle_width
        } else {
            base_handle_width
        };
        let end_handle_width = if end_interacting {
            pressed_handle_width
        } else {
            base_handle_width
        };
        handle_range_slider_state(
            cursor,
            size,
            &self.state,
            &args,
            &resolved_layout.base,
            RangeSliderHandleWidths {
                start: start_handle_width,
                end: end_handle_width,
            },
            pressed,
            dragged,
            released,
        );
    }

    async fn detect(self, mut scope: compost_ui::PointerInputScope) {
        if self.args.with(|args| args.disabled) {
            return;
        }
        detect_drag_gestures(
            &mut scope,
            DragGestureConfig {
                slop_px: 0.0,
                ..Default::default()
            },
            |down| {
                self.apply(
                    down.local_position,
                    ComputedData {
                        width: down.size.width,
                        height: down.size.height,
                    },
                    true,
                    false,
                    false,
                )
            },
            |event, _, _| {
                self.apply(
                    event.cursor_position,
                    ComputedData {
                        width: event.size.width,
                        height: event.size.height,
                    },
                    false,
                    true,
                    false,
                )
            },
            |event, _| {
                self.apply(
                    event.cursor_position,
                    ComputedData {
                        width: event.size.width,
                        height: event.size.height,
                    },
                    false,
                    false,
                    true,
                )
            },
            || {
                if self.state.is_alive() {
                    self.state.with_mut(|state| state.cancel_drag());
                }
            },
        )
        .await;
    }
}

struct RangeSliderPointerBuild {
    state: State<RangeSliderInteraction>,
    args: RangeSliderConfig,
}

impl compost_ui::BuildModifierNode for RangeSliderPointerBuild {
    fn materialize(&self, context: &mut compost_ui::ModifierBuildContext) -> Option<Modifier> {
        let args = context.state(|| self.args.clone());
        if args.with(|current| current != &self.args) {
            args.set(self.args.clone());
        }
        let node = RangeSliderPointerModifierNode {
            state: self.state,
            args,
        };
        Some(
            Modifier::new()
                .push_pointer_input(node.clone())
                .pointer_input(
                    (self.state, self.args.disabled, self.args.axis),
                    move |scope| node.clone().detect(scope),
                ),
        )
    }
}

struct RangeSliderSemanticsModifierNode {
    args: RangeSliderConfig,
    start_value: f32,
    end_value: f32,
}

impl SemanticsModifierNode for RangeSliderSemanticsModifierNode {
    fn apply(
        &self,
        accessibility: &mut AccessibilityNode,
        action_handler: &mut Option<AccessibilityActionHandler>,
    ) {
        apply_range_slider_semantics(
            accessibility,
            &self.args,
            self.start_value,
            self.end_value,
            &self.args.on_change,
        );
        *action_handler = None;
    }
}

fn apply_range_slider_pointer_modifier(
    base: Modifier,
    state: State<RangeSliderInteraction>,
    args: RangeSliderConfig,
    start_value: f32,
    end_value: f32,
) -> Modifier {
    let modifier = if !args.disabled {
        base.hover_cursor_icon(compost_ui::winit::window::CursorIcon::Pointer)
    } else {
        base
    };
    modifier
        .push_semantics(RangeSliderSemanticsModifierNode {
            args: args.clone(),
            start_value,
            end_value,
        })
        .push_build(RangeSliderPointerBuild { state, args })
}

struct RangeSliderMeasureArgs {
    start: f32,
    end: f32,
    start_handle_width: Px,
    end_handle_width: Px,
    steps: usize,
}

#[derive(Clone)]
struct Slider {
    args: SliderConfig,
    has_inset_icon: bool,
    preview_handle_width: Option<Px>,
}

impl PartialEq for Slider {
    fn eq(&self, other: &Self) -> bool {
        self.args.size == other.args.size
            && self.args.axis == other.args.axis
            && self.args.show_stop_indicator == other.args.show_stop_indicator
            && self.args.steps == other.args.steps
            && self.args.value == other.args.value
            && self.args.value_state == other.args.value_state
            && self.args.measures_handle_like(&other.args)
            && self.has_inset_icon == other.has_inset_icon
            && self.preview_handle_width == other.preview_handle_width
    }
}

impl Slider {
    fn layout(&self, width: Px) -> SliderLayout {
        let handle = self
            .preview_handle_width
            .unwrap_or_else(|| self.args.handle_width());
        slider_layout_with_handle_width(&self.args, width, handle)
    }

    fn placements(
        &self,
        layout: SliderLayout,
        children: &[(u64, ComputedData)],
    ) -> PlacementResult {
        let current = self.args.current_value();
        let mut result = PlacementResult::new();
        let mut place = |(key, physical): (u64, ComputedData), x: Px, y: Px| {
            let logical = layout.axis.size(physical);
            result.place(
                key,
                layout
                    .axis
                    .position(PxPosition::new(x, y), logical, layout.component_width),
            );
        };
        let start = Px(SliderLayout::single_thumb_slot_width(layout.handle_width).0 / 2);
        place(children[0], start, layout.track_y);
        place(
            *children.last().expect("slider handle"),
            layout.single_thumb_offset(current),
            layout.handle_y,
        );
        if let [_, active, inactive, _] = children {
            let padding = layout.icon_padding.to_px();
            let size = layout.axis.size(active.1);
            let y = layout.track_y + Px((layout.track_height.0 - size.height.0) / 2);
            let minimum = (size.width + padding * 2).to_f32();
            let (active_end, inactive_start) = layout.single_track_edges(current);
            if active_end >= minimum {
                place(*active, start + padding, y);
            } else if layout.single_track_width().to_f32() - inactive_start >= minimum {
                place(
                    *inactive,
                    start + Px::saturating_from_f32(inactive_start) + padding,
                    y,
                );
            }
        }
        result
    }
}

impl compost_ui::LayoutPolicy for Slider {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let width = resolve_component_width(&self.args, input.parent_constraint());
        let layout = self.layout(width);
        let children = input.children();
        let mut sizes = Vec::with_capacity(children.len());
        for (index, child) in children.iter().copied().enumerate() {
            let bounds = if index == 0 {
                Constraint::new(
                    AxisConstraint::exact(layout.single_track_width()),
                    AxisConstraint::exact(layout.track_height),
                )
            } else if index == children.len() - 1 {
                Constraint::new(
                    AxisConstraint::exact(layout.handle_width),
                    AxisConstraint::exact(layout.handle_height),
                )
            } else {
                let icon = layout
                    .icon_size
                    .expect("configured slider inset icon")
                    .to_px();
                Constraint::new(AxisConstraint::at_most(icon), AxisConstraint::at_most(icon))
            };
            let measured = child.measure(input, &layout.axis.constraint(bounds))?;
            sizes.push((LayoutPlacementTarget::instance_key(&child), measured.size()));
        }
        let mut result = LayoutResult::new(layout.axis.size(ComputedData {
            width,
            height: layout.component_height,
        }));
        result.placements = input
            .placement(|| self.placements(layout, &sizes))
            .into_placements();
        Ok(result)
    }

    fn place(
        &self,
        scope: &PlacementScope<'_>,
        _inner: &PlacementResult,
    ) -> Option<PlacementResult> {
        let layout = self.layout(self.args.axis.main_length(scope.size()));
        let children: Vec<_> = scope
            .children()
            .into_iter()
            .map(|child| (LayoutPlacementTarget::instance_key(&child), child.size()))
            .collect();
        Some(self.placements(layout, &children))
    }
}

#[derive(Clone)]
struct CenteredSlider {
    args: SliderConfig,
    clamped_value: f32,
    preview_handle_width: Option<Px>,
}

impl PartialEq for CenteredSlider {
    fn eq(&self, other: &Self) -> bool {
        self.args.size == other.args.size
            && self.args.axis == other.args.axis
            && self.args.show_stop_indicator == other.args.show_stop_indicator
            && self.args.steps == other.args.steps
            && self.clamped_value == other.clamped_value
            && self.args.measures_handle_like(&other.args)
            && self.preview_handle_width == other.preview_handle_width
    }
}

impl compost_ui::LayoutPolicy for CenteredSlider {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let component_width = resolve_component_width(&self.args, input.parent_constraint());
        let handle_width = self
            .preview_handle_width
            .unwrap_or_else(|| self.args.handle_width());
        let resolved_layout = CenteredSliderLayout {
            base: slider_layout_with_handle_width(&self.args, component_width, handle_width),
        };
        let mut scope = SliderMeasureScope::new(input, self.args.axis);
        let result = measure_centered_slider(
            &mut scope,
            resolved_layout,
            self.clamped_value,
            handle_width,
            self.args.steps,
        )?;
        Ok(scope.finish(result))
    }
}

#[derive(Clone)]
struct RangeSlider {
    args: RangeSliderConfig,
    slider: SliderConfig,
    start: f32,
    end: f32,
    start_handle_width: Px,
    end_handle_width: Px,
}

impl PartialEq for RangeSlider {
    fn eq(&self, other: &Self) -> bool {
        self.args.size == other.args.size
            && self.args.axis == other.args.axis
            && self.args.show_stop_indicator == other.args.show_stop_indicator
            && self.args.steps == other.args.steps
            && self.start == other.start
            && self.end == other.end
            && self.start_handle_width == other.start_handle_width
            && self.end_handle_width == other.end_handle_width
    }
}

impl compost_ui::LayoutPolicy for RangeSlider {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let component_width = resolve_component_width(&self.slider, input.parent_constraint());
        let resolved_layout = range_slider_layout(&self.args, component_width);
        let mut scope = SliderMeasureScope::new(input, self.args.axis);
        let result = measure_range_slider(
            &mut scope,
            resolved_layout,
            RangeSliderMeasureArgs {
                start: self.start,
                end: self.end,
                start_handle_width: self.start_handle_width,
                end_handle_width: self.end_handle_width,
                steps: self.args.steps,
            },
        )?;
        Ok(scope.finish(result))
    }
}

/// Controller for the `slider` component.
pub struct SliderController {
    focus: FocusRequester,
    feedback: Cell<SliderFeedback>,
    attached_feedback: Option<State<SliderFeedback>>,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct SliderFeedback {
    dragging: bool,
    hovered: bool,
}

impl SliderController {
    fn bind_feedback(&mut self, feedback: State<SliderFeedback>) {
        feedback.set_if_changed(self.feedback.get());
        self.attached_feedback = Some(feedback);
    }

    fn feedback(&self) -> SliderFeedback {
        self.attached_feedback
            .filter(State::is_alive)
            .map_or_else(|| self.feedback.get(), |feedback| feedback.get())
    }

    fn update_feedback(&self, update: impl FnOnce(&mut SliderFeedback)) {
        let previous = self.feedback.get();
        let mut next = previous;
        update(&mut next);
        if next != previous {
            self.feedback.set(next);
            if let Some(feedback) = self.attached_feedback.filter(State::is_alive) {
                feedback.set(next);
            }
        }
    }

    fn set_hovered(&self, hovered: bool) {
        self.update_feedback(|feedback| feedback.hovered = hovered);
    }

    fn set_pointer_dragging(&self, dragging: bool) {
        self.update_feedback(|feedback| feedback.dragging = dragging);
    }

    fn visual_state(&self, args: &SliderConfig) -> InteractionState {
        let mut live = InteractionState::new();
        live.set_dragged(self.is_dragging());
        live.set_focused(self.is_focused());
        live.set_hovered(self.is_hovered());
        live.with_presentation(args.presentation_state, !args.disabled)
    }

    /// Creates a new slider controller.
    pub fn new() -> Self {
        Self {
            focus: FocusRequester::new(),
            feedback: Cell::new(SliderFeedback::default()),
            attached_feedback: None,
        }
    }

    /// Returns whether the slider handle is currently being dragged.
    pub fn is_dragging(&self) -> bool {
        self.feedback().dragging
    }

    /// Manually sets the dragging flag. Useful for custom gesture integrations.
    pub fn set_dragging(&mut self, dragging: bool) {
        self.set_pointer_dragging(dragging);
    }

    /// Requests focus for the slider.
    pub fn request_focus(&mut self) {
        self.focus.request_focus();
    }

    /// Clears focus from the slider if it is currently focused.
    pub fn clear_focus(&mut self) {
        self.focus.clear_focus();
    }

    /// Returns `true` if this slider currently holds focus.
    pub fn is_focused(&self) -> bool {
        self.focus.is_focused()
    }

    /// Returns `true` if the cursor is hovering over this slider.
    pub fn is_hovered(&self) -> bool {
        self.feedback().hovered
    }
}

impl Default for SliderController {
    fn default() -> Self {
        Self::new()
    }
}

/// Size variants for the slider component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderSize {
    /// Extra Small (default).
    #[default]
    ExtraSmall,
    /// Small.
    Small,
    /// Medium.
    Medium,
    /// Large.
    Large,
    /// Extra Large.
    ExtraLarge,
}

impl SliderSize {
    /// The five Material 3 Expressive sizes, ordered from XS to XL.
    pub const ALL: [Self; 5] = [
        Self::ExtraSmall,
        Self::Small,
        Self::Medium,
        Self::Large,
        Self::ExtraLarge,
    ];
}

/// Arguments for the `slider` component.
#[derive(Clone, PartialEq)]
struct SliderConfig {
    pub presentation_state: Option<InteractionVisualState>,
    pub value_indicator: SliderValueIndicatorVisibility,
    pub value_label: Option<String>,
    axis: SliderAxis,
    /// Modifier chain applied to the slider subtree.
    pub modifier: Modifier,
    /// The current value of the slider, ranging from 0.0 to 1.0.
    pub value: f32,
    value_state: Option<State<f32>>,
    value_range: SliderValueRange,
    /// Callback function triggered when the slider's value changes.
    pub on_change: CallbackWith<f32>,
    on_change_finished: Option<Callback>,
    /// Size variant of the slider.
    pub size: SliderSize,
    /// The color of the active part of the track (progress fill).
    pub active_track_color: Color,
    /// The color of the inactive part of the track (background).
    pub inactive_track_color: Color,
    /// Foreground for tick marks on the active track.
    pub active_tick_color: Color,
    /// Foreground for inactive tick marks and stop indicators.
    pub inactive_tick_color: Color,
    /// The thickness of the handle indicator.
    pub thumb_diameter: Dp,
    /// Color of the handle indicator.
    pub thumb_color: Color,
    /// Disable interaction.
    pub disabled: bool,
    /// Optional accessibility label read by assistive technologies.
    pub accessibility_label: Option<String>,
    /// Optional accessibility description.
    pub accessibility_description: Option<String>,
    /// Whether to show the stop indicators at the ends of the track.
    pub show_stop_indicator: bool,
    /// Number of discrete steps between 0.0 and 1.0.
    ///
    /// When set to a value greater than 0, the slider value snaps to
    /// `steps + 2` evenly spaced tick positions (including both ends).
    pub steps: usize,
    /// Optional icon content to display at the start of the slider (only for
    /// Medium sizes and above).
    pub inset_icon: Option<Painter>,
    /// Optional external controller for drag and focus state.
    ///
    /// When this is `None`, `slider` and `centered_slider` create and own an
    /// internal controller.
    pub controller: Option<State<SliderController>>,
}

impl SliderConfig {
    fn measures_handle_like(&self, other: &Self) -> bool {
        self.controller == other.controller
            && self.thumb_diameter == other.thumb_diameter
            && self.presentation_state == other.presentation_state
            && self.disabled == other.disabled
    }

    fn handle_width(&self) -> Px {
        let dragging = !self.disabled
            && self
                .controller
                .is_some_and(|controller| controller.with(SliderController::is_dragging));
        if dragging {
            pressed_thumb_width(self.thumb_diameter)
        } else {
            self.thumb_diameter.to_px()
        }
    }

    fn preview_handle_width(&self, controller: State<SliderController>) -> Option<Px> {
        self.presentation_state.map(|_| {
            let visual = controller.with(|controller| controller.visual_state(self));
            if visual.is_dragged() || visual.is_pressed() {
                pressed_thumb_width(self.thumb_diameter)
            } else {
                self.thumb_diameter.to_px()
            }
        })
    }

    fn current_value(&self) -> f32 {
        self.value_state.map_or(self.value, |state| {
            self.value_range.fraction(state.get(), self.steps)
        })
    }
}

impl Default for SliderConfig {
    fn default() -> Self {
        Self {
            presentation_state: None,
            value_indicator: SliderValueIndicatorVisibility::Hidden,
            value_label: None,
            axis: SliderAxis::default(),
            modifier: Modifier::new(),
            value: 0.0,
            value_state: None,
            value_range: SliderValueRange::default(),
            on_change: CallbackWith::default_value(),
            on_change_finished: None,
            size: SliderSize::default(),
            active_track_color: Color::new(0.0, 0.5, 1.0, 1.0),
            inactive_track_color: Color::new(0.85, 0.9, 0.95, 1.0),
            active_tick_color: Color::WHITE,
            inactive_tick_color: Color::BLACK,
            thumb_diameter: Dp(4.0),
            thumb_color: Color::new(0.0, 0.5, 1.0, 1.0),
            disabled: false,
            accessibility_label: None,
            accessibility_description: None,
            show_stop_indicator: true,
            steps: 0,
            inset_icon: None,
            controller: None,
        }
    }
}
/// Arguments for the `range_slider` component.
#[derive(Clone, PartialEq)]
struct RangeSliderConfig {
    pub value_indicator: SliderValueIndicatorVisibility,
    pub start_value_label: Option<String>,
    pub end_value_label: Option<String>,
    axis: SliderAxis,
    /// Modifier chain applied to the range slider subtree.
    pub modifier: Modifier,
    /// The current range values (start, end), each between 0.0 and 1.0.
    pub value: (f32, f32),

    /// Callback function triggered when the range values change.
    pub on_change: CallbackWith<(f32, f32)>,

    /// Size variant of the slider.
    pub size: SliderSize,

    /// The color of the active part of the track (range fill).
    pub active_track_color: Color,

    /// The color of the inactive part of the track (background).
    pub inactive_track_color: Color,
    /// Foreground for tick marks on the active track.
    pub active_tick_color: Color,
    /// Foreground for inactive tick marks and stop indicators.
    pub inactive_tick_color: Color,

    /// The thickness of the handle indicators.
    pub thumb_diameter: Dp,

    /// Color of the handle indicators.
    pub thumb_color: Color,

    /// Disable interaction.
    pub disabled: bool,
    /// Optional accessibility label.
    pub accessibility_label: Option<String>,
    /// Optional accessibility description.
    pub accessibility_description: Option<String>,

    /// Whether to show the stop indicators at the ends of the track.
    pub show_stop_indicator: bool,
    /// Number of discrete steps between 0.0 and 1.0.
    ///
    /// When set to a value greater than 0, the slider values snap to
    /// `steps + 2` evenly spaced tick positions (including both ends).
    pub steps: usize,
    /// Accessible name for the lower handle.
    pub start_accessibility_label: Option<String>,
    /// Accessible name for the upper handle.
    pub end_accessibility_label: Option<String>,
}

impl Default for RangeSliderConfig {
    fn default() -> Self {
        Self {
            value_indicator: SliderValueIndicatorVisibility::Hidden,
            start_value_label: None,
            end_value_label: None,
            axis: SliderAxis::default(),
            modifier: Modifier::new(),
            value: (0.0, 1.0),
            on_change: CallbackWith::default_value(),
            size: SliderSize::default(),
            active_track_color: Color::new(0.0, 0.5, 1.0, 1.0),
            inactive_track_color: Color::new(0.85, 0.9, 0.95, 1.0),
            active_tick_color: Color::WHITE,
            inactive_tick_color: Color::BLACK,
            thumb_diameter: Dp(4.0),
            thumb_color: Color::new(0.0, 0.5, 1.0, 1.0),
            disabled: false,
            accessibility_label: None,
            accessibility_description: None,
            show_stop_indicator: true,
            steps: 0,
            start_accessibility_label: None,
            end_accessibility_label: None,
        }
    }
}

type SliderArgs = SliderConfig;
type RangeSliderArgs = RangeSliderConfig;

struct SliderParams {
    presentation_state: Option<InteractionVisualState>,
    value_indicator: Option<SliderValueIndicatorVisibility>,
    value_label: Option<String>,
    axis: SliderAxis,
    modifier: Option<Modifier>,
    value: f32,
    value_range: Option<RangeInclusive<f32>>,
    on_change: Option<CallbackWith<f32>>,
    on_change_finished: Option<Callback>,
    size: SliderSize,
    active_track_color: Option<Color>,
    inactive_track_color: Option<Color>,
    active_tick_color: Option<Color>,
    inactive_tick_color: Option<Color>,
    thumb_diameter: Option<Dp>,
    thumb_color: Option<Color>,
    disabled: bool,
    accessibility_label: Option<String>,
    accessibility_description: Option<String>,
    show_stop_indicator: Option<bool>,
    steps: usize,
    inset_icon: Option<Painter>,
    controller: Option<State<SliderController>>,
}

/// Slider colors derived from the active Material color scheme.
#[derive(Clone, Copy)]
struct SliderThemeColors {
    active_track: Color,
    inactive_track: Color,
    active_tick: Color,
    inactive_tick: Color,
    thumb: Color,
}

/// Resolves the default slider colors from the active Material theme.
fn slider_theme_colors(scheme: &MaterialColorScheme) -> SliderThemeColors {
    SliderThemeColors {
        active_track: scheme.primary,
        inactive_track: scheme.secondary_container,
        active_tick: scheme.on_primary,
        inactive_tick: scheme.on_secondary_container,
        thumb: scheme.primary,
    }
}

fn slider_config_from_params(params: SliderParams, theme: SliderThemeColors) -> SliderConfig {
    let defaults = SliderConfig::default();
    let value_range = SliderValueRange::new(params.value_range);
    SliderConfig {
        presentation_state: params.presentation_state,
        value_indicator: params.value_indicator.unwrap_or_default(),
        value_label: params.value_label,
        axis: params.axis,
        modifier: params.modifier.unwrap_or(defaults.modifier),
        value: value_range.fraction(params.value, params.steps),
        value_state: None,
        value_range,
        on_change: params.on_change.unwrap_or_else(CallbackWith::default_value),
        on_change_finished: params.on_change_finished,
        size: params.size,
        active_track_color: params.active_track_color.unwrap_or(theme.active_track),
        inactive_track_color: params.inactive_track_color.unwrap_or(theme.inactive_track),
        active_tick_color: params.active_tick_color.unwrap_or(theme.active_tick),
        inactive_tick_color: params.inactive_tick_color.unwrap_or(theme.inactive_tick),
        thumb_diameter: params.thumb_diameter.unwrap_or(defaults.thumb_diameter),
        thumb_color: params.thumb_color.unwrap_or(theme.thumb),
        disabled: params.disabled,
        accessibility_label: params.accessibility_label,
        accessibility_description: params.accessibility_description,
        show_stop_indicator: params
            .show_stop_indicator
            .unwrap_or(defaults.show_stop_indicator),
        steps: params.steps,
        inset_icon: params.inset_icon,
        controller: params.controller,
    }
}

struct RangeSliderParams {
    value_indicator: Option<SliderValueIndicatorVisibility>,
    start_value_label: Option<String>,
    end_value_label: Option<String>,
    axis: SliderAxis,
    modifier: Option<Modifier>,
    value: (f32, f32),
    on_change: Option<CallbackWith<(f32, f32)>>,
    size: SliderSize,
    active_track_color: Option<Color>,
    inactive_track_color: Option<Color>,
    active_tick_color: Option<Color>,
    inactive_tick_color: Option<Color>,
    thumb_diameter: Option<Dp>,
    thumb_color: Option<Color>,
    disabled: bool,
    accessibility_label: Option<String>,
    accessibility_description: Option<String>,
    show_stop_indicator: Option<bool>,
    steps: usize,
    start_accessibility_label: Option<String>,
    end_accessibility_label: Option<String>,
}

fn range_slider_config_from_params(
    params: RangeSliderParams,
    theme: SliderThemeColors,
) -> RangeSliderConfig {
    let defaults = RangeSliderConfig::default();
    let start = snap_fraction(params.value.0, params.steps);
    let end = snap_fraction(params.value.1, params.steps).max(start);
    RangeSliderConfig {
        value_indicator: params.value_indicator.unwrap_or_default(),
        start_value_label: params.start_value_label,
        end_value_label: params.end_value_label,
        axis: params.axis,
        modifier: params.modifier.unwrap_or(defaults.modifier),
        value: (start, end),
        on_change: params.on_change.unwrap_or_else(CallbackWith::default_value),
        size: params.size,
        active_track_color: params.active_track_color.unwrap_or(theme.active_track),
        inactive_track_color: params.inactive_track_color.unwrap_or(theme.inactive_track),
        active_tick_color: params.active_tick_color.unwrap_or(theme.active_tick),
        inactive_tick_color: params.inactive_tick_color.unwrap_or(theme.inactive_tick),
        thumb_diameter: params.thumb_diameter.unwrap_or(defaults.thumb_diameter),
        thumb_color: params.thumb_color.unwrap_or(theme.thumb),
        disabled: params.disabled,
        accessibility_label: params.accessibility_label,
        accessibility_description: params.accessibility_description,
        show_stop_indicator: params
            .show_stop_indicator
            .unwrap_or(defaults.show_stop_indicator),
        steps: params.steps,
        start_accessibility_label: params.start_accessibility_label,
        end_accessibility_label: params.end_accessibility_label,
    }
}

#[derive(Clone, PartialEq, Copy)]
struct SliderColors {
    active_track: Color,
    inactive_track: Color,
    active_tick: Color,
    inactive_tick: Color,
    thumb: Color,
}

fn slider_colors(args: &SliderConfig, scheme: &MaterialColorScheme) -> SliderColors {
    if args.disabled {
        let disabled_thumb = scheme
            .on_surface
            .with_alpha(MaterialAlpha::DISABLED_CONTENT)
            .composite_over_srgb(scheme.surface);
        return SliderColors {
            active_track: scheme
                .on_surface
                .with_alpha(MaterialAlpha::DISABLED_CONTENT),
            inactive_track: scheme
                .on_surface
                .with_alpha(MaterialAlpha::DISABLED_CONTAINER),
            active_tick: scheme.inverse_on_surface,
            inactive_tick: scheme
                .on_surface
                .with_alpha(MaterialAlpha::DISABLED_CONTENT),
            thumb: disabled_thumb,
        };
    }

    SliderColors {
        active_track: args.active_track_color,
        inactive_track: args.inactive_track_color,
        active_tick: args.active_tick_color,
        inactive_tick: args.inactive_tick_color,
        thumb: args.thumb_color,
    }
}

fn range_slider_colors(args: &RangeSliderConfig, scheme: &MaterialColorScheme) -> SliderColors {
    if args.disabled {
        let disabled_thumb = scheme
            .on_surface
            .with_alpha(MaterialAlpha::DISABLED_CONTENT)
            .composite_over_srgb(scheme.surface);
        return SliderColors {
            active_track: scheme
                .on_surface
                .with_alpha(MaterialAlpha::DISABLED_CONTENT),
            inactive_track: scheme
                .on_surface
                .with_alpha(MaterialAlpha::DISABLED_CONTAINER),
            active_tick: scheme.inverse_on_surface,
            inactive_tick: scheme
                .on_surface
                .with_alpha(MaterialAlpha::DISABLED_CONTENT),
            thumb: disabled_thumb,
        };
    }

    SliderColors {
        active_track: args.active_track_color,
        inactive_track: args.inactive_track_color,
        active_tick: args.active_tick_color,
        inactive_tick: args.inactive_tick_color,
        thumb: args.thumb_color,
    }
}

/// # slider
///
/// Select a fractional value for settings with pointer and keyboard input.
///
/// ## Usage
///
/// Use for settings like volume or brightness, or for any user-adjustable
/// value.
///
/// Arrow keys move one step. Home and End select the allowed bounds, and
/// PageUp and PageDown move up to ten steps. Continuous sliders use 1% keyboard
/// steps.
///
/// Supplied values are clamped to 0–1 and, for discrete sliders, rounded to the
/// nearest tick. Ties round upward and NaN resolves to zero. This normalization
/// does not call `on_change` or modify caller-owned state.
///
/// ## Parameters
///
/// - `modifier` — slider placement and size constraints.
/// - `value`, `on_change` — controlled value or observed state and change callback,
///   in the units of `value_range`.
/// - `value_range` — finite, ordered endpoints, defaulting to `0.0..=1.0`.
/// - `on_change_finished` — runs after a pointer selection ends, an adjustment
///   key is released, or an accessibility action changes the value.
/// - `orientation`, `reverse_direction` — physical axis and increasing-value
///   direction.
/// - `size`, `thumb_diameter` — track size and handle width.
/// - `active_track_color`, `inactive_track_color`, `thumb_color` — optional
///   colors.
/// - `active_tick_color`, `inactive_tick_color` — optional tick foregrounds;
///   the end stop uses the active track color.
/// - `disabled` — whether pointer, keyboard, and accessibility input are
///   disabled.
/// - `accessibility_label`, `accessibility_description` — accessible control
///   name and details.
/// - `show_stop_indicator`, `steps` — end stops and the number of intermediate
///   steps.
/// - `inset_icon` — optional leading icon for larger size variants.
/// - `controller` — optional shared focus and drag state.
///
/// - `presentation_state` — optional visual interaction without changing focus
///   or gestures.
/// - `value_indicator` — hidden by default; show while focused/dragging or
///   always for enabled handles.
/// - `value_label` — optional formatted value for the floating label and screen
///   reader; defaults to a rounded percentage without a percent sign when
///   labels are enabled.
///
/// ## Examples
///
/// ```
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// use compost_foundation::modifier::ModifierExt as _;
/// use compost_components::md3::slider::slider;
/// use compost_ui::{Dp, Modifier, remember};
/// # use compost_components::md3::theme::{MaterialTheme, material_theme};
///
/// # material_theme()
/// #     .theme(|| MaterialTheme::default())
/// #     .child(|| {
/// let value = remember(|| 0.5);
/// slider(value.get())
///     .modifier(Modifier::new().width(Dp(200.0)))
///     .on_change(move |new_value| value.set(new_value));
/// # });
/// # }
/// ```
#[compost]
pub fn slider(
    #[prop(into)] value: SliderValue,
    presentation_state: Option<InteractionVisualState>,
    modifier: Option<Modifier>,
    on_change: Option<CallbackWith<f32>>,
    on_change_finished: Option<Callback>,
    value_range: Option<RangeInclusive<f32>>,
    size: Option<SliderSize>,
    orientation: Option<SliderOrientation>,
    reverse_direction: Option<bool>,
    active_track_color: Option<Color>,
    inactive_track_color: Option<Color>,
    active_tick_color: Option<Color>,
    inactive_tick_color: Option<Color>,
    thumb_diameter: Option<Dp>,
    thumb_color: Option<Color>,
    disabled: Option<bool>,
    #[prop(into)] accessibility_label: Option<String>,
    #[prop(into)] accessibility_description: Option<String>,
    show_stop_indicator: Option<bool>,
    steps: Option<usize>,
    value_indicator: Option<SliderValueIndicatorVisibility>,
    #[prop(into)] value_label: Option<String>,
    #[prop(into)] inset_icon: Option<Painter>,
    controller: Option<State<SliderController>>,
) {
    let (value, value_state) = match value {
        SliderValue::Fixed(value) => (value, None),
        SliderValue::Observed(state) => (0.0, Some(state)),
    };
    let scheme = use_context::<MaterialTheme>()
        .map(|theme| theme.get().color_scheme)
        .unwrap_or_else(|| MaterialTheme::default().color_scheme);
    let defaults = SliderConfig::default();
    let size = size.unwrap_or(defaults.size);
    let disabled = disabled.unwrap_or(defaults.disabled);
    let steps = steps.unwrap_or(defaults.steps);
    let args = slider_config_from_params(
        SliderParams {
            presentation_state,
            axis: SliderAxis {
                orientation: orientation.unwrap_or_default(),
                reversed: reverse_direction.unwrap_or(false),
            },
            modifier,
            value,
            value_range,
            on_change,
            on_change_finished,
            size,
            active_track_color,
            inactive_track_color,
            active_tick_color,
            inactive_tick_color,
            thumb_diameter,
            thumb_color,
            disabled,
            accessibility_label,
            accessibility_description,
            show_stop_indicator,
            steps,
            value_indicator,
            value_label,
            inset_icon,
            controller,
        },
        slider_theme_colors(&scheme),
    );
    let controller = if let Some(controller) = args.controller {
        controller
    } else {
        remember(SliderController::new)
    };
    let mut resolved_args = args;
    resolved_args.controller = Some(controller);
    resolved_args.value_state = value_state;
    slider_content().args(resolved_args);
}

#[compost]
fn slider_content(args: Option<SliderConfig>) {
    let args = args.expect("slider_content requires args to be set");
    let controller = args
        .controller
        .expect("slider_content requires controller to be set");
    let initial_width = fallback_component_width(&args);
    let keyboard_model = if let Some(state) = args.value_state {
        SliderKeyboardModel::Observed(state)
    } else {
        let value = remember(|| args.value);
        value.set_if_changed(args.value);
        SliderKeyboardModel::Single(value)
    };
    let feedback = remember(SliderFeedback::default);
    if controller.with(|controller| controller.attached_feedback != Some(feedback)) {
        controller.with_mut(|controller| controller.bind_feedback(feedback));
    }
    let focus = controller.with(|controller| controller.focus);
    let space_held = remember(|| false);
    if space_held.get() && !focus.is_focused() {
        space_held.set(false);
    }
    let nominal_handle_width = args.thumb_diameter.to_px();
    let modifier = apply_slider_pointer_modifier(
        args.modifier.clone().then(
            FocusTargetModifier {
                requester: focus,
                disabled: args.disabled,
            }
            .build(),
        ),
        controller,
        args.clone(),
        keyboard_model,
        space_held,
        remember(|| PxSize::ZERO),
    );

    let interacting = args.value_indicator == SliderValueIndicatorVisibility::OnInteraction
        && controller.with(|controller| {
            let visual = controller.visual_state(&args);
            visual.is_dragged() || visual.is_pressed() || visual.is_focused()
        });
    let indicator = args
        .value_indicator
        .indicator(interacting, args.disabled, || {
            args.value_label
                .clone()
                .unwrap_or_else(|| args.value_range.label(args.value))
        })
        .map(|indicator| {
            indicator.observe_label(
                args.value_state.filter(|_| args.value_label.is_none()),
                args.steps,
                args.value_range,
            )
        });
    let next = (
        args.clone(),
        initial_width,
        nominal_handle_width,
        indicator,
        !args.disabled && args.presentation_state == Some(InteractionVisualState::Focus),
    );
    let render_data = remember(|| next.clone());
    if render_data.with(|current| current != &next) {
        render_data.set(next);
    }
    compost_ui::layout::layout(Slider {
        args: args.clone(),
        has_inset_icon: args.inset_icon.is_some(),
        preview_handle_width: args.preview_handle_width(controller),
    })
    .modifier(modifier)
    .child(move || {
        let (args, initial_width, nominal_handle_width, indicator, preview_focus) =
            render_data.get();
        let slider_layout =
            slider_layout_with_handle_width(&args, initial_width, nominal_handle_width);
        let scheme = use_context::<MaterialTheme>()
            .map(|theme| theme.get().color_scheme)
            .unwrap_or_else(|| MaterialTheme::default().color_scheme);
        let colors = slider_colors(&args, &scheme);

        crate::spacer::spacer().modifier(Modifier::new().push_draw(render::SingleSliderTrack {
            args: args.clone(),
            colors,
            preview_handle_width: args.preview_handle_width(controller),
        }));

        if let Some(icon_size) = slider_layout.icon_size
            && let Some(inset_icon) = args.inset_icon.as_ref()
        {
            let scheme = use_context::<MaterialTheme>()
                .expect("MaterialTheme must be provided")
                .get()
                .color_scheme;
            let tint = if args.disabled {
                scheme
                    .on_surface
                    .with_alpha(MaterialAlpha::DISABLED_CONTENT)
            } else {
                scheme.on_primary
            };

            icon()
                .painter(inset_icon.clone())
                .tint(tint)
                .tint_mode(TintMode::Solid)
                .size(icon_size);
            icon()
                .painter(inset_icon.clone())
                .tint(if args.disabled {
                    scheme
                        .on_surface
                        .with_alpha(MaterialAlpha::DISABLED_CONTENT)
                } else {
                    scheme.on_secondary_container
                })
                .tint_mode(TintMode::Solid)
                .size(icon_size);
        }

        slider_handle()
            .layout(slider_layout)
            .colors(colors)
            .focused(preview_focus)
            .focus_requester(focus)
            .indicator_optional(indicator);
    });
}

fn measure_centered_slider(
    input: &mut SliderMeasureScope<'_, '_>,
    layout: CenteredSliderLayout,
    value: f32,
    handle_width: Px,
    steps: usize,
) -> Result<LayoutResult, MeasurementError> {
    let mut result = LayoutResult::default();
    let children = input.children();
    let self_width = layout.base.component_width;
    let self_height = layout.base.component_height;
    let track_y = layout.base.track_y;

    let left_inactive = children[0];
    let active = children[1];
    let right_inactive = children[2];
    let mut current_index = 3;
    let tick_count = if steps == 0 { 0 } else { steps + 2 };
    let tick_ids = &children[current_index..current_index + tick_count];
    current_index += tick_count;

    let (left_stop_id, right_stop_id) = if layout.base.show_stop_indicator {
        let left = children[current_index];
        let right = children[current_index + 1];
        current_index += 2;
        (Some(left), Some(right))
    } else {
        (None, None)
    };
    let handle = children[current_index];

    let segments = layout.segments(value);

    // 1. Left Inactive
    left_inactive.measure(
        input,
        &Constraint::new(
            AxisConstraint::exact(segments.left_inactive.1),
            AxisConstraint::exact(layout.base.track_height),
        ),
    )?;
    result.place_child(
        left_inactive,
        PxPosition::new(segments.left_inactive.0, track_y),
    );

    // 2. Active
    active.measure(
        input,
        &Constraint::new(
            AxisConstraint::exact(segments.active.1),
            AxisConstraint::exact(layout.base.track_height),
        ),
    )?;
    result.place_child(active, PxPosition::new(segments.active.0, track_y));

    // 3. Right Inactive
    right_inactive.measure(
        input,
        &Constraint::new(
            AxisConstraint::exact(segments.right_inactive.1),
            AxisConstraint::exact(layout.base.track_height),
        ),
    )?;
    result.place_child(
        right_inactive,
        PxPosition::new(segments.right_inactive.0, track_y),
    );

    // 4. Handle
    handle.measure(
        input,
        &Constraint::new(
            AxisConstraint::exact(handle_width),
            AxisConstraint::exact(layout.base.handle_height),
        ),
    )?;
    result.place_child(
        handle,
        PxPosition::from_f32_xy(
            segments.handle_center.x - handle_width.to_f32() / 2.0,
            layout.base.handle_y.0 as f32,
        ),
    );

    if layout.base.show_stop_indicator {
        let (Some(left_stop_id), Some(right_stop_id)) = (left_stop_id, right_stop_id) else {
            return Err(MeasurementError::MeasureFnFailed(
                "Missing stop indicator children".to_string(),
            ));
        };
        // 5. Left Stop
        let stop_size = layout.base.stop_indicator_diameter;
        let stop_constraint = Constraint::new(
            AxisConstraint::exact(stop_size),
            AxisConstraint::exact(stop_size),
        );
        left_stop_id.measure(input, &stop_constraint)?;

        let stop_offset = layout.base.center_child_offset(stop_size);
        let stop_padding = layout.stop_indicator_offset();

        let left_stop_x = Px(stop_padding.0);

        if layout
            .base
            .contains_marker(segments.left_inactive, left_stop_x.to_f32())
        {
            result.place_child(
                left_stop_id,
                PxPosition::new(
                    Px(left_stop_x.0 - stop_offset.0),
                    layout.base.stop_indicator_y,
                ),
            );
        }

        // 6. Right Stop
        right_stop_id.measure(input, &stop_constraint)?;
        let right_stop_x = Px(self_width.0 - stop_padding.0);

        if layout
            .base
            .contains_marker(segments.right_inactive, right_stop_x.to_f32())
        {
            result.place_child(
                right_stop_id,
                PxPosition::new(
                    Px(right_stop_x.0 - stop_offset.0),
                    layout.base.stop_indicator_y,
                ),
            );
        }
    }

    if steps > 0 {
        let tick_size = layout.base.stop_indicator_diameter;
        let tick_constraint = Constraint::new(
            AxisConstraint::exact(tick_size),
            AxisConstraint::exact(tick_size),
        );
        let tick_offset = layout.base.center_child_offset(tick_size);
        let start_x = layout.base.handle_gap.to_f32() + handle_width.to_f32() / 2.0;
        for (i, tick_id) in tick_ids.iter().copied().enumerate() {
            tick_id.measure(input, &tick_constraint)?;
            let fraction = i as f32 / (steps as f32 + 1.0);
            let tick_center_x = start_x + fraction * layout.base.track_total_width.to_f32();
            if (layout.base.show_stop_indicator && (i == 0 || i + 1 == tick_count))
                || ![
                    segments.left_inactive,
                    segments.active,
                    segments.right_inactive,
                ]
                .into_iter()
                .any(|segment| layout.base.contains_marker(segment, tick_center_x.round()))
            {
                continue;
            }
            result.place_child(
                tick_id,
                PxPosition::new(
                    Px(tick_center_x.round() as i32 - tick_offset.0),
                    layout.base.stop_indicator_y,
                ),
            );
        }
    }

    Ok(result.with_size(ComputedData {
        width: self_width,
        height: self_height,
    }))
}

/// # centered_slider
///
/// Adjust a value around a neutral midpoint for balance and deviation settings.
///
/// ## Usage
///
/// Use for adjustments that have a neutral midpoint, such as balance controls
/// or deviation settings.
///
/// Arrow keys move one step. Home and End select the allowed bounds, and
/// PageUp and PageDown move up to ten steps. Continuous sliders use 1% keyboard
/// steps.
///
/// Supplied values are clamped to 0–1 and, for discrete sliders, rounded to the
/// nearest tick. Ties round upward and NaN resolves to zero. This normalization
/// does not call `on_change` or modify caller-owned state.
///
/// ## Parameters
///
/// - `modifier` — slider placement and size constraints.
/// - `value`, `on_change` — controlled value and change callback in the units of
///   `value_range`.
/// - `value_range` — finite, ordered endpoints, defaulting to `0.0..=1.0`.
/// - `on_change_finished` — runs after a pointer selection ends, an adjustment
///   key is released, or an accessibility action changes the value.
/// - `orientation`, `reverse_direction` — physical axis and increasing-value
///   direction.
/// - `size`, `thumb_diameter` — track size and handle width.
/// - `active_track_color`, `inactive_track_color`, `thumb_color` — optional
///   colors.
/// - `active_tick_color`, `inactive_tick_color` — optional tick foregrounds;
///   inactive tick color also applies to end stops.
/// - `disabled` — whether pointer, keyboard, and accessibility input are
///   disabled.
/// - `accessibility_label`, `accessibility_description` — accessible control
///   name and details.
/// - `show_stop_indicator`, `steps` — end stops and the number of intermediate
///   steps.
/// - `inset_icon` — optional leading icon for larger size variants.
/// - `controller` — optional shared focus and drag state.
///
/// - `presentation_state` — optional visual interaction without changing focus
///   or gestures.
/// - `value_indicator` — hidden by default; show while focused/dragging or
///   always for enabled handles.
/// - `value_label` — optional formatted value for the floating label and screen
///   reader; defaults to a rounded percentage without a percent sign when
///   labels are enabled.
///
/// ## Examples
///
/// ```
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// use compost_foundation::modifier::ModifierExt as _;
/// use compost_components::md3::slider::centered_slider;
/// use compost_ui::{Dp, Modifier, remember};
/// # use compost_components::md3::theme::{MaterialTheme, material_theme};
///
/// let current_value = remember(|| 0.5f32);
///
/// # material_theme()
/// #     .theme(|| MaterialTheme::default())
/// #     .child(move || {
/// centered_slider(current_value.get())
///     .modifier(Modifier::new().width(Dp(200.0)))
///     .on_change(move |new_value| {
///         current_value.set(new_value);
///     });
///
/// # });
/// # }
/// ```
#[compost]
pub fn centered_slider(
    value: f32,
    presentation_state: Option<InteractionVisualState>,
    modifier: Option<Modifier>,
    on_change: Option<CallbackWith<f32>>,
    on_change_finished: Option<Callback>,
    value_range: Option<RangeInclusive<f32>>,
    size: Option<SliderSize>,
    orientation: Option<SliderOrientation>,
    reverse_direction: Option<bool>,
    active_track_color: Option<Color>,
    inactive_track_color: Option<Color>,
    active_tick_color: Option<Color>,
    inactive_tick_color: Option<Color>,
    thumb_diameter: Option<Dp>,
    thumb_color: Option<Color>,
    disabled: Option<bool>,
    #[prop(into)] accessibility_label: Option<String>,
    #[prop(into)] accessibility_description: Option<String>,
    show_stop_indicator: Option<bool>,
    steps: Option<usize>,
    value_indicator: Option<SliderValueIndicatorVisibility>,
    #[prop(into)] value_label: Option<String>,
    #[prop(into)] inset_icon: Option<Painter>,
    controller: Option<State<SliderController>>,
) {
    let scheme = use_context::<MaterialTheme>()
        .map(|theme| theme.get().color_scheme)
        .unwrap_or_else(|| MaterialTheme::default().color_scheme);
    let defaults = SliderConfig::default();
    let size = size.unwrap_or(defaults.size);
    let disabled = disabled.unwrap_or(defaults.disabled);
    let steps = steps.unwrap_or(defaults.steps);
    let args = slider_config_from_params(
        SliderParams {
            presentation_state,
            axis: SliderAxis {
                orientation: orientation.unwrap_or_default(),
                reversed: reverse_direction.unwrap_or(false),
            },
            modifier,
            value,
            value_range,
            on_change,
            on_change_finished,
            size,
            active_track_color,
            inactive_track_color,
            active_tick_color,
            inactive_tick_color,
            thumb_diameter,
            thumb_color,
            disabled,
            accessibility_label,
            accessibility_description,
            show_stop_indicator,
            steps,
            value_indicator,
            value_label,
            inset_icon,
            controller,
        },
        slider_theme_colors(&scheme),
    );
    let controller = if let Some(controller) = args.controller {
        controller
    } else {
        remember(SliderController::new)
    };
    let mut resolved_args = args;
    resolved_args.controller = Some(controller);
    centered_slider_content().args(resolved_args);
}

#[compost]
fn centered_slider_content(args: Option<SliderConfig>) {
    let args = args.expect("centered_slider_content requires args to be set");
    let controller = args
        .controller
        .expect("centered_slider_content requires controller to be set");
    let initial_width = fallback_component_width(&args);
    let clamped_value = args.value.clamp(0.0, 1.0);
    let keyboard_value = remember(|| clamped_value);
    if keyboard_value.get() != clamped_value {
        keyboard_value.set(clamped_value);
    }
    let feedback = remember(SliderFeedback::default);
    if controller.with(|controller| controller.attached_feedback != Some(feedback)) {
        controller.with_mut(|controller| controller.bind_feedback(feedback));
    }
    let focus = controller.with(|controller| controller.focus);
    let space_held = remember(|| false);
    if space_held.get() && !focus.is_focused() {
        space_held.set(false);
    }
    let nominal_handle_width = args.thumb_diameter.to_px();
    let modifier = apply_slider_pointer_modifier(
        args.modifier.clone().then(
            FocusTargetModifier {
                requester: focus,
                disabled: args.disabled,
            }
            .build(),
        ),
        controller,
        args.clone(),
        SliderKeyboardModel::Single(keyboard_value),
        space_held,
        remember(|| PxSize::ZERO),
    );

    let interacting = args.value_indicator == SliderValueIndicatorVisibility::OnInteraction
        && controller.with(|controller| {
            let visual = controller.visual_state(&args);
            visual.is_dragged() || visual.is_pressed() || visual.is_focused()
        });
    let indicator = args
        .value_indicator
        .indicator(interacting, args.disabled, || {
            args.value_label
                .clone()
                .unwrap_or_else(|| args.value_range.label(clamped_value))
        });
    let next = (
        args.clone(),
        initial_width,
        clamped_value,
        nominal_handle_width,
        indicator,
        !args.disabled && args.presentation_state == Some(InteractionVisualState::Focus),
    );
    let render_data = remember(|| next.clone());
    if render_data.with(|current| current != &next) {
        render_data.set(next);
    }
    compost_ui::layout::layout(CenteredSlider {
        args: args.clone(),
        clamped_value,
        preview_handle_width: args.preview_handle_width(controller),
    })
    .modifier(modifier)
    .child(move || {
        let (args, initial_width, clamped_value, nominal_handle_width, indicator, preview_focus) =
            render_data.get();
        let centered_layout = CenteredSliderLayout {
            base: slider_layout_with_handle_width(&args, initial_width, nominal_handle_width),
        };
        let scheme = use_context::<MaterialTheme>()
            .map(|theme| theme.get().color_scheme)
            .unwrap_or_else(|| MaterialTheme::default().color_scheme);
        let colors = slider_colors(&args, &scheme);

        split_tracks().layout(centered_layout.base).colors(colors);
        if args.steps > 0 {
            let active_start = clamped_value.min(0.5);
            let active_end = clamped_value.max(0.5);
            for fraction in tick_fractions(args.steps) {
                let is_active = fraction >= active_start && fraction <= active_end;
                let color = if is_active {
                    colors.active_tick
                } else {
                    colors.inactive_tick
                };
                slider_tick(centered_layout.base.stop_indicator_diameter, color);
            }
        }
        if centered_layout.base.show_stop_indicator {
            stop_indicator()
                .layout(centered_layout.base)
                .colors(colors)
                .count(2);
        }
        slider_handle()
            .layout(centered_layout.base)
            .colors(colors)
            .focused(preview_focus)
            .focus_requester(focus)
            .indicator_optional(indicator);
    });
}

fn measure_range_slider(
    input: &mut SliderMeasureScope<'_, '_>,
    layout: RangeSliderLayout,
    args: RangeSliderMeasureArgs,
) -> Result<LayoutResult, MeasurementError> {
    let mut result = LayoutResult::default();
    let children = input.children();
    let self_width = layout.base.component_width;
    let self_height = layout.base.component_height;
    let track_y = layout.base.track_y;

    let left_inactive = children[0];
    let active = children[1];
    let right_inactive = children[2];
    let mut current_index = 3;
    let tick_count = if args.steps == 0 { 0 } else { args.steps + 2 };
    let tick_ids = &children[current_index..current_index + tick_count];
    current_index += tick_count;

    let (stop_start_id, stop_end_id) = if layout.base.show_stop_indicator {
        let start_id = children.get(current_index).copied();
        let end_id = children.get(current_index + 1).copied();
        current_index += 2;
        (start_id, end_id)
    } else {
        (None, None)
    };

    let handle_start = children[current_index];
    let handle_end = children[current_index + 1];

    let segments = layout.segments(
        args.start,
        args.end,
        args.start_handle_width,
        args.end_handle_width,
    );

    left_inactive.measure(
        input,
        &Constraint::new(
            AxisConstraint::exact(segments.left_inactive.1),
            AxisConstraint::exact(layout.base.track_height),
        ),
    )?;
    result.place_child(
        left_inactive,
        PxPosition::new(segments.left_inactive.0, track_y),
    );

    active.measure(
        input,
        &Constraint::new(
            AxisConstraint::exact(segments.active.1),
            AxisConstraint::exact(layout.base.track_height),
        ),
    )?;
    result.place_child(active, PxPosition::new(segments.active.0, track_y));

    right_inactive.measure(
        input,
        &Constraint::new(
            AxisConstraint::exact(segments.right_inactive.1),
            AxisConstraint::exact(layout.base.track_height),
        ),
    )?;
    result.place_child(
        right_inactive,
        PxPosition::new(segments.right_inactive.0, track_y),
    );

    let start_handle_constraint = Constraint::new(
        AxisConstraint::exact(args.start_handle_width),
        AxisConstraint::exact(layout.base.handle_height),
    );
    let end_handle_constraint = Constraint::new(
        AxisConstraint::exact(args.end_handle_width),
        AxisConstraint::exact(layout.base.handle_height),
    );

    handle_start.measure(input, &start_handle_constraint)?;
    result.place_child(
        handle_start,
        PxPosition::from_f32_xy(
            segments.start_handle_center.x - args.start_handle_width.to_f32() / 2.0,
            layout.base.handle_y.0 as f32,
        ),
    );

    handle_end.measure(input, &end_handle_constraint)?;
    result.place_child(
        handle_end,
        PxPosition::from_f32_xy(
            segments.end_handle_center.x - args.end_handle_width.to_f32() / 2.0,
            layout.base.handle_y.0 as f32,
        ),
    );

    if args.steps > 0 {
        let tick_size = layout.base.stop_indicator_diameter;
        let tick_constraint = Constraint::new(
            AxisConstraint::exact(tick_size),
            AxisConstraint::exact(tick_size),
        );
        let tick_offset = layout.base.center_child_offset(tick_size);

        let component_width = layout.base.component_width.to_f32();
        let gap = layout.base.handle_gap.to_f32();
        let start_half = args.start_handle_width.to_f32() / 2.0;
        let end_half = args.end_handle_width.to_f32() / 2.0;
        let track_total = (component_width - start_half - end_half - gap * 2.0).max(0.0);
        let start_x = gap + start_half;
        for (i, tick_id) in tick_ids.iter().copied().enumerate() {
            tick_id.measure(input, &tick_constraint)?;
            let fraction = i as f32 / (args.steps as f32 + 1.0);
            let tick_center_x = start_x + fraction * track_total;
            if (layout.base.show_stop_indicator && (i == 0 || i + 1 == tick_count))
                || ![
                    segments.left_inactive,
                    segments.active,
                    segments.right_inactive,
                ]
                .into_iter()
                .any(|segment| layout.base.contains_marker(segment, tick_center_x.round()))
            {
                continue;
            }
            result.place_child(
                tick_id,
                PxPosition::new(
                    Px(tick_center_x.round() as i32 - tick_offset.0),
                    layout.base.stop_indicator_y,
                ),
            );
        }
    }

    if layout.base.show_stop_indicator {
        let (Some(stop_start_id), Some(stop_end_id)) = (stop_start_id, stop_end_id) else {
            return Err(MeasurementError::MeasureFnFailed(
                "Missing stop indicator children".to_string(),
            ));
        };

        let stop_size = layout.base.stop_indicator_diameter;
        let stop_constraint = Constraint::new(
            AxisConstraint::exact(stop_size),
            AxisConstraint::exact(stop_size),
        );
        stop_start_id.measure(input, &stop_constraint)?;

        let stop_offset = layout.base.center_child_offset(stop_size);
        let corner = layout.base.track_corner_radius.to_px();
        let start_stop_x = corner;

        if layout
            .base
            .contains_marker(segments.left_inactive, start_stop_x.to_f32())
        {
            result.place_child(
                stop_start_id,
                PxPosition::new(
                    Px(start_stop_x.0 - stop_offset.0),
                    layout.base.stop_indicator_y,
                ),
            );
        }

        stop_end_id.measure(input, &stop_constraint)?;
        let end_stop_x = Px(self_width.0 - corner.0);

        if layout
            .base
            .contains_marker(segments.right_inactive, end_stop_x.to_f32())
        {
            result.place_child(
                stop_end_id,
                PxPosition::new(
                    Px(end_stop_x.0 - stop_offset.0),
                    layout.base.stop_indicator_y,
                ),
            );
        }
    }

    Ok(result.with_size(ComputedData {
        width: self_width,
        height: self_height,
    }))
}

/// # range_slider
///
/// Select interval endpoints using two independently focusable handles.
///
/// ## Usage
///
/// Use for filtering by range, setting minimum and maximum values, or defining
/// an interval.
///
/// Arrow keys move one step. Home and End select the allowed bounds, and
/// PageUp and PageDown move up to ten steps. Continuous sliders use 1% keyboard
/// steps. Tab keeps a fixed start-then-end handle order; handles cannot cross
/// their neighbor.
///
/// Supplied endpoints are clamped to 0–1 and rounded to the nearest discrete
/// ticks. Ties round upward and NaN resolves to zero. An end below the
/// normalized start is raised to the start. This normalization does not call
/// `on_change` or modify caller-owned state.
///
/// ## Parameters
///
/// - `modifier` — slider placement and size constraints.
/// - `value`, `on_change` — controlled interval and change callback.
/// - `orientation`, `reverse_direction` — physical axis and increasing-value
///   direction.
/// - `size`, `thumb_diameter` — track size and handle width.
/// - `active_track_color`, `inactive_track_color`, `thumb_color` — optional
///   colors.
/// - `active_tick_color`, `inactive_tick_color` — optional tick foregrounds;
///   inactive tick color also applies to end stops.
/// - `disabled` — whether pointer, keyboard, and accessibility input are
///   disabled.
/// - `accessibility_label`, `accessibility_description` — accessible control
///   name and details.
/// - `show_stop_indicator`, `steps` — end stops and the number of intermediate
///   steps.
/// - `controller` — optional shared focus and drag state.
/// - `start_accessibility_label`, `end_accessibility_label` — optional names
///   for each handle.
///
/// - `value_indicator` — hidden by default; show focused/dragged handles or all
///   enabled handles.
/// - `start_value_label`, `end_value_label` — optional formatted labels and
///   screen-reader values; defaults are rounded percentages without percent
///   signs.
///
/// ## Examples
///
/// ```
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// use compost_foundation::modifier::ModifierExt as _;
/// use compost_components::md3::slider::{SliderOrientation, range_slider};
/// use compost_ui::{Dp, Modifier, remember};
/// # use compost_components::md3::theme::{MaterialTheme, material_theme};
/// let range_value = remember(|| (0.2f32, 0.8f32));
///
/// # material_theme()
/// #     .theme(|| MaterialTheme::default())
/// #     .child(move || {
/// range_slider(range_value.get())
///     .modifier(Modifier::new().height(Dp(200.0)))
///     .orientation(SliderOrientation::Vertical)
///     .reverse_direction(true)
///     .on_change(move |(start, end)| {
///         range_value.set((start, end));
///     });
/// # });
/// # }
/// ```
#[compost]
pub fn range_slider(
    value: (f32, f32),
    modifier: Option<Modifier>,
    on_change: Option<CallbackWith<(f32, f32)>>,
    size: Option<SliderSize>,
    orientation: Option<SliderOrientation>,
    reverse_direction: Option<bool>,
    active_track_color: Option<Color>,
    inactive_track_color: Option<Color>,
    active_tick_color: Option<Color>,
    inactive_tick_color: Option<Color>,
    thumb_diameter: Option<Dp>,
    thumb_color: Option<Color>,
    disabled: Option<bool>,
    #[prop(into)] accessibility_label: Option<String>,
    #[prop(into)] accessibility_description: Option<String>,
    show_stop_indicator: Option<bool>,
    steps: Option<usize>,
    value_indicator: Option<SliderValueIndicatorVisibility>,
    #[prop(into)] start_value_label: Option<String>,
    #[prop(into)] end_value_label: Option<String>,
    #[prop(into)] start_accessibility_label: Option<String>,
    #[prop(into)] end_accessibility_label: Option<String>,
) {
    let scheme = use_context::<MaterialTheme>()
        .map(|theme| theme.get().color_scheme)
        .unwrap_or_else(|| MaterialTheme::default().color_scheme);
    let defaults = RangeSliderConfig::default();
    let size = size.unwrap_or(defaults.size);
    let disabled = disabled.unwrap_or(defaults.disabled);
    let steps = steps.unwrap_or(defaults.steps);
    let args = range_slider_config_from_params(
        RangeSliderParams {
            axis: SliderAxis {
                orientation: orientation.unwrap_or_default(),
                reversed: reverse_direction.unwrap_or(false),
            },
            modifier,
            value,
            on_change,
            size,
            active_track_color,
            inactive_track_color,
            active_tick_color,
            inactive_tick_color,
            thumb_diameter,
            thumb_color,
            disabled,
            accessibility_label,
            accessibility_description,
            show_stop_indicator,
            steps,
            value_indicator,
            start_value_label,
            end_value_label,
            start_accessibility_label,
            end_accessibility_label,
        },
        slider_theme_colors(&scheme),
    );
    let state = remember(RangeSliderInteraction::new);
    range_slider_content(state).args(args);
}

#[compost]
fn range_slider_content(state: State<RangeSliderInteraction>, args: Option<RangeSliderConfig>) {
    let args = args.expect("range_slider_content requires args to be set");
    let dummy_slider_args = SliderConfig {
        axis: args.axis,
        size: args.size,
        show_stop_indicator: args.show_stop_indicator,
        ..SliderConfig::default()
    };
    let initial_width = fallback_component_width(&dummy_slider_args);
    let slider = dummy_slider_args.clone();
    let range_layout = range_slider_layout(&args, initial_width);

    let start = args.value.0.clamp(0.0, 1.0);
    let end = args.value.1.clamp(start, 1.0);
    let keyboard_values = remember(|| (start, end));
    if keyboard_values.get() != (start, end) {
        keyboard_values.set((start, end));
    }
    let start_space_held = remember(|| false);
    let end_space_held = remember(|| false);
    let (start_focused, end_focused) =
        state.with(|s| (s.focus_start.is_focused(), s.focus_end.is_focused()));
    if start_space_held.get() && !start_focused {
        start_space_held.set(false);
    }
    if end_space_held.get() && !end_focused {
        end_space_held.set(false);
    }

    let base_handle_width = args.thumb_diameter.to_px();
    let pressed_handle_width = pressed_thumb_width(args.thumb_diameter);
    let (start_interacting, end_interacting) = state.with(|s| {
        (
            s.is_dragging_start || s.focus_start.is_focused(),
            s.is_dragging_end || s.focus_end.is_focused(),
        )
    });
    let start_handle_width = if start_interacting {
        pressed_handle_width
    } else {
        base_handle_width
    };
    let end_handle_width = if end_interacting {
        pressed_handle_width
    } else {
        base_handle_width
    };

    let modifier =
        apply_range_slider_pointer_modifier(args.modifier.clone(), state, args.clone(), start, end);

    let next = (
        args.clone(),
        range_layout,
        start,
        end,
        start_handle_width,
        end_handle_width,
        start_interacting,
        end_interacting,
    );
    let render_data = remember(|| next.clone());
    if render_data.with(|current| current != &next) {
        render_data.set(next);
    }
    compost_ui::layout::layout(RangeSlider {
        args: args.clone(),
        slider,
        start,
        end,
        start_handle_width,
        end_handle_width,
    })
    .modifier(modifier)
    .child(move || {
        let (
            args,
            range_layout,
            start,
            end,
            start_handle_width,
            end_handle_width,
            start_interacting,
            end_interacting,
        ) = render_data.get();
        let scheme = use_context::<MaterialTheme>()
            .map(|theme| theme.get().color_scheme)
            .unwrap_or_else(|| MaterialTheme::default().color_scheme);
        let colors = range_slider_colors(&args, &scheme);

        split_tracks().layout(range_layout.base).colors(colors);
        if args.steps > 0 {
            for fraction in tick_fractions(args.steps) {
                let is_active = fraction >= start && fraction <= end;
                let color = if is_active {
                    colors.active_tick
                } else {
                    colors.inactive_tick
                };
                slider_tick(range_layout.base.stop_indicator_diameter, color);
            }
        }
        if range_layout.base.show_stop_indicator {
            stop_indicator()
                .layout(range_layout.base)
                .colors(colors)
                .count(2);
        }

        let start_thumb_args = RangeSliderThumbProps {
            thumb_layout: range_layout.base,
            handle_width: start_handle_width,
            colors,
            focus: state.with(|s| s.focus_start),
            accessibility: RangeThumbAccessibility {
                key: "range_slider_start_thumb",
                value_label: args.start_value_label.clone().or_else(|| {
                    (args.value_indicator != SliderValueIndicatorVisibility::Hidden)
                        .then(|| format!("{}%", default_value_label(start)))
                }),
                axis: args.axis,
                label: Some(range_thumb_label(&args, true)),
                description: args.accessibility_description.clone(),
                fallback_description: I18N.text("md3-range-start"),
                steps: args.steps,
                disabled: args.disabled,
                value: start,
                min: 0.0,
                max: end,
                keyboard_model: SliderKeyboardModel::Start(keyboard_values),
                space_held: start_space_held,
                on_change: CallbackWith::new(move |new_start: f32| {
                    let on_change = render_data.with(|(args, ..)| args.on_change);
                    if keyboard_values.get().0 != new_start {
                        keyboard_values.with_mut(|value| value.0 = new_start.min(value.1));
                    }
                    on_change.call(keyboard_values.get());
                }),
            },
        };
        range_slider_thumb()
            .thumb_layout(start_thumb_args.thumb_layout)
            .handle_width(start_thumb_args.handle_width)
            .colors(start_thumb_args.colors)
            .focus(start_thumb_args.focus)
            .accessibility(start_thumb_args.accessibility)
            .indicator_optional(args.value_indicator.indicator(
                start_interacting,
                args.disabled,
                || {
                    args.start_value_label
                        .clone()
                        .unwrap_or_else(|| default_value_label(start))
                },
            ));

        let end_thumb_args = RangeSliderThumbProps {
            thumb_layout: range_layout.base,
            handle_width: end_handle_width,
            colors,
            focus: state.with(|s| s.focus_end),
            accessibility: RangeThumbAccessibility {
                key: "range_slider_end_thumb",
                value_label: args.end_value_label.clone().or_else(|| {
                    (args.value_indicator != SliderValueIndicatorVisibility::Hidden)
                        .then(|| format!("{}%", default_value_label(end)))
                }),
                axis: args.axis,
                label: Some(range_thumb_label(&args, false)),
                description: args.accessibility_description.clone(),
                fallback_description: I18N.text("md3-range-end"),
                steps: args.steps,
                disabled: args.disabled,
                value: end,
                min: start,
                max: 1.0,
                keyboard_model: SliderKeyboardModel::End(keyboard_values),
                space_held: end_space_held,
                on_change: CallbackWith::new(move |new_end: f32| {
                    let on_change = render_data.with(|(args, ..)| args.on_change);
                    if keyboard_values.get().1 != new_end {
                        keyboard_values.with_mut(|value| value.1 = new_end.max(value.0));
                    }
                    on_change.call(keyboard_values.get());
                }),
            },
        };
        range_slider_thumb()
            .thumb_layout(end_thumb_args.thumb_layout)
            .handle_width(end_thumb_args.handle_width)
            .colors(end_thumb_args.colors)
            .focus(end_thumb_args.focus)
            .accessibility(end_thumb_args.accessibility)
            .indicator_optional(args.value_indicator.indicator(
                end_interacting,
                args.disabled,
                || {
                    args.end_value_label
                        .clone()
                        .unwrap_or_else(|| default_value_label(end))
                },
            ));
    });
}

#[cfg(test)]
mod tests {
    use compost_ui::testing::UiTest;

    use crate::{column::column, md3::theme::material_theme};

    use super::*;

    #[test]
    fn minimum_touch_target_centers_content_on_rounded_device_pixels() {
        use compost_ui::{PxRect, testing::TestProbe};

        use crate::boxed::boxed;

        let target = TestProbe::<PxRect>::default();
        let content = TestProbe::<PxRect>::default();
        let mut view = UiTest::new()
            .viewport(240, 140)
            .scale_factor(1.25)
            .content(|| {
                let target = target.clone();
                let content = content.clone();
                boxed().children(move || {
                    let target = target.clone();
                    let content = content.clone();
                    boxed()
                        .modifier(
                            Modifier::new()
                                .on_globally_positioned(move |bounds| target.set(bounds))
                                .minimum_interactive_component_size(),
                        )
                        .children(move || {
                            let content = content.clone();
                            boxed().modifier(
                                Modifier::new()
                                    .size(Dp(44.0), Dp(42.4))
                                    .on_globally_positioned(move |bounds| content.set(bounds)),
                            );
                        });
                });
            });
        view.frame();
        assert_eq!(target.get(), PxRect::new(Px(0), Px(0), Px(60), Px(60)));
        assert_eq!(content.get(), PxRect::new(Px(3), Px(4), Px(55), Px(53)));
    }

    #[derive(Clone, Default)]
    struct Settings {
        steps: usize,
        disabled: bool,
        width: Option<f64>,
    }

    #[derive(Clone, Copy, Default)]
    struct FixtureHandles {
        range: Option<State<(f32, f32)>>,
        settings: Option<State<Settings>>,
    }

    struct SliderTestTag(&'static str);

    impl SemanticsModifierNode for SliderTestTag {
        fn apply(
            &self,
            accessibility: &mut AccessibilityNode,
            _handler: &mut Option<AccessibilityActionHandler>,
        ) {
            accessibility.key = Some(self.0.to_string());
        }
    }

    #[compost]
    fn fixture(observed: compost_ui::testing::TestProbe<FixtureHandles>) {
        let settings = remember(Settings::default);
        let range = remember(|| (0.2_f32, 0.8_f32));
        let single = remember(|| 0.5_f32);
        let centered = remember(|| 0.5_f32);
        observed.with_mut(|handles| handles.settings = Some(settings));
        observed.with_mut(|handles| handles.range = Some(range));
        material_theme().child(move || {
            column().children(move || {
                slider(single.get())
                    .modifier(
                        Modifier::new()
                            .width(Dp(settings.with(|settings| settings.width.unwrap_or(280.0))))
                            .push_semantics(SliderTestTag("slider")),
                    )
                    .on_change(move |value| single.set(value))
                    .steps(settings.with(|settings| settings.steps))
                    .disabled(settings.with(|settings| settings.disabled))
                    .accessibility_label("Volume");
                centered_slider(centered.get())
                    .modifier(
                        Modifier::new()
                            .width(Dp(settings.with(|settings| settings.width.unwrap_or(280.0))))
                            .push_semantics(SliderTestTag("centered_slider")),
                    )
                    .on_change(move |value| centered.set(value))
                    .steps(settings.with(|settings| settings.steps))
                    .disabled(settings.with(|settings| settings.disabled))
                    .accessibility_label("Balance");
                range_slider(range.get())
                    .modifier(
                        Modifier::new()
                            .width(Dp(settings.with(|settings| settings.width.unwrap_or(280.0))))
                            .push_semantics(SliderTestTag("range_slider")),
                    )
                    .on_change(move |value| range.set(value))
                    .steps(settings.with(|settings| settings.steps))
                    .disabled(settings.with(|settings| settings.disabled))
                    .accessibility_label("Price interval")
                    .start_accessibility_label("Minimum price")
                    .end_accessibility_label("Maximum price");
            });
        });
    }

    #[test]
    fn sliders_survive_zero_width_and_restore_their_values_and_bounds() {
        let observed = compost_ui::testing::TestProbe::default();
        let mut session = UiTest::new().content(|| {
            fixture(observed.clone());
        });
        session.frame();
        for width in [0.0, 1.0, 3.0, 5.0, 280.0] {
            observed
                .get()
                .settings
                .unwrap()
                .with_mut(|settings| settings.width = Some(width));
            let snapshot = session.frames(1);
            for selector in ["slider", "centered_slider", "range_slider"] {
                assert_eq!(snapshot.node(selector).bounds().width, Dp(width).to_px());
            }
            assert_eq!(observed.get().range.unwrap().get(), (0.2, 0.8));
        }
    }

    #[test]
    fn range_thumb_actions_preserve_the_latest_other_endpoint() {
        let observed = compost_ui::testing::TestProbe::default();
        let mut session = UiTest::new().content(|| fixture(observed.clone()));
        session.frame();
        let range = observed.get().range.expect("range state");
        range.set((0.3, 0.6));
        session.frames(1);
        for (label, expected) in [
            ("Minimum price", (0.35_f32, 0.6_f32)),
            ("Maximum price", (0.35_f32, 0.65_f32)),
        ] {
            let snapshot = session.inspect_accessibility().expect("slider tree");
            let target = snapshot.find(label, Role::Slider).expect("range thumb").0;
            assert!(session.accessibility_action(target, Action::Increment));
            let actual = range.get();
            assert!((actual.0 - expected.0).abs() < 1e-6 && (actual.1 - expected.1).abs() < 1e-6);
            session.frames(1);
        }
        let snapshot = session.inspect_accessibility().expect("slider tree");
        let start = snapshot.find("Minimum price", Role::Slider).unwrap().1;
        let end = snapshot.find("Maximum price", Role::Slider).unwrap().1;
        assert!((start.max_numeric_value().unwrap() - 0.65).abs() < 1e-6);
        assert!((end.min_numeric_value().unwrap() - 0.35).abs() < 1e-6);
    }

    #[test]
    fn changing_steps_updates_actual_actions_and_disabling_removes_them() {
        let observed = compost_ui::testing::TestProbe::default();
        let mut session = UiTest::new().content(|| fixture(observed.clone()));
        session.frame();
        let settings = observed.get().settings.expect("slider settings");
        settings.with_mut(|settings| settings.steps = 3);
        session.frames(1);
        let snapshot = session.inspect_accessibility().expect("slider tree");
        let target = snapshot.find("Minimum price", Role::Slider).unwrap().0;
        assert!(session.accessibility_action(target, Action::Increment));
        assert_eq!(observed.get().range.unwrap().get(), (0.5, 0.75));
        settings.with_mut(|settings| {
            settings.steps = 0;
            settings.disabled = true;
        });
        session.frames(1);
        let snapshot = session.inspect_accessibility().expect("slider tree");
        for label in ["Minimum price", "Maximum price"] {
            let (target, node) = snapshot.find(label, Role::Slider).expect("disabled thumb");
            assert!(node.is_disabled());
            assert!(!node.supports_action(Action::Focus));
            assert!(!node.supports_action(Action::Increment));
            assert!(!node.supports_action(Action::Decrement));
            assert!(!session.accessibility_action(target, Action::Increment));
        }
        assert_eq!(observed.get().range.unwrap().get(), (0.5, 0.75));
    }

    fn check_centered_slider_gaps() {
        let observed = compost_ui::testing::TestProbe::default();
        let mut renderer = UiTest::new()
            .viewport(400, 300)
            .rendered(crate::CompostComponents)
            .content(|| fixture(observed.clone()));
        for frames in [2, 12] {
            renderer.frames(frames);
            let pixels = renderer.read_pixels();
            let pixel = |x: usize, y: usize| &pixels[(y * 400 + x) * 4..(y * 400 + x + 1) * 4];
            let background = pixel(300, 72);
            for y in 65..79 {
                for (left, right) in [(135, 144), (136, 143)] {
                    assert_eq!(pixel(left, y), background, "left gap, {frames} frames");
                    assert_eq!(pixel(right, y), background, "right gap, {frames} frames");
                }
                assert_ne!(pixel(140, y), background, "vertical handle remains visible");
            }
        }
    }

    #[test]
    #[ignore = "requires a native GPU adapter"]
    fn centered_slider_gaps_before_and_after_caching() {
        check_centered_slider_gaps();
    }

    #[test]
    #[ignore = "requires a native GPU adapter"]
    fn published_slider_semantics_keep_distinct_handles_and_current_limits() {
        fn control<'a>(
            tree: &'a compost_ui::accesskit::TreeUpdate,
            label: &str,
        ) -> (
            compost_ui::accesskit::NodeId,
            &'a compost_ui::accesskit::Node,
        ) {
            let (id, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .expect("named control");
            (*id, node)
        }
        let observed = compost_ui::testing::TestProbe::default();
        let mut renderer = UiTest::new()
            .viewport(400, 300)
            .rendered(crate::CompostComponents)
            .content(|| fixture(observed.clone()));
        renderer.frames(2);
        let before = renderer.accessibility_snapshot().unwrap();
        assert_eq!(
            before
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Slider)
                .count(),
            4
        );
        let (start_id, start) = control(&before, "Minimum price");
        let (end_id, end) = control(&before, "Maximum price");
        assert_eq!(start.max_numeric_value(), Some(0.8_f32 as f64));
        assert_eq!(end.min_numeric_value(), Some(0.2_f32 as f64));
        let (_, group) = control(&before, "Price interval");
        assert_eq!(group.role(), Role::Group);
        assert!(!group.is_hidden());
        assert!(group.children().contains(&start_id) && group.children().contains(&end_id));
        observed.get().range.unwrap().set((0.3, 0.6));
        renderer.frames(2);
        let after = renderer.accessibility_snapshot().unwrap();
        let (id, start) = control(&after, "Minimum price");
        assert_eq!(id, start_id);
        assert_eq!(start.max_numeric_value(), Some(0.6_f32 as f64));
        let (id, end) = control(&after, "Maximum price");
        assert_eq!(id, end_id);
        assert_eq!(end.min_numeric_value(), Some(0.3_f32 as f64));
        observed
            .get()
            .settings
            .unwrap()
            .with_mut(|settings| settings.steps = 3);
        renderer.frames(2);
        let stepped = renderer.accessibility_snapshot().unwrap();
        assert_eq!(control(&stepped, "Minimum price").0, start_id);
        assert_eq!(control(&stepped, "Maximum price").0, end_id);
        assert_eq!(
            control(&stepped, "Price interval").1.children(),
            &[start_id, end_id]
        );
        observed
            .get()
            .settings
            .unwrap()
            .with_mut(|settings| settings.disabled = true);
        renderer.frames(2);
        let disabled = renderer.accessibility_snapshot().unwrap();
        for (_, node) in disabled
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == Role::Slider)
        {
            assert!(node.is_disabled());
            assert!(!node.supports_action(Action::Focus));
            assert!(!node.supports_action(Action::Increment));
        }
    }
}
