//! Scrollable viewports driven by a [`ScrollableController`].
//!
//! ## Usage
//!
//! Turn a layout node into a scroll viewport with `Modifier::vertical_scroll`
//! or `Modifier::horizontal_scroll` to display content that overflows its
//! bounds.
pub mod scrollbar;
mod state;
use std::time::Duration;

use compost_foundation::{
    modifier::ModifierExt as _,
    pointer_gestures::{ScrollGestureConfig, detect_scroll_gestures},
    scroll_physics::{ExponentialInertia, ScrollVelocityTracker as FoundationVelocityTracker},
};
use compost_ui::{
    AxisConstraint, BuildModifierNode, Color, ComputedData, Constraint, Dp, LayoutCoordinates,
    LayoutModifier, LayoutModifierChild, LayoutModifierInput, LayoutResult, MeasurementError,
    Modifier, ModifierBuildContext, Px, PxPosition, RenderSlot, ScrollEventSource, State, compost,
    focus::FocusRevealRequest,
    launch_once,
    layout::{MeasureScope, Stack, layout},
    modifier::{FocusModifierExt as _, KeyboardInputModifierNode, ModifierCapabilityExt as _},
    pointer_input::{DownRequirement, PointerWait},
    remember,
    time::Instant,
};

use crate::{
    alignment::Alignment,
    boxed::boxed,
    nested_scroll::{NestedScrollConnection, ScrollDelta, ScrollVelocity},
    pos_misc::is_position_inside_bounds,
};

pub use crate::md3::scrollable::scrollbar::{
    ScrollBarController, ScrollbarDefaults, scrollbar_h, scrollbar_v,
};

pub use state::{ScrollState, remember_scroll_state};

const SCROLL_INERTIA_DECAY_CONSTANT: f32 = 5.0;
const SCROLL_INERTIA_MIN_VELOCITY_DP: f32 = 10.0;
const SCROLL_INERTIA_START_THRESHOLD_DP: f32 = 50.0;
const SCROLL_INERTIA_MAX_VELOCITY_DP: f32 = 6000.0;
const SCROLL_VELOCITY_SAMPLE_WINDOW: Duration = Duration::from_millis(90);
const SCROLL_VELOCITY_IDLE_CUTOFF: Duration = Duration::from_millis(65);

pub(crate) const DEFAULT_SCROLL_SMOOTHING: f32 = 0.75;
const WHEEL_INITIAL_DISTANCE_DP: f64 = 6.0;
const WHEEL_MAX_DURATION_MS: f64 = 100.0;
const WHEEL_MIN_VISIBLE_DELTA: f64 = 0.5;

#[derive(Clone, Copy, PartialEq)]
struct WheelMotion {
    start: f64,
    target: f64,
    first_frame: Option<Instant>,
    duration: Duration,
    restart_at: Option<Instant>,
    input_queued: bool,
}

impl WheelMotion {
    fn begin(
        origin: f64,
        target: f64,
        density: f64,
        first_frame: Option<Instant>,
    ) -> (f64, Option<Self>) {
        let delta = target - origin;
        let threshold = WHEEL_INITIAL_DISTANCE_DP * density;
        if delta == 0.0 {
            return (origin, None);
        }
        let start = if delta.abs() < WHEEL_MIN_VISIBLE_DELTA {
            origin
        } else {
            origin + delta.signum() * delta.abs().min(threshold)
        };
        if start == target {
            return (target, None);
        }
        let millis = ((target - start).abs() / density)
            .round()
            .min(WHEEL_MAX_DURATION_MS);
        let motion = Self {
            start,
            target,
            first_frame,
            duration: Duration::from_millis(millis as u64),
            restart_at: None,
            input_queued: false,
        };
        (start, Some(motion))
    }

    fn advance(&mut self, now: Instant) -> (f64, bool) {
        let start = *self.first_frame.get_or_insert(now);
        let time = now.saturating_duration_since(start);
        if time >= self.duration {
            return (self.target, true);
        }
        let progress = time.as_secs_f64() / self.duration.as_secs_f64();
        (self.start + (self.target - self.start) * progress, false)
    }
}

fn clamp_scroll_coordinate(value: f32, boundary: f32, enabled: bool) -> f32 {
    if !enabled {
        0.0
    } else if value < boundary {
        boundary
    } else if value > 0.0 {
        0.0
    } else {
        value
    }
}

/// Defines the behavior of the scrollbar visibility.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ScrollBarBehavior {
    /// The scrollbar is always visible.
    #[default]
    AlwaysVisible,
    /// The scrollbar is only visible when scrolling.
    AutoHide,
    /// No scrollbar at all.
    Hidden,
}

/// Defines the layout of the scrollbar relative to the scrollable content.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ScrollBarLayout {
    /// The scrollbar is placed alongside the content (takes up space in the
    /// layout).
    #[default]
    Alongside,
    /// The scrollbar is overlaid on top of the content (doesn't take up space).
    Overlay,
}

/// Scroll position and viewport state shared with scroll modifiers.
#[derive(Clone, PartialEq)]
pub struct ScrollableController {
    density: f64,
    viewport_scale: f32,
    viewport_axes: Option<(bool, bool)>,
    selection_viewport: Option<LayoutCoordinates>,
    /// The current position of the child component (for rendering)
    child_position: PxPosition,
    /// The target position of the child component (scrolling destination)
    target_position: PxPosition,
    /// Floating-point target retained between rendered pixel positions.
    target_position_f32: (f32, f32),
    /// Floating-point current position retained between rendered pixel
    /// positions.
    child_position_f32: (f32, f32),
    // Preserve interpolation steps smaller than f32 precision in long
    // virtualized lists.
    animation_position: (f64, f64),
    wheel_motion: [Option<WheelMotion>; 2],
    /// The child component size
    child_size: ComputedData,
    /// The visible area size
    visible_size: ComputedData,
    /// How large the visible area may grow, or how large it is where nothing holds it.
    offered_size: ComputedData,
    /// Optional override for the child size used to clamp scroll extents.
    override_child_size: Option<ComputedData>,
    /// Last frame time for delta time calculation
    last_frame: Option<Instant>,
    /// The state for vertical scrollbar
    scrollbar_state_v: scrollbar::ScrollBarInteractionState,
    /// The state for horizontal scrollbar
    scrollbar_state_h: scrollbar::ScrollBarInteractionState,
    /// Velocity tracking for touch-driven inertia.
    velocity_tracker: Option<FoundationVelocityTracker>,
    /// Active inertia state after a touch release.
    active_inertia: Option<ExponentialInertia>,
    inertia_last_tick: Option<Instant>,
    /// Whether anything other than construction has positioned this viewport.
    ///
    /// Virtualized containers need to tell "this viewport has not been set up
    /// yet" apart from "the viewport sits at the top", because a fresh
    /// viewport and a viewport scrolled back to the top both report a zero
    /// offset.
    positioned: bool,
    scroll_revision: u64,
}

impl Default for ScrollableController {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollableController {
    /// Creates an unscrolled controller.
    pub fn new() -> Self {
        Self {
            density: compost_ui::dp::scale_factor(),
            viewport_scale: 1.0,
            viewport_axes: None,
            selection_viewport: None,
            child_position: PxPosition::ZERO,
            target_position: PxPosition::ZERO,
            target_position_f32: (0.0, 0.0),
            child_position_f32: (0.0, 0.0),
            animation_position: (0.0, 0.0),
            wheel_motion: [None; 2],
            child_size: ComputedData::ZERO,
            visible_size: ComputedData::ZERO,
            offered_size: ComputedData::ZERO,
            override_child_size: None,
            last_frame: None,
            scrollbar_state_v: scrollbar::ScrollBarInteractionState::default(),
            scrollbar_state_h: scrollbar::ScrollBarInteractionState::default(),
            velocity_tracker: None,
            active_inertia: None,
            inertia_last_tick: None,
            positioned: false,
            scroll_revision: 0,
        }
    }

    /// Returns the current child position relative to the scrollable container.
    ///
    /// Values are already clamped.
    pub fn child_position(&self) -> PxPosition {
        self.child_position
    }

    pub(crate) fn selection_scroll_target(&self, pointer: PxPosition) -> Option<PxPosition> {
        let viewport = self.selection_viewport?;
        let local = viewport.local_to_window.inverse_point(pointer);
        let (vertical, horizontal) = self.viewport_axes?;
        let axis = |position: f32, visible: Px, content: Px, offset: f32, enabled: bool| {
            if !enabled {
                return offset;
            }
            let visible = visible.to_f32();
            let overhang = position - position.clamp(0.0, visible);
            let extent = (content.to_f32() - visible).max(0.0);
            (offset - overhang.clamp(-48.0, 48.0)).clamp(-extent, 0.0)
        };
        let target = PxPosition::from_f32_xy(
            axis(
                local.x,
                self.visible_size.width,
                self.child_size.width,
                self.child_position.x,
                horizontal,
            ),
            axis(
                local.y,
                self.visible_size.height,
                self.child_size.height,
                self.child_position.y,
                vertical,
            ),
        );
        (target != self.child_position).then_some(target)
    }

    fn update_viewport_coordinates(&mut self, coordinates: LayoutCoordinates, axes: (bool, bool)) {
        self.viewport_scale = coordinates.local_to_window.scale();
        self.viewport_axes = Some(axes);
        self.selection_viewport = Some(coordinates);
    }

    /// Returns whether this viewport has been positioned by scrolling yet.
    ///
    /// A freshly created controller reports `false`. Any scroll input,
    /// programmatic position or animation marks it as positioned, so
    /// consumers can distinguish an untouched viewport from one that
    /// currently sits at the top.
    pub fn is_positioned(&self) -> bool {
        self.positioned
    }

    /// Returns the currently visible viewport size of the scrollable container.
    pub fn visible_size(&self) -> ComputedData {
        self.visible_size
    }

    /// How much room the container was offered, which short content may leave in part unused.
    pub(crate) fn offered_size(&self) -> ComputedData {
        self.offered_size
    }

    /// Returns how far the current content can scroll along each axis.
    pub fn scroll_extent(&self) -> ComputedData {
        ComputedData {
            width: self
                .child_size
                .width
                .saturating_sub(self.visible_size.width)
                .max(Px::ZERO),
            height: self
                .child_size
                .height
                .saturating_sub(self.visible_size.height)
                .max(Px::ZERO),
        }
    }

    /// Animates to a content origin clamped to the viewport's scrollable bounds.
    pub fn animate_scroll_to(&mut self, position: PxPosition) {
        let extent = self.scroll_extent();
        let target = PxPosition::from_f32_xy(
            position.x.clamp(-extent.width.to_f32(), 0.0),
            position.y.clamp(-extent.height.to_f32(), 0.0),
        );
        if target != self.target_position {
            self.set_target_position(target);
        }
    }

    #[cfg(test)]
    pub(crate) fn set_visible_size_for_test(&mut self, size: ComputedData) {
        self.visible_size = size;
    }

    pub(crate) fn child_size(&self) -> ComputedData {
        self.child_size
    }

    /// Overrides the child size used for scroll extent calculation.
    ///
    /// The new extent is immediately available to scrolling and scrollbars.
    pub fn override_child_size(&mut self, size: ComputedData) {
        self.update_density(compost_ui::dp::scale_factor());
        self.override_child_size = Some(size);
        self.child_size = size;
    }

    pub(crate) fn target_position(&self) -> PxPosition {
        self.target_position
    }

    pub(crate) fn set_target_position(&mut self, target: PxPosition) {
        self.scroll_revision = self.scroll_revision.wrapping_add(1);
        self.update_density(compost_ui::dp::scale_factor());
        self.cancel_inertia();
        self.cancel_wheel_motion();
        self.velocity_tracker = None;
        self.positioned = true;
        self.target_position = target;
        self.target_position_f32 = (target.x, target.y);
    }

    /// Instantly sets the scroll position without animation.
    ///
    /// This is useful for restoring a saved scroll position when remounting
    /// a component.
    pub fn set_scroll_position(&mut self, position: PxPosition) {
        self.scroll_revision = self.scroll_revision.wrapping_add(1);
        self.set_motion_position(position);
    }

    pub(crate) fn scroll_revision(&self) -> u64 {
        self.scroll_revision
    }

    pub(crate) fn set_motion_position(&mut self, position: PxPosition) {
        self.update_density(compost_ui::dp::scale_factor());
        self.cancel_inertia();
        self.cancel_wheel_motion();
        self.velocity_tracker = None;
        self.last_frame = None;
        self.positioned = true;
        self.child_position = position;
        self.target_position = position;
        self.child_position_f32 = (position.x, position.y);
        self.animation_position = (position.x as f64, position.y as f64);
        self.target_position_f32 = (position.x, position.y);
    }

    pub(crate) fn translate_scroll_position(&mut self, delta: PxPosition) {
        // Layout anchoring changes the content origin, not the remaining
        // motion.
        self.child_position = self.child_position + delta;
        self.target_position = self.target_position + delta;
        self.child_position_f32.0 += delta.x;
        self.child_position_f32.1 += delta.y;
        self.target_position_f32.0 += delta.x;
        self.target_position_f32.1 += delta.y;
        self.animation_position.0 += f64::from(delta.x);
        self.animation_position.1 += f64::from(delta.y);
        for (motion, offset) in self.wheel_motion.iter_mut().zip([delta.x, delta.y]) {
            if let Some(motion) = motion {
                let offset = f64::from(offset);
                motion.start += offset;
                motion.target += offset;
            }
        }
    }

    pub(crate) fn update_density(&mut self, density: f64) -> f64 {
        let ratio = density / self.density;
        if density == self.density {
            return 1.0;
        }
        self.density = density;
        self.animation_position.0 *= ratio;
        self.animation_position.1 *= ratio;
        for motion in self.wheel_motion.iter_mut().flatten() {
            motion.start *= ratio;
            motion.target *= ratio;
        }
        self.child_position_f32 = (
            self.animation_position.0 as f32,
            self.animation_position.1 as f32,
        );
        self.target_position_f32.0 = (f64::from(self.target_position_f32.0) * ratio) as f32;
        self.target_position_f32.1 = (f64::from(self.target_position_f32.1) * ratio) as f32;
        self.child_position =
            PxPosition::from_f32_xy(self.child_position_f32.0, self.child_position_f32.1);
        self.target_position =
            PxPosition::from_f32_xy(self.target_position_f32.0, self.target_position_f32.1);
        let scale_size = |size: ComputedData| ComputedData {
            width: Px((f64::from(size.width.0) * ratio) as i32),
            height: Px((f64::from(size.height.0) * ratio) as i32),
        };
        self.child_size = scale_size(self.child_size);
        self.visible_size = scale_size(self.visible_size);
        self.offered_size = scale_size(self.offered_size);
        self.override_child_size = self.override_child_size.map(scale_size);
        if let Some(inertia) = &mut self.active_inertia {
            inertia.position_x *= ratio as f32;
            inertia.position_y *= ratio as f32;
            inertia.velocity_x *= ratio as f32;
            inertia.velocity_y *= ratio as f32;
        }
        // Samples collected in the previous physical units cannot be mixed with
        // new input.
        self.velocity_tracker = None;
        ratio
    }

    fn needs_layout_reconciliation(
        &self,
        child_size: ComputedData,
        visible_size: ComputedData,
        vertical: bool,
        horizontal: bool,
    ) -> bool {
        self.child_size != child_size
            || self.visible_size != visible_size
            || constrain_position(
                self.child_position,
                &child_size,
                &visible_size,
                vertical,
                horizontal,
            ) != self.child_position
            || constrain_position(
                self.target_position,
                &child_size,
                &visible_size,
                vertical,
                horizontal,
            ) != self.target_position
    }

    fn reconcile_layout_extents(
        &mut self,
        child_size: ComputedData,
        visible_size: ComputedData,
        vertical: bool,
        horizontal: bool,
    ) {
        self.child_size = child_size;
        self.visible_size = visible_size;
        let minimum = constrain_position(
            PxPosition::new(Px(i32::MIN), Px(i32::MIN)),
            &child_size,
            &visible_size,
            vertical,
            horizontal,
        );
        self.animation_position.0 = self.animation_position.0.clamp(f64::from(minimum.x), 0.0);
        self.animation_position.1 = self.animation_position.1.clamp(f64::from(minimum.y), 0.0);
        self.child_position_f32 = (
            self.animation_position.0 as f32,
            self.animation_position.1 as f32,
        );
        self.child_position =
            PxPosition::from_f32_xy(self.child_position_f32.0, self.child_position_f32.1);
        self.target_position_f32.0 = self.target_position_f32.0.clamp(minimum.x, 0.0);
        self.target_position_f32.1 = self.target_position_f32.1.clamp(minimum.y, 0.0);
        self.target_position =
            PxPosition::from_f32_xy(self.target_position_f32.0, self.target_position_f32.1);
        for (motion, limit) in self.wheel_motion.iter_mut().zip([minimum.x, minimum.y]) {
            if let Some(motion) = motion {
                let limit = f64::from(limit);
                motion.start = motion.start.clamp(limit, 0.0);
                motion.target = motion.target.clamp(limit, 0.0);
            }
        }
        if let Some(inertia) = &mut self.active_inertia {
            inertia.position_x = inertia.position_x.clamp(minimum.x, 0.0);
            inertia.position_y = inertia.position_y.clamp(minimum.y, 0.0);
        }
        if !self.has_pending_animation_frame() {
            self.last_frame = None;
        }
    }

    pub(crate) fn update_scroll_position(&mut self, now: Instant, smoothing: f32) -> bool {
        if self.wheel_motion.iter().any(Option::is_some) {
            let old = self.child_position;
            self.advance_wheel_motion(now);
            return old != self.child_position;
        }
        let delta_time = self
            .last_frame
            .map(|last| now.saturating_duration_since(last).as_secs_f32())
            .unwrap_or(1.0 / 60.0)
            .clamp(0.0, 0.25);
        self.last_frame = Some(now);
        let old = self.child_position;
        let (target_x, target_y) = self.target_position_f32;
        let (current_x, current_y) = self.animation_position;
        let smoothing = smoothing.clamp(0.0, 0.9999);
        let response = if smoothing == 0.0 {
            f32::INFINITY
        } else {
            -(smoothing).ln() * 60.0
        };
        let factor = if response.is_infinite() {
            1.0
        } else {
            1.0 - (-response * delta_time).exp()
        };
        self.animation_position = (
            current_x + (target_x as f64 - current_x) * factor as f64,
            current_y + (target_y as f64 - current_y) * factor as f64,
        );
        if (target_x as f64 - self.animation_position.0).abs() < 0.01 {
            self.animation_position.0 = target_x as f64;
        }
        if (target_y as f64 - self.animation_position.1).abs() < 0.01 {
            self.animation_position.1 = target_y as f64;
        }
        self.child_position_f32 = (
            self.animation_position.0 as f32,
            self.animation_position.1 as f32,
        );
        self.child_position =
            PxPosition::from_f32_xy(self.child_position_f32.0, self.child_position_f32.1);
        if !self.has_pending_animation_frame() {
            self.last_frame = None;
            self.animation_position = (target_x as f64, target_y as f64);
        }
        if old != self.child_position {
            self.positioned = true;
        }
        old != self.child_position
    }

    fn cancel_inertia(&mut self) {
        self.active_inertia = None;
        self.inertia_last_tick = None;
    }

    fn cancel_wheel_motion(&mut self) {
        if self.wheel_motion.iter().any(Option::is_some) {
            self.wheel_motion = [None; 2];
            self.last_frame = None;
        }
    }

    fn publish_wheel_position(&mut self, position: [f64; 2]) {
        self.animation_position = (position[0], position[1]);
        self.child_position_f32 = (position[0] as f32, position[1] as f32);
        self.child_position =
            PxPosition::from_f32_xy(self.child_position_f32.0, self.child_position_f32.1);
    }

    fn begin_wheel_motion(&mut self, consumed: ScrollDelta, restart_at: [Option<Instant>; 2]) {
        let mut position = [self.animation_position.0, self.animation_position.1];
        for ((((motion, position), target), delta), restart_at) in self
            .wheel_motion
            .iter_mut()
            .zip(position.iter_mut())
            .zip([self.target_position_f32.0, self.target_position_f32.1])
            .zip([consumed.x, consumed.y])
            .zip(restart_at)
        {
            if delta == 0.0 {
                continue;
            }
            if let Some(active) = motion.as_mut().filter(|_| restart_at.is_none()) {
                active.input_queued = true;
                continue;
            }
            (*position, *motion) =
                WheelMotion::begin(*position, f64::from(target), self.density, restart_at);
        }
        self.publish_wheel_position(position);
    }

    fn resume_wheel_retargets(&mut self) -> [Option<Instant>; 2] {
        let mut position = [self.animation_position.0, self.animation_position.1];
        let mut restarted = [None; 2];
        for (((motion, position), target), restarted) in self
            .wheel_motion
            .iter_mut()
            .zip(position.iter_mut())
            .zip([self.target_position_f32.0, self.target_position_f32.1])
            .zip(restarted.iter_mut())
        {
            if let Some(at) = motion.and_then(|motion| motion.restart_at) {
                *restarted = Some(at);
                (*position, *motion) =
                    WheelMotion::begin(*position, f64::from(target), self.density, Some(at));
            }
        }
        if restarted.iter().any(Option::is_some) {
            self.publish_wheel_position(position);
        }
        restarted
    }

    fn advance_wheel_motion(&mut self, now: Instant) {
        // A shared controller can be observed by more than one layout task. A second tick of the
        // same frame must leave a newly queued retarget for the next input/effect phase.
        if self.last_frame == Some(now) {
            return;
        }
        self.last_frame = Some(now);
        self.resume_wheel_retargets();
        let mut position = [self.animation_position.0, self.animation_position.1];
        let mut targets = [self.target_position_f32.0, self.target_position_f32.1];
        for ((motion, position), target) in self
            .wheel_motion
            .iter_mut()
            .zip(position.iter_mut())
            .zip(targets.iter_mut())
        {
            if let Some(current) = motion.as_mut() {
                let (next, finished) = current.advance(now);
                if (next - *position).abs() >= WHEEL_MIN_VISIBLE_DELTA {
                    *position = next;
                }
                if current.input_queued {
                    current.restart_at = Some(now);
                } else if finished {
                    *motion = None;
                    *target = *position as f32;
                }
            }
        }
        self.target_position_f32 = (targets[0], targets[1]);
        self.target_position = PxPosition::from_f32_xy(targets[0], targets[1]);
        self.publish_wheel_position(position);
        if !self.has_pending_animation_frame() {
            self.last_frame = None;
        }
    }

    // Direct-manipulation input starts at the displayed floating-point
    // position, discarding any pending line-wheel animation rather than
    // jumping to it.
    fn apply_input_delta(
        &mut self,
        delta: ScrollDelta,
        source: ScrollEventSource,
        discrete: bool,
        container_size: &ComputedData,
        vertical: bool,
        horizontal: bool,
    ) -> ScrollDelta {
        if delta.x != 0.0 || delta.y != 0.0 {
            self.scroll_revision = self.scroll_revision.wrapping_add(1);
        }
        self.cancel_inertia();
        if source != ScrollEventSource::Touch {
            self.velocity_tracker = None;
        }
        let animate_wheel = source == ScrollEventSource::Wheel && discrete;
        let restart_at = if animate_wheel {
            self.resume_wheel_retargets()
        } else {
            [None; 2]
        };
        if !animate_wheel || self.wheel_motion.iter().all(Option::is_none) {
            self.target_position_f32 = self.child_position_f32;
            self.target_position = self.child_position;
        }
        let consumed = self.apply_scroll_delta(delta, container_size, vertical, horizontal);
        if animate_wheel {
            self.begin_wheel_motion(consumed, restart_at);
        } else {
            self.cancel_wheel_motion();
            self.publish_wheel_position([
                f64::from(self.target_position_f32.0),
                f64::from(self.target_position_f32.1),
            ]);
        }
        consumed
    }
    fn apply_scroll_delta(
        &mut self,
        delta: ScrollDelta,
        container_size: &ComputedData,
        vertical_scrollable: bool,
        horizontal_scrollable: bool,
    ) -> ScrollDelta {
        self.positioned = true;
        let current_target = self.target_position_f32;
        let proposed = (current_target.0 + delta.x, current_target.1 + delta.y);
        let extent_size = self.override_child_size.unwrap_or(self.child_size);
        let constrained_target = constrain_position(
            PxPosition::new(Px::new(i32::MIN), Px::new(i32::MIN)),
            &extent_size,
            container_size,
            vertical_scrollable,
            horizontal_scrollable,
        );
        let constrained = (constrained_target.x, constrained_target.y);
        let next = (
            clamp_scroll_coordinate(proposed.0, constrained.0, horizontal_scrollable),
            clamp_scroll_coordinate(proposed.1, constrained.1, vertical_scrollable),
        );
        self.target_position_f32 = next;
        self.target_position = PxPosition::from_f32_xy(next.0, next.1);
        ScrollDelta::new(next.0 - current_target.0, next.1 - current_target.1)
    }

    fn push_touch_delta(&mut self, now: Instant, dx: f32, dy: f32) {
        let tracker = self.velocity_tracker.get_or_insert_with(|| {
            FoundationVelocityTracker::new(
                now,
                SCROLL_VELOCITY_SAMPLE_WINDOW,
                SCROLL_VELOCITY_IDLE_CUTOFF,
            )
        });
        tracker.push_delta(now, dx, dy);
    }

    fn resolve_touch_velocity(&mut self, now: Instant) -> ScrollVelocity {
        let Some(mut tracker) = self.velocity_tracker.take() else {
            return ScrollVelocity::ZERO;
        };
        if let Some(velocity) = tracker.resolve(now) {
            let density = self.density as f32;
            let speed = velocity.x.hypot(velocity.y);
            if speed.is_finite() && speed > SCROLL_INERTIA_START_THRESHOLD_DP * density {
                let scale = (SCROLL_INERTIA_MAX_VELOCITY_DP * density / speed).min(1.0);
                return ScrollVelocity::new(velocity.x * scale, velocity.y * scale);
            }
        }
        ScrollVelocity::ZERO
    }

    fn start_inertia(&mut self, now: Instant, velocity: ScrollVelocity) {
        if velocity.is_zero() {
            return;
        }
        self.inertia_last_tick = Some(now);
        self.active_inertia = Some(ExponentialInertia::new(
            self.target_position_f32.0,
            self.target_position_f32.1,
            compost_foundation::scroll_physics::ScrollVelocity::new(velocity.x, velocity.y),
            SCROLL_INERTIA_DECAY_CONSTANT,
        ));
    }

    fn has_pending_animation_frame(&self) -> bool {
        self.child_position_f32 != self.target_position_f32
            || self.wheel_motion.iter().any(Option::is_some)
            || self.active_inertia.is_some()
    }
}

pub(crate) fn synchronize_scroll_density(controller: State<ScrollableController>) {
    let density = compost_ui::dp::scale_factor();
    if controller.with(|controller| controller.density != density) {
        controller.with_mut(|controller| {
            controller.update_density(density);
        });
    }
}

async fn run_scroll_frames(controller: State<ScrollableController>, smoothing: f32) {
    loop {
        let advance = |now| {
            controller.with_mut(|value| {
                value.update_scroll_position(now, smoothing);
                value.has_pending_animation_frame()
            })
        };
        let running = if controller.with(|value| value.wheel_motion.iter().any(Option::is_some)) {
            compost_ui::with_input_frame_time(advance).await
        } else {
            compost_ui::with_frame_time(|now| {
                controller.with(|value| value.wheel_motion.iter().any(Option::is_some))
                    || advance(now)
            })
            .await
        };
        if !running {
            break;
        }
    }
}

#[derive(Clone, PartialEq)]
struct ScrollableAlongsideLayout {
    vertical: bool,
    horizontal: bool,
}

impl compost_ui::LayoutPolicy for ScrollableAlongsideLayout {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let mut result = LayoutResult::default();
        let children = input.children();
        let mut final_size = ComputedData::ZERO;
        let child_constraint = input.parent_constraint().without_min();
        let mut content_constraint = Constraint::new(
            input.parent_constraint().width(),
            input.parent_constraint().height(),
        );

        if self.vertical {
            let scrollbar = children[1];
            let size = scrollbar.measure(input, &child_constraint)?;
            content_constraint.width -= size.width;
            final_size.width += size.width;
        }

        if self.horizontal {
            let scrollbar = if self.vertical {
                children[2]
            } else {
                children[1]
            };
            let size = scrollbar.measure(input, &child_constraint)?;
            content_constraint.height -= size.height;
            final_size.height += size.height;
        }

        let content = children[0];
        let content_measurement = content.measure(input, &content_constraint)?;
        final_size.width += content_measurement.width;
        final_size.height += content_measurement.height;

        result.place_child(content, PxPosition::ZERO);
        if self.vertical {
            result.place_child(
                children[1],
                PxPosition::new(content_measurement.width, Px::ZERO),
            );
        }
        if self.horizontal {
            let scrollbar = if self.vertical {
                children[2]
            } else {
                children[1]
            };
            result.place_child(
                scrollbar,
                PxPosition::new(Px::ZERO, content_measurement.height),
            );
        }

        Ok(result.with_size(final_size))
    }
}

struct ScrollLayoutModifierNode {
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
    apply_child_offset: bool,
}

impl PartialEq for ScrollLayoutModifierNode {
    fn eq(&self, other: &Self) -> bool {
        self.controller == other.controller
            && self.vertical == other.vertical
            && self.horizontal == other.horizontal
            && self.apply_child_offset == other.apply_child_offset
    }
}

impl LayoutModifier for ScrollLayoutModifierNode {
    fn pointer_coordinates_in_child(&self) -> bool {
        self.apply_child_offset
    }

    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent = input.layout_input.parent_constraint();
        let mut child_constraint = *parent.as_ref();
        // Virtualized content lays out its own visible window and needs the real
        // upper bound. The viewport itself owns the minimum on a scrolling axis.
        let content_axis = |axis: AxisConstraint| {
            if self.apply_child_offset {
                AxisConstraint::NONE
            } else {
                axis.without_min()
            }
        };
        if self.vertical {
            child_constraint.height = content_axis(child_constraint.height);
        }
        if self.horizontal {
            child_constraint.width = content_axis(child_constraint.width);
        }

        let child_measurement = child.measure(&child_constraint)?;
        let width = parent.width().clamp(child_measurement.width);
        let height = parent.height().clamp(child_measurement.height);
        let computed_data = ComputedData { width, height };
        if input.layout_input.is_intrinsic() {
            return Ok(LayoutResult::new(computed_data));
        }
        let offered = ComputedData {
            width: parent.width().max.unwrap_or(width),
            height: parent.height().max.unwrap_or(height),
        };
        let current_child_position = input.placement(|| {
            if self.controller.with(|c| c.offered_size != offered) {
                self.controller.with_mut(|c| c.offered_size = offered);
            }
            let next_child_size = self
                .controller
                .with(|c| c.override_child_size.unwrap_or(child_measurement));
            if self.controller.with(|c| {
                c.needs_layout_reconciliation(
                    next_child_size,
                    computed_data,
                    self.vertical,
                    self.horizontal,
                )
            }) {
                self.controller.with_mut(|c| {
                    c.reconcile_layout_extents(
                        next_child_size,
                        computed_data,
                        self.vertical,
                        self.horizontal,
                    )
                });
            }
            if self.apply_child_offset {
                let position = self.controller.with(|c| c.child_position());
                PxPosition::new(position.x_px(), position.y_px())
            } else {
                PxPosition::ZERO
            }
        });
        child.place(current_child_position);

        Ok(LayoutResult::new(computed_data))
    }
}

pub(crate) fn apply_scroll_modifier(
    base: Modifier,
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
    moves_content: bool,
) -> Modifier {
    if !(vertical || horizontal) {
        return base;
    }

    base.push_build(ScrollBuild {
        controller,
        vertical,
        horizontal,
        moves_content,
        clips_content: moves_content,
    })
}

/// Scrolls vertically and leaves it to the caller to clip what scrolls.
pub(crate) fn vertical_scroll_unclipped(
    base: Modifier,
    controller: State<ScrollableController>,
) -> Modifier {
    base.push_build(ScrollBuild {
        controller,
        vertical: true,
        horizontal: false,
        moves_content: true,
        clips_content: false,
    })
}

struct ScrollBuild {
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
    moves_content: bool,
    clips_content: bool,
}

impl BuildModifierNode for ScrollBuild {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let Self {
            controller,
            vertical,
            horizontal,
            moves_content,
            clips_content,
        } = *self;
        synchronize_scroll_density(controller);

        let scrollbar_state_v = ScrollBarController::viewport(controller, true);
        let scrollbar_state_h = ScrollBarController::viewport(controller, false);
        if controller.with(|c| c.has_pending_animation_frame()) {
            context.launch(run_scroll_frames(controller, DEFAULT_SCROLL_SMOOTHING));
        }
        let nested_scroll_connection = context.nested_scroll_parent();
        let bring = context
            .callback_with(move |bounds| bring_into_view(controller, bounds, vertical, horizontal));
        let brings = NestedScrollConnection::new()
            .with_parent(nested_scroll_connection.clone())
            .with_bring_into_view_handler(bring);
        let modifier = apply_scrollable_viewport_input_modifier(ScrollableViewportInputArgs {
            base: Modifier::new().nested_scroll(brings),
            controller,
            vertical,
            horizontal,
            scrollbar_behavior: ScrollBarBehavior::Hidden,
            scrollbar_state_v,
            scrollbar_state_h,
            nested_scroll_connection,
        });
        let modifier = modifier.on_layout_coordinates(move |coordinates: LayoutCoordinates| {
            if controller
                .with(|controller| (controller.selection_viewport, controller.viewport_axes))
                != (Some(coordinates), Some((vertical, horizontal)))
            {
                controller.with_mut(|controller| {
                    controller.update_viewport_coordinates(coordinates, (vertical, horizontal));
                });
            }
        });
        let modifier =
            apply_scrollable_focus_reveal_modifier(modifier, controller, vertical, horizontal);
        let clipped = if clips_content {
            modifier.clip_to_bounds()
        } else {
            modifier
        };
        Some(clipped.push_layout(ScrollLayoutModifierNode {
            controller,
            vertical,
            horizontal,
            apply_child_offset: moves_content,
        }))
    }
}

#[compost]
pub(crate) fn scrollable(
    modifier: Option<Modifier>,
    vertical: Option<bool>,
    horizontal: Option<bool>,
    scroll_smoothing: Option<f32>,
    apply_child_offset: Option<bool>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    scrollbar_track_color: Option<Color>,
    scrollbar_thumb_color: Option<Color>,
    scrollbar_thumb_hover_color: Option<Color>,
    scrollbar_layout: Option<ScrollBarLayout>,
    controller: Option<State<ScrollableController>>,
    child: Option<RenderSlot>,
) {
    let vertical = vertical.unwrap_or(false);
    let horizontal = horizontal.unwrap_or(false);
    let scroll_smoothing = scroll_smoothing.unwrap_or(DEFAULT_SCROLL_SMOOTHING);
    let apply_child_offset = apply_child_offset.unwrap_or(true);
    let scrollbar_behavior = scrollbar_behavior.unwrap_or_default();
    let scrollbar_layout = scrollbar_layout.unwrap_or_default();
    let controller = match controller {
        Some(value) => value,
        None => remember(ScrollableController::new),
    };
    let child = child.unwrap_or_else(RenderSlot::empty);
    let modifier = modifier.unwrap_or_else(|| Modifier::new().fill_max_size());

    match scrollbar_layout {
        ScrollBarLayout::Alongside => {
            layout(Stack).modifier(modifier).child(move || {
                scrollable_with_alongside_scrollbar()
                    .controller(controller)
                    .vertical(vertical)
                    .horizontal(horizontal)
                    .scroll_smoothing(scroll_smoothing)
                    .apply_child_offset(apply_child_offset)
                    .scrollbar_behavior(scrollbar_behavior.clone())
                    .scrollbar_track_color_optional(scrollbar_track_color)
                    .scrollbar_thumb_color_optional(scrollbar_thumb_color)
                    .scrollbar_thumb_hover_color_optional(scrollbar_thumb_hover_color)
                    .child_shared(child);
            });
        }
        ScrollBarLayout::Overlay => {
            layout(Stack).modifier(modifier).child(move || {
                scrollable_with_overlay_scrollbar()
                    .controller(controller)
                    .vertical(vertical)
                    .horizontal(horizontal)
                    .scroll_smoothing(scroll_smoothing)
                    .apply_child_offset(apply_child_offset)
                    .scrollbar_behavior(scrollbar_behavior.clone())
                    .scrollbar_track_color_optional(scrollbar_track_color)
                    .scrollbar_thumb_color_optional(scrollbar_thumb_color)
                    .scrollbar_thumb_hover_color_optional(scrollbar_thumb_hover_color)
                    .child_shared(child);
            });
        }
    }
}

#[compost]
fn scrollbar_v_bound(
    controller: Option<State<ScrollableController>>,
    thickness: Option<Dp>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    track_color: Option<Color>,
    thumb_color: Option<Color>,
    thumb_hover_color: Option<Color>,
    scrollbar_controller: Option<ScrollBarController>,
) {
    let controller = controller.expect("scrollbar_v_bound requires controller");
    let scrollbar_behavior = scrollbar_behavior.unwrap_or_default();
    scrollbar_v()
        .thickness_optional(thickness)
        .controller(controller)
        .scrollbar_behavior(scrollbar_behavior)
        .track_color_optional(track_color)
        .thumb_color_optional(thumb_color)
        .thumb_hover_color_optional(thumb_hover_color)
        .scrollbar_controller(
            scrollbar_controller.unwrap_or_else(|| ScrollBarController::viewport(controller, true)),
        );
}

#[compost]
fn scrollbar_h_bound(
    controller: Option<State<ScrollableController>>,
    thickness: Option<Dp>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    track_color: Option<Color>,
    thumb_color: Option<Color>,
    thumb_hover_color: Option<Color>,
    scrollbar_controller: Option<ScrollBarController>,
) {
    let controller = controller.expect("scrollbar_h_bound requires controller");
    let scrollbar_behavior = scrollbar_behavior.unwrap_or_default();
    scrollbar_h()
        .thickness_optional(thickness)
        .controller(controller)
        .scrollbar_behavior(scrollbar_behavior)
        .track_color_optional(track_color)
        .thumb_color_optional(thumb_color)
        .thumb_hover_color_optional(thumb_hover_color)
        .scrollbar_controller(
            scrollbar_controller
                .unwrap_or_else(|| ScrollBarController::viewport(controller, false)),
        );
}

#[compost]
fn scrollable_with_alongside_scrollbar(
    controller: Option<State<ScrollableController>>,
    vertical: Option<bool>,
    horizontal: Option<bool>,
    scroll_smoothing: Option<f32>,
    apply_child_offset: Option<bool>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    scrollbar_track_color: Option<Color>,
    scrollbar_thumb_color: Option<Color>,
    scrollbar_thumb_hover_color: Option<Color>,
    child: Option<RenderSlot>,
) {
    let vertical = vertical.unwrap_or(false);
    let horizontal = horizontal.unwrap_or(false);
    let scroll_smoothing = scroll_smoothing.unwrap_or(DEFAULT_SCROLL_SMOOTHING);
    let apply_child_offset = apply_child_offset.unwrap_or(true);
    let scrollbar_behavior = scrollbar_behavior.unwrap_or_default();
    let controller = controller.expect("scrollable_with_alongside_scrollbar requires controller");
    let child = child.unwrap_or_else(RenderSlot::empty);
    let scrollbar_v_state = ScrollBarController::viewport(controller, true);
    let scrollbar_h_state = ScrollBarController::viewport(controller, false);
    let show_scrollbars = scrollbar_behavior != ScrollBarBehavior::Hidden;

    compost_ui::layout::layout(ScrollableAlongsideLayout {
        vertical: vertical && show_scrollbars,
        horizontal: horizontal && show_scrollbars,
    })
    .child(move || {
        scrollable_viewport()
            .vertical(vertical)
            .horizontal(horizontal)
            .scroll_smoothing(scroll_smoothing)
            .apply_child_offset(apply_child_offset)
            .scrollbar_behavior(scrollbar_behavior.clone())
            .controller(controller)
            .scrollbar_state_v(scrollbar_v_state)
            .scrollbar_state_h(scrollbar_h_state)
            .child_shared(child);

        if vertical && show_scrollbars {
            scrollbar_v_bound()
                .controller(controller)
                .scrollbar_behavior(scrollbar_behavior.clone())
                .thickness(ScrollbarDefaults::THICKNESS)
                .track_color_optional(scrollbar_track_color)
                .thumb_color_optional(scrollbar_thumb_color)
                .thumb_hover_color_optional(scrollbar_thumb_hover_color)
                .scrollbar_controller(scrollbar_v_state);
        }

        if horizontal && show_scrollbars {
            scrollbar_h_bound()
                .controller(controller)
                .scrollbar_behavior(scrollbar_behavior.clone())
                .thickness(ScrollbarDefaults::THICKNESS)
                .track_color_optional(scrollbar_track_color)
                .thumb_color_optional(scrollbar_thumb_color)
                .thumb_hover_color_optional(scrollbar_thumb_hover_color)
                .scrollbar_controller(scrollbar_h_state);
        }
    });
}

#[compost]
fn scrollable_with_overlay_scrollbar(
    controller: Option<State<ScrollableController>>,
    vertical: Option<bool>,
    horizontal: Option<bool>,
    scroll_smoothing: Option<f32>,
    apply_child_offset: Option<bool>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    scrollbar_track_color: Option<Color>,
    scrollbar_thumb_color: Option<Color>,
    scrollbar_thumb_hover_color: Option<Color>,
    child: Option<RenderSlot>,
) {
    let vertical = vertical.unwrap_or(false);
    let horizontal = horizontal.unwrap_or(false);
    let scroll_smoothing = scroll_smoothing.unwrap_or(DEFAULT_SCROLL_SMOOTHING);
    let apply_child_offset = apply_child_offset.unwrap_or(true);
    let scrollbar_behavior = scrollbar_behavior.unwrap_or_default();
    let controller = controller.expect("scrollable_with_overlay_scrollbar requires controller");
    let child = child.unwrap_or_else(RenderSlot::empty);
    let show_scrollbars = scrollbar_behavior != ScrollBarBehavior::Hidden;

    boxed()
        .modifier(Modifier::new().fill_max_size())
        .alignment(Alignment::BottomEnd)
        .children(move || {
            {
                let child = child;
                let scrollbar_v_state = ScrollBarController::viewport(controller, true);
                let scrollbar_h_state = ScrollBarController::viewport(controller, false);
                let scrollbar_behavior = scrollbar_behavior.clone();
                scrollable_viewport()
                    .modifier(Modifier::new().fill_max_size().align(Alignment::TopStart))
                    .vertical(vertical)
                    .horizontal(horizontal)
                    .scroll_smoothing(scroll_smoothing)
                    .apply_child_offset(apply_child_offset)
                    .scrollbar_behavior(scrollbar_behavior.clone())
                    .controller(controller)
                    .scrollbar_state_v(scrollbar_v_state)
                    .scrollbar_state_h(scrollbar_h_state)
                    .child_shared(child);
            };
            {
                let scrollbar_v_state = ScrollBarController::viewport(controller, true);
                let scrollbar_behavior = scrollbar_behavior.clone();
                if vertical && show_scrollbars {
                    scrollbar_v_bound()
                        .controller(controller)
                        .scrollbar_behavior(scrollbar_behavior.clone())
                        .thickness(ScrollbarDefaults::THICKNESS)
                        .track_color_optional(scrollbar_track_color)
                        .thumb_color_optional(scrollbar_thumb_color)
                        .thumb_hover_color_optional(scrollbar_thumb_hover_color)
                        .scrollbar_controller(scrollbar_v_state);
                }
            };
            {
                let scrollbar_h_state = ScrollBarController::viewport(controller, false);
                let scrollbar_behavior = scrollbar_behavior.clone();
                if horizontal && show_scrollbars {
                    scrollbar_h_bound()
                        .controller(controller)
                        .scrollbar_behavior(scrollbar_behavior.clone())
                        .thickness(ScrollbarDefaults::THICKNESS)
                        .track_color_optional(scrollbar_track_color)
                        .thumb_color_optional(scrollbar_thumb_color)
                        .thumb_hover_color_optional(scrollbar_thumb_hover_color)
                        .scrollbar_controller(scrollbar_h_state);
                }
            };
        });
}

struct ScrollSampleConsumption {
    child: ScrollDelta,
    gesture: ScrollDelta,
}

struct ScrollInputTarget<'a> {
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
    viewport: ComputedData,
    connection: Option<&'a NestedScrollConnection>,
    transform: compost_ui::LocalToWindow,
}

impl ScrollInputTarget<'_> {
    fn apply(
        &self,
        event: &mut compost_ui::ScrollEventContent,
        discrete: bool,
    ) -> ScrollSampleConsumption {
        (event.delta_x, event.delta_y) = event.viewport_delta(self.viewport.into());
        event.unit = compost_ui::ScrollDeltaUnit::Pixel;
        let connection = self
            .connection
            .map(|connection| connection.in_space(self.transform));
        let available = ScrollDelta::new(event.delta_x, event.delta_y);
        let pre = connection
            .as_ref()
            .map(|connection| connection.pre_scroll(available, event.source))
            .unwrap_or(ScrollDelta::ZERO);
        let child = self.controller.with_mut(|controller| {
            let consumed = controller.apply_input_delta(
                available - pre,
                event.source,
                discrete,
                &self.viewport,
                self.vertical,
                self.horizontal,
            );
            if discrete && event.source == ScrollEventSource::Wheel {
                let now = compost_ui::time::frame_time();
                for motion in controller.wheel_motion.iter_mut().flatten() {
                    motion.first_frame.get_or_insert(now);
                }
            }
            consumed
        });
        let available_after_child = available - pre - child;
        let post = connection
            .as_ref()
            .map(|connection| connection.post_scroll(child, available_after_child, event.source))
            .unwrap_or(ScrollDelta::ZERO);
        let remaining = available_after_child - post;
        event.delta_x = remaining.x;
        event.delta_y = remaining.y;
        ScrollSampleConsumption {
            child,
            gesture: pre + child + post,
        }
    }
}

struct ScrollbarWheelModifierNode {
    controller: State<ScrollableController>,
    connection: Option<NestedScrollConnection>,
    scrollbar_controller: ScrollBarController,
    behavior: ScrollBarBehavior,
}

impl ScrollbarWheelModifierNode {
    async fn detect(&self, mut scope: compost_ui::PointerInputScope) {
        detect_scroll_gestures(
            &mut scope,
            ScrollGestureConfig::default(),
            |input, change, event| {
                if !input.is_pointer_inside() || event.source != ScrollEventSource::Wheel {
                    return;
                }
                let (viewport_scale, axes) = self
                    .controller
                    .with(|controller| (controller.viewport_scale, controller.viewport_axes));
                let Some(axes) = axes else {
                    return;
                };
                let target = ScrollInputTarget {
                    controller: self.controller,
                    vertical: axes.0,
                    horizontal: axes.1,
                    viewport: self.controller.with(|controller| controller.visible_size()),
                    connection: self.connection.as_ref(),
                    transform: compost_ui::LocalToWindow::new(viewport_scale, PxPosition::ZERO)
                        .expect("Viewport scale is finite and positive"),
                };
                let discrete = change.is_discrete_scroll();
                let to_viewport = input.local_to_window.scale() / viewport_scale;
                if event.unit == compost_ui::ScrollDeltaUnit::Pixel {
                    event.delta_x *= to_viewport;
                    event.delta_y *= to_viewport;
                }
                let consumption = target.apply(event, discrete);
                event.delta_x /= to_viewport;
                event.delta_y /= to_viewport;
                if !consumption.child.is_zero() && self.behavior == ScrollBarBehavior::AutoHide {
                    self.scrollbar_controller.with_mut(|state| {
                        state.scroll_activity = state.scroll_activity.wrapping_add(1);
                        state.should_be_visible = true;
                    });
                }
            },
        )
        .await;
    }
}

struct ScrollableViewportPointerModifierNode {
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
    scrollbar_behavior: ScrollBarBehavior,
    scrollbar_state_v: ScrollBarController,
    scrollbar_state_h: ScrollBarController,
    pointer: std::cell::Cell<Option<compost_ui::PointerId>>,
    nested_scroll_connection: Option<NestedScrollConnection>,
}

struct ScrollableViewportInputArgs {
    base: Modifier,
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
    scrollbar_behavior: ScrollBarBehavior,
    scrollbar_state_v: ScrollBarController,
    scrollbar_state_h: ScrollBarController,
    nested_scroll_connection: Option<NestedScrollConnection>,
}

fn apply_scrollable_viewport_input_modifier(args: ScrollableViewportInputArgs) -> Modifier {
    let ScrollableViewportInputArgs {
        base,
        controller,
        vertical,
        horizontal,
        scrollbar_behavior,
        scrollbar_state_v,
        scrollbar_state_h,
        nested_scroll_connection,
    } = args;
    let key = (
        controller,
        vertical,
        horizontal,
        scrollbar_behavior.clone(),
        nested_scroll_connection.clone(),
    );
    let input = std::rc::Rc::new(ScrollableViewportPointerModifierNode {
        controller,
        vertical,
        horizontal,
        scrollbar_behavior,
        scrollbar_state_v,
        scrollbar_state_h,
        pointer: std::cell::Cell::new(None),
        nested_scroll_connection,
    });
    let lifecycle = input.clone();
    let base = middle_button_autoscroll(base, controller, vertical, horizontal)
        .push_keyboard_input(ScrollNavigation {
            controller,
            vertical,
            horizontal,
        });
    base.pointer_input(key.clone(), move |mut scope| {
        let input = lifecycle.clone();
        async move {
            loop {
                let event = scope
                    .await_pointer_event(compost_ui::PointerEventPass::Main)
                    .await;
                if event.is_cancelled() {
                    return;
                }
                let mut changes: Vec<_> = event
                    .changes
                    .iter()
                    .filter(|change| {
                        !matches!(change.content, compost_ui::CursorEventContent::Scroll(_))
                    })
                    .cloned()
                    .collect();
                input.handle_changes(
                    event.pass,
                    &mut changes,
                    event.cursor_position,
                    ComputedData {
                        width: event.size.width,
                        height: event.size.height,
                    },
                    event.local_to_window,
                );
            }
        }
    })
    .pointer_input(key, move |mut scope| {
        let input = input.clone();
        async move {
            detect_scroll_gestures(
                &mut scope,
                ScrollGestureConfig::default(),
                |event, change, scroll| {
                    let mut change = change.clone();
                    change.content = compost_ui::CursorEventContent::Scroll(scroll.clone());
                    input.handle_changes(
                        event.pass,
                        std::slice::from_mut(&mut change),
                        event.cursor_position,
                        ComputedData {
                            width: event.size.width,
                            height: event.size.height,
                        },
                        event.local_to_window,
                    );
                    if let compost_ui::CursorEventContent::Scroll(remainder) = change.content {
                        *scroll = remainder;
                    }
                },
            )
            .await;
        }
    })
}

struct ScrollNavigation {
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
}

impl KeyboardInputModifierNode for ScrollNavigation {
    fn scroll_navigation_fallback(&self) -> bool {
        true
    }

    fn on_keyboard_input(&self, mut input: compost_ui::KeyboardInput<'_>) {
        use compost_ui::winit::keyboard::{Key, NamedKey};
        if input.key_modifiers.alt_key() || input.key_modifiers.super_key() {
            return;
        }
        let Some(event) = input
            .keyboard_events
            .last()
            .filter(|event| event.state.is_pressed())
        else {
            return;
        };
        let next = self.controller.with(|scroll| {
            let position = scroll.child_position();
            let viewport = scroll.visible_size();
            let child = scroll.child_size();
            let vertical = self.vertical && child.height.0 > viewport.height.0;
            let horizontal = self.horizontal && child.width.0 > viewport.width.0;
            if !vertical && !horizontal {
                return None;
            }
            let (current, extent, page) = if vertical {
                (position.y, child.height.0, viewport.height.0)
            } else {
                (position.x, child.width.0, viewport.width.0)
            };
            let end = (page - extent) as f32;
            let page = page as f32 * 0.9;
            let offset = match event.logical_key {
                Key::Named(NamedKey::PageUp) => current + page,
                Key::Named(NamedKey::PageDown) => current - page,
                Key::Named(NamedKey::Home) => 0.0,
                Key::Named(NamedKey::End) => end,
                _ => return None,
            }
            .clamp(end, 0.0);
            (offset != current).then_some(if vertical {
                PxPosition::from_f32_xy(position.x, offset)
            } else {
                PxPosition::from_f32_xy(offset, position.y)
            })
        });
        if let Some(position) = next {
            self.controller
                .with_mut(|scroll| scroll.set_scroll_position(position));
            input.block_keyboard();
        }
    }
}

fn autoscroll_speed(distance: f32, density: f32) -> f32 {
    let travel = (distance.abs() / density - 4.0).max(0.0);
    -distance.signum() * density * travel * (9.0 + travel * 0.09)
}

fn middle_button_autoscroll(
    modifier: Modifier,
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
) -> Modifier {
    use compost_ui::{
        CursorEventContent, MOUSE_POINTER_ID, PointerEventPass, PressKeyEventType,
        winit::window::CursorIcon,
    };

    modifier.pointer_input(
        (controller, vertical, horizontal),
        move |mut scope| async move {
            let pass = PointerEventPass::Main;
            while let Some(down) = scope
                .await_first_down(
                    pass,
                    Some(PressKeyEventType::Middle),
                    DownRequirement::Unconsumed,
                )
                .await
            {
                let Some(anchor) = down
                    .position
                    .filter(|_| down.change.pointer_id == MOUSE_POINTER_ID)
                else {
                    continue;
                };
                let scrollable = controller.with(|scroll| {
                    let child = scroll.child_size();
                    let viewport = scroll.visible_size();
                    (
                        vertical && child.height.0 > viewport.height.0,
                        horizontal && child.width.0 > viewport.width.0,
                    )
                });
                if scrollable == (false, false) {
                    continue;
                }
                let Some(capture) = scope.capture_mouse(CursorIcon::AllScroll) else {
                    continue;
                };
                down.block_cursor();
                let mut cursor = anchor;
                let mut held = true;
                let mut dragged_while_held = false;
                let mut previous_frame: Option<Instant> = None;
                loop {
                    if capture.is_cancelled() {
                        break;
                    }
                    let density = Dp(1.0).to_pixels_f32();
                    let x = if scrollable.1 {
                        autoscroll_speed(cursor.x - anchor.x, density)
                    } else {
                        0.0
                    };
                    let y = if scrollable.0 {
                        autoscroll_speed(cursor.y - anchor.y, density)
                    } else {
                        0.0
                    };
                    let icon = match (
                        (i32::from(x > 0.0) - i32::from(x < 0.0)),
                        (i32::from(y > 0.0) - i32::from(y < 0.0)),
                    ) {
                        (0, 0) => CursorIcon::AllScroll,
                        (_, 1) if y.abs() >= x.abs() => CursorIcon::NResize,
                        (_, -1) if y.abs() >= x.abs() => CursorIcon::SResize,
                        (1, _) => CursorIcon::WResize,
                        (-1, _) => CursorIcon::EResize,
                        _ => CursorIcon::AllScroll,
                    };
                    capture.set_cursor(icon);
                    let next = if x == 0.0 && y == 0.0 {
                        previous_frame = None;
                        PointerWait::Event(scope.await_pointer_event(pass).await)
                    } else {
                        scope.await_pointer_event_or_frame(pass).await
                    };
                    match next {
                        PointerWait::Event(event) => {
                            if event.is_cancelled() {
                                return;
                            }
                            if capture.is_cancelled() {
                                break;
                            }
                            if let Some(position) = event
                                .changes
                                .iter()
                                .filter(|change| change.pointer_id == MOUSE_POINTER_ID)
                                .find_map(|change| change.position())
                                .or(event.window_cursor_position)
                            {
                                cursor = position;
                            }
                            let moved = (scrollable.1
                                && autoscroll_speed(cursor.x - anchor.x, density) != 0.0)
                                || (scrollable.0
                                    && autoscroll_speed(cursor.y - anchor.y, density) != 0.0);
                            dragged_while_held |= held && moved;
                            if event.changes.iter().any(|change| {
                                matches!(
                                    change.content,
                                    CursorEventContent::Released(PressKeyEventType::Middle)
                                )
                            }) {
                                if dragged_while_held {
                                    break;
                                }
                                held = false;
                            }
                            if event.changes.iter().any(|change| {
                                matches!(change.content, CursorEventContent::Scroll(_))
                            }) {
                                break;
                            }
                            if event.changes.iter().any(|change| {
                                !change.content.is_navigation_button()
                                    && matches!(
                                        change.content,
                                        CursorEventContent::Pressed(_)
                                            | CursorEventContent::Cancelled(_)
                                    )
                            }) {
                                event.block_cursor();
                                break;
                            }
                            if moved && previous_frame.is_none() {
                                previous_frame =
                                    event.changes.iter().map(|change| change.timestamp).max();
                            }
                        }
                        PointerWait::Frame(now) => {
                            let dt = previous_frame.replace(now).map_or(0.0, |previous| {
                                now.saturating_duration_since(previous)
                                    .as_secs_f32()
                                    .min(0.05)
                            });
                            let delta = PxPosition::from_f32_xy(x * dt, y * dt);
                            if delta != PxPosition::ZERO {
                                let next = controller.with(|scroll| {
                                    constrain_position(
                                        scroll.child_position() + delta,
                                        &scroll.child_size(),
                                        &scroll.visible_size(),
                                        vertical,
                                        horizontal,
                                    )
                                });
                                if next != controller.with(|scroll| scroll.child_position()) {
                                    controller.with_mut(|scroll| scroll.set_scroll_position(next));
                                }
                            }
                        }
                    }
                }
            }
        },
    )
}

impl ScrollableViewportPointerModifierNode {
    fn advance_inertia(
        &self,
        now: Instant,
        viewport: &ComputedData,
        transform: compost_ui::LocalToWindow,
    ) {
        let connection = self
            .nested_scroll_connection
            .as_ref()
            .map(|connection| connection.in_space(transform));
        let step = self.controller.with_mut(|controller| {
            let mut inertia = controller.active_inertia.take()?;
            let last = controller.inertia_last_tick.replace(now).unwrap_or(now);
            let displacement = inertia.advance(now.duration_since(last));
            Some((inertia, ScrollDelta::new(displacement.x, displacement.y)))
        });
        let Some((mut inertia, displacement)) = step else {
            return;
        };
        let pre = connection
            .as_ref()
            .map(|connection| connection.pre_scroll(displacement, ScrollEventSource::Touch))
            .unwrap_or(ScrollDelta::ZERO);
        let child = self.controller.with_mut(|controller| {
            controller.apply_input_delta(
                displacement - pre,
                ScrollEventSource::Touch,
                false,
                viewport,
                self.vertical,
                self.horizontal,
            )
        });
        let available = displacement - pre - child;
        let post = connection
            .as_ref()
            .map(|connection| connection.post_scroll(child, available, ScrollEventSource::Touch))
            .unwrap_or(ScrollDelta::ZERO);
        let remaining = available - post;
        // Subtracting large scroll coordinates loses fractional precision;
        // that rounding residue does not indicate a scroll boundary.
        let target = self
            .controller
            .with(|controller| controller.target_position_f32);
        let tolerance_x = (target.0.abs() * f32::EPSILON * 2.0).max(0.001);
        let tolerance_y = (target.1.abs() * f32::EPSILON * 2.0).max(0.001);
        let mut velocity = ScrollVelocity::ZERO;
        if remaining.x.abs() > tolerance_x {
            velocity.x = inertia.velocity_x;
            inertia.velocity_x = 0.0;
        }
        if remaining.y.abs() > tolerance_y {
            velocity.y = inertia.velocity_y;
            inertia.velocity_y = 0.0;
        }
        let stop_speed = self.controller.with(|c| c.density as f32) / transform.scale()
            * SCROLL_INERTIA_MIN_VELOCITY_DP;
        let active =
            inertia.velocity_x.abs() >= stop_speed || inertia.velocity_y.abs() >= stop_speed;
        self.controller.with_mut(|controller| {
            if active {
                controller.active_inertia = Some(inertia);
                controller.inertia_last_tick = Some(now);
            }
        });
        if !active && let Some(connection) = &connection {
            connection.post_fling(velocity);
        }
    }

    fn handle_changes(
        &self,
        pass: compost_ui::PointerEventPass,
        changes: &mut [compost_ui::PointerChange],
        cursor_position_rel: Option<PxPosition>,
        computed_data: ComputedData,
        transform: compost_ui::LocalToWindow,
    ) {
        if pass != compost_ui::PointerEventPass::Main {
            return;
        }
        // Inertia advances with the latest pointer sample or, between samples,
        // with the latest frame observed by the scroll animation task.
        let now = changes
            .iter()
            .map(|change| change.timestamp)
            .max()
            .max(self.controller.with(|c| c.last_frame));
        let connection = self
            .nested_scroll_connection
            .as_ref()
            .map(|connection| connection.in_space(transform));
        let is_cursor_in_component = cursor_position_rel
            .map(|pos| is_position_inside_bounds(computed_data, pos))
            .unwrap_or(false);
        for change in changes {
            let changes = std::slice::from_mut(change);
            let should_handle_scroll = is_cursor_in_component
                || matches!(
                    changes[0].content,
                    compost_ui::CursorEventContent::Scroll(ref scroll)
                        if scroll.source == ScrollEventSource::Touch
                );
            let pressed = is_cursor_in_component
                && self.pointer.get().is_none()
                && matches!(
                    changes[0].content,
                    compost_ui::CursorEventContent::Pressed(compost_ui::PressKeyEventType::Left)
                );
            if pressed {
                self.pointer.set(Some(changes[0].pointer_id));
                self.controller.with_mut(|c| {
                    c.cancel_inertia();
                    c.target_position_f32 = c.child_position_f32;
                    c.target_position = c.child_position;
                    c.velocity_tracker = Some(changes[0].timestamp).map(|start| {
                        FoundationVelocityTracker::new(
                            start,
                            SCROLL_VELOCITY_SAMPLE_WINDOW,
                            SCROLL_VELOCITY_IDLE_CUTOFF,
                        )
                    });
                });
            }

            // Release is intentionally handled after all scroll samples in this
            // frame.
            if should_handle_scroll {
                let discrete = changes[0].is_discrete_scroll();
                let timestamp = changes[0].timestamp;
                if !changes[0].is_consumed()
                    && let compost_ui::CursorEventContent::Scroll(scroll) = &changes[0].content
                    && scroll.source == ScrollEventSource::Touch
                    && (self.vertical && scroll.delta_y != 0.0
                        || self.horizontal && scroll.delta_x != 0.0)
                {
                    changes[0].claim_scroll();
                }
                if !changes[0].is_consumed()
                    && let compost_ui::CursorEventContent::Scroll(scroll_event) =
                        &mut changes[0].content
                {
                    let consumption = ScrollInputTarget {
                        controller: self.controller,
                        vertical: self.vertical,
                        horizontal: self.horizontal,
                        viewport: computed_data,
                        connection: self.nested_scroll_connection.as_ref(),
                        transform,
                    }
                    .apply(scroll_event, discrete);
                    let child_consumed = consumption.child;
                    let gesture_consumed = consumption.gesture;
                    if scroll_event.source == ScrollEventSource::Touch
                        && !gesture_consumed.is_zero()
                    {
                        self.controller.with_mut(|c| {
                            let window = transform.map_vector(PxPosition::from_f32_xy(
                                gesture_consumed.x,
                                gesture_consumed.y,
                            ));
                            c.push_touch_delta(timestamp, window.x, window.y);
                        });
                    }

                    if matches!(self.scrollbar_behavior, ScrollBarBehavior::AutoHide)
                        && !child_consumed.is_zero()
                    {
                        if self.vertical {
                            self.scrollbar_state_v.with_mut(|scrollbar_controller| {
                                scrollbar_controller.scroll_activity =
                                    scrollbar_controller.scroll_activity.wrapping_add(1);
                                scrollbar_controller.should_be_visible = true;
                            });
                        }
                        if self.horizontal {
                            self.scrollbar_state_h.with_mut(|scrollbar_controller| {
                                scrollbar_controller.scroll_activity =
                                    scrollbar_controller.scroll_activity.wrapping_add(1);
                                scrollbar_controller.should_be_visible = true;
                            });
                        }
                    }
                }

                let target = self.controller.with(|c| c.target_position());
                let child_size = self.controller.with(|c| c.child_size());
                let constrained_position = constrain_position(
                    target,
                    &child_size,
                    &computed_data,
                    self.vertical,
                    self.horizontal,
                );
                if target != constrained_position {
                    self.controller
                        .with_mut(|c| c.set_target_position(constrained_position));
                }
            }
            // A captured gesture can end outside the viewport. Resolve only
            // after the last scroll sample, independently of the
            // current hit-test result.
            let cancelled = changes.iter().any(|change| {
                self.pointer.get() == Some(change.pointer_id)
                    && matches!(change.content, compost_ui::CursorEventContent::Cancelled(_))
            });
            if cancelled {
                self.pointer.set(None);
                self.controller.with_mut(|c| {
                    c.velocity_tracker = None;
                    c.cancel_inertia();
                });
                if let Some(connection) = &connection {
                    connection.post_fling(ScrollVelocity::ZERO);
                }
            } else if let Some(release_timestamp) = changes.iter().find_map(|change| {
                (self.pointer.get() == Some(change.pointer_id)
                    && matches!(
                        change.content,
                        compost_ui::CursorEventContent::Released(
                            compost_ui::PressKeyEventType::Left
                        )
                    ))
                .then_some(change.timestamp)
            }) {
                self.pointer.set(None);
                let available_velocity = self
                    .controller
                    .with_mut(|c| c.resolve_touch_velocity(release_timestamp));
                let local = transform.inverse_vector(PxPosition::from_f32_xy(
                    available_velocity.x,
                    available_velocity.y,
                ));
                let available_velocity = ScrollVelocity::new(local.x, local.y);
                let consumed_velocity = connection
                    .as_ref()
                    .map(|connection| connection.pre_fling(available_velocity))
                    .unwrap_or(ScrollVelocity::ZERO);
                self.controller.with_mut(|c| {
                    c.start_inertia(release_timestamp, available_velocity - consumed_velocity)
                });
                if self.controller.with(|c| c.active_inertia.is_none())
                    && let Some(connection) = &connection
                {
                    connection.post_fling(ScrollVelocity::ZERO);
                }
            }
        }
        if let Some(now) = now
            && self.controller.with(|c| c.active_inertia.is_some())
        {
            self.advance_inertia(now, &computed_data, transform);
        }
    }
}

#[compost]
fn scrollable_viewport(
    modifier: Option<Modifier>,
    vertical: Option<bool>,
    horizontal: Option<bool>,
    scroll_smoothing: Option<f32>,
    apply_child_offset: Option<bool>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    controller: Option<State<ScrollableController>>,
    scrollbar_state_v: Option<ScrollBarController>,
    scrollbar_state_h: Option<ScrollBarController>,
    child: Option<RenderSlot>,
) {
    let vertical = vertical.unwrap_or(false);
    let horizontal = horizontal.unwrap_or(false);
    let scroll_smoothing = scroll_smoothing.unwrap_or(DEFAULT_SCROLL_SMOOTHING);
    let apply_child_offset = apply_child_offset.unwrap_or(true);
    let scrollbar_behavior = scrollbar_behavior.unwrap_or_default();
    let controller = controller.expect("scrollable_viewport requires controller");
    let scrollbar_state_v =
        scrollbar_state_v.unwrap_or_else(|| ScrollBarController::viewport(controller, true));
    let scrollbar_state_h =
        scrollbar_state_h.unwrap_or_else(|| ScrollBarController::viewport(controller, false));
    let child = child.unwrap_or_else(RenderSlot::empty);
    scrollable_viewport_motion(controller, scroll_smoothing);
    let nested_scroll_connection = NestedScrollConnection::nearest();
    let modifier = apply_scrollable_viewport_input_modifier(ScrollableViewportInputArgs {
        base: modifier.unwrap_or_default(),
        controller,
        vertical,
        horizontal,
        scrollbar_behavior: scrollbar_behavior.clone(),
        scrollbar_state_v,
        scrollbar_state_h,
        nested_scroll_connection,
    });
    let modifier = modifier.on_layout_coordinates(move |coordinates: LayoutCoordinates| {
        if controller.with(|controller| (controller.selection_viewport, controller.viewport_axes))
            != (Some(coordinates), Some((vertical, horizontal)))
        {
            controller.with_mut(|controller| {
                controller.update_viewport_coordinates(coordinates, (vertical, horizontal));
            });
        }
    });
    let modifier = if vertical || horizontal {
        apply_scrollable_focus_reveal_modifier(modifier, controller, vertical, horizontal)
    } else {
        modifier
    };
    let modifier = modifier
        .clip_to_bounds()
        .push_layout(ScrollLayoutModifierNode {
            controller,
            vertical,
            horizontal,
            apply_child_offset,
        });
    layout(Stack)
        .modifier(modifier)
        .child(move || child.render());
}

#[compost]
fn scrollable_viewport_motion(controller: State<ScrollableController>, smoothing: f32) {
    synchronize_scroll_density(controller);
    if controller.with(|c| c.has_pending_animation_frame()) {
        launch_once(run_scroll_frames(controller, smoothing));
    }
}

fn apply_scrollable_focus_reveal_modifier(
    base: Modifier,
    controller: State<ScrollableController>,
    vertical: bool,
    horizontal: bool,
) -> Modifier {
    base.focus_reveal_handler(move |request: FocusRevealRequest| {
        let target = request.local_target_bounds();
        let viewport = request.local_viewport_bounds();
        let (current_position, child_size, visible_size) =
            controller.with(|c| (c.child_position(), c.child_size(), c.visible_size()));
        let mut desired_position = current_position;

        if horizontal {
            desired_position.x = reveal_axis_position(
                current_position.x,
                target.x,
                target.x + target.width,
                viewport.x,
                viewport.x + viewport.width,
            );
        }

        if vertical {
            desired_position.y = reveal_axis_position(
                current_position.y,
                target.y,
                target.y + target.height,
                viewport.y,
                viewport.y + viewport.height,
            );
        }

        let constrained_position = constrain_position(
            desired_position,
            &child_size,
            &visible_size,
            vertical,
            horizontal,
        );
        if constrained_position == current_position {
            return false;
        }

        controller.with_mut(|c| c.set_motion_position(constrained_position));
        true
    })
}

/// Glides no further than it takes for `bounds` to be seen, and returns where they lie then.
fn bring_into_view(
    controller: State<ScrollableController>,
    bounds: compost_ui::FloatRect,
    vertical: bool,
    horizontal: bool,
) -> compost_ui::FloatRect {
    let Some(viewport) = controller.with(|now| now.selection_viewport) else {
        return bounds;
    };
    let mut local = viewport.local_to_window.inverse_rect(bounds);
    let by = |start: f32, length: f32, room: f32, scrolls: bool| {
        let over = start + length - room;
        if !scrolls || (start >= 0.0 && over <= 0.0) || (start < 0.0 && over > 0.0) {
            0.0
        } else if start.abs() < over.abs() {
            start
        } else {
            over
        }
    };
    let room = viewport.local_size;
    let x = by(local.x, local.width, room.width.to_f32(), horizontal);
    let y = by(local.y, local.height, room.height.to_f32(), vertical);
    if x == 0.0 && y == 0.0 {
        return bounds;
    }
    controller.with_mut(|now| {
        let at = now.child_position();
        now.animate_scroll_to(PxPosition::from_f32_xy(at.x - x, at.y - y));
    });
    local.x -= x;
    local.y -= y;
    viewport.local_to_window.map_rect(local)
}

fn reveal_axis_position(
    current: f32,
    target_start: f32,
    target_end: f32,
    viewport_start: f32,
    viewport_end: f32,
) -> f32 {
    if target_start < viewport_start {
        current + (viewport_start - target_start)
    } else if target_end > viewport_end {
        current - (target_end - viewport_end)
    } else {
        current
    }
}

fn constrain_axis(pos: f32, child_len: Px, container_len: Px) -> f32 {
    let child_len = child_len.0 as f32;
    let container_len = container_len.0 as f32;
    if child_len <= container_len {
        return 0.0;
    }

    if pos > 0.0 {
        0.0
    } else if pos + child_len < container_len {
        container_len - child_len
    } else {
        pos
    }
}

fn constrain_position(
    position: PxPosition,
    child_size: &ComputedData,
    container_size: &ComputedData,
    vertical_scrollable: bool,
    horizontal_scrollable: bool,
) -> PxPosition {
    let x = if horizontal_scrollable {
        constrain_axis(position.x, child_size.width, container_size.width)
    } else {
        0.0
    };

    let y = if vertical_scrollable {
        constrain_axis(position.y, child_size.height, container_size.height)
    } else {
        0.0
    };

    PxPosition::from_f32_xy(x, y)
}

#[cfg(test)]
mod scroll_tests {
    use super::*;
    use crate::animation::test_instant;
    fn controller() -> ScrollableController {
        let mut controller = ScrollableController::new();
        controller.child_size = ComputedData {
            width: Px(100),
            height: Px(2000),
        };
        controller.visible_size = ComputedData {
            width: Px(100),
            height: Px(100),
        };
        controller
    }
    #[test]
    fn extent_reconciliation_preserves_valid_interpolation_and_inertia() {
        let mut scroll = controller();
        scroll.set_scroll_position(PxPosition::from_f32_xy(0.0, -200.5));
        scroll.animation_position.1 = -200.500_000_001;
        scroll.set_target_position(PxPosition::from_f32_xy(0.0, -300.75));
        let now = test_instant(0);
        scroll.start_inertia(now, ScrollVelocity::new(0.0, -120.5));
        scroll.last_frame = Some(test_instant(16_000_000));
        let animation = scroll.animation_position;
        let inertia = scroll.active_inertia;
        let viewport = scroll.visible_size;
        scroll.reconcile_layout_extents(
            ComputedData {
                width: Px(100),
                height: Px(1800),
            },
            viewport,
            true,
            false,
        );
        assert_eq!(scroll.animation_position, animation);
        assert_eq!(scroll.child_position().y, -200.5);
        assert_eq!(scroll.target_position().y, -300.75);
        assert_eq!(scroll.active_inertia, inertia);
        assert_eq!(scroll.inertia_last_tick, Some(now));
        assert_eq!(scroll.last_frame, Some(test_instant(16_000_000)));
        assert!(scroll.has_pending_animation_frame());
    }

    #[test]
    fn override_extent_reconciliation_clamps_disabled_axis_and_preserves_boundary_velocity() {
        let mut scroll = controller();
        scroll.set_scroll_position(PxPosition::from_f32_xy(-12.25, -1500.5));
        scroll.set_target_position(PxPosition::from_f32_xy(-30.75, -1900.25));
        let now = test_instant(0);
        scroll.start_inertia(now, ScrollVelocity::new(-40.0, -120.5));
        scroll.override_child_size(ComputedData {
            width: Px(100),
            height: Px(800),
        });
        let (child, viewport) = (scroll.child_size, scroll.visible_size);
        assert!(
            scroll.needs_layout_reconciliation(child, viewport, true, false),
            "An already-published virtual extent must still invalidate out-of-range offsets"
        );
        scroll.reconcile_layout_extents(child, viewport, true, false);
        assert_eq!(
            scroll.child_position(),
            PxPosition::from_f32_xy(0.0, -700.0)
        );
        assert_eq!(
            scroll.target_position(),
            PxPosition::from_f32_xy(0.0, -700.0)
        );
        assert_eq!(scroll.animation_position, (0.0, -700.0));
        let inertia = scroll
            .active_inertia
            .expect("Boundary velocity remains available for nested dispatch");
        assert_eq!((inertia.position_x, inertia.position_y), (0.0, -700.0));
        assert_eq!((inertia.velocity_x, inertia.velocity_y), (-40.0, -120.5));
        assert_eq!(scroll.inertia_last_tick, Some(now));
        assert!(!scroll.needs_layout_reconciliation(child, viewport, true, false));
    }

    #[test]
    fn pixel_input_accumulates_subpixels_without_smoothing() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        for _ in 0..20 {
            controller.apply_input_delta(
                ScrollDelta::new(0.0, -0.1),
                ScrollEventSource::Wheel,
                false,
                &viewport,
                true,
                false,
            );
        }
        assert!((controller.child_position_f32.1 + 2.0).abs() < 0.0001);
        assert!(!controller.has_pending_animation_frame());
    }
    #[test]
    fn smoothing_does_not_snap_when_one_frame_rounds_to_same_pixel() {
        let mut controller = controller();
        controller.set_target_position(PxPosition::new(Px(0), Px(-100)));
        controller.last_frame = Some(test_instant(0));
        controller.update_scroll_position(test_instant(1_000_000), 0.99);
        assert!(controller.child_position_f32.1 > -1.0);
        assert!(controller.has_pending_animation_frame());
        for frame in 1..2000 {
            controller.update_scroll_position(test_instant(frame * 16_666_667), 0.99);
        }
        assert!(!controller.has_pending_animation_frame());
        assert_eq!(controller.child_position.y, -100.0);
    }

    #[test]
    fn translating_layout_origin_preserves_smoothing_and_idle_state() {
        let mut original = controller();
        original.set_scroll_position(PxPosition::from_f32_xy(-100.25, -200.5));
        original.set_target_position(PxPosition::from_f32_xy(-300.25, -500.5));
        original.update_scroll_position(test_instant(16_666_667), 0.75);
        let mut translated = original.clone();
        let delta = PxPosition::new(Px(-80), Px(-120));
        translated.translate_scroll_position(delta);
        for frame in 2..100 {
            original.update_scroll_position(test_instant(frame * 16_666_667), 0.75);
            translated.update_scroll_position(test_instant(frame * 16_666_667), 0.75);
            let expected = original.child_position() + delta;
            let actual = translated.child_position();
            assert!((actual.x - expected.x).abs() < 0.0001);
            assert!((actual.y - expected.y).abs() < 0.0001);
            assert_eq!(
                translated.has_pending_animation_frame(),
                original.has_pending_animation_frame()
            );
        }
        assert_eq!(
            translated.child_position(),
            PxPosition::from_f32_xy(-380.25, -620.5)
        );
        translated.translate_scroll_position(PxPosition::new(Px(80), Px(120)));
        assert_eq!(translated.child_position(), original.child_position());
        assert!(!translated.has_pending_animation_frame());
    }

    #[test]
    fn density_changes_scale_animation_distance_and_inertial_motion() {
        let mut original = controller();
        original.set_scroll_position(PxPosition::from_f32_xy(-100.25, -200.5));
        original.set_target_position(PxPosition::from_f32_xy(-300.25, -500.5));
        original.update_scroll_position(test_instant(16_666_667), 0.75);
        let now = test_instant(0);
        original.start_inertia(now, ScrollVelocity::new(120.0, -240.0));
        let mut scaled = original.clone();
        scaled.update_density(original.density * 1.5);
        assert_eq!(scaled.last_frame, original.last_frame);
        assert_eq!(scaled.inertia_last_tick, Some(now));
        assert_eq!(
            scaled.target_position(),
            PxPosition::from_f32_xy(-450.375, -750.75)
        );
        let remaining = original.target_position().y - original.child_position().y;
        let scaled_remaining = scaled.target_position().y - scaled.child_position().y;
        assert!((scaled_remaining - remaining * 1.5).abs() < 0.0001);
        let mut original_motion = original.active_inertia.expect("active inertia");
        let motion = scaled.active_inertia.as_mut().expect("scaled inertia");
        assert_eq!(motion.velocity_x, 180.0);
        assert_eq!(motion.velocity_y, -360.0);
        let before = original_motion.advance(Duration::from_millis(32));
        let after = motion.advance(Duration::from_millis(32));
        assert!((after.x - before.x * 1.5).abs() < 0.0001);
        assert!((after.y - before.y * 1.5).abs() < 0.0001);
        scaled.update_density(original.density);
        assert_eq!(scaled.child_position(), original.child_position());
        assert_eq!(scaled.target_position(), original.target_position());
        assert!(scaled.has_pending_animation_frame());
    }

    #[test]
    fn large_virtual_offsets_reach_the_target_and_stop_the_animation_clock() {
        for smoothing in [0.75, 0.99] {
            let mut controller = controller();
            controller.set_scroll_position(PxPosition::from_f32_xy(-765_072.0, -1_250_500.0));
            let target = PxPosition::from_f32_xy(-765_576.0, -1_251_004.0);
            controller.set_target_position(target);
            for frame in 1..2000 {
                controller.update_scroll_position(test_instant(frame * 16_666_667), smoothing);
            }
            assert_eq!(controller.child_position(), target);
            assert!(!controller.has_pending_animation_frame());
        }
    }

    #[test]
    fn overridden_child_extent_allows_scrolling_past_measured_child() {
        let mut controller = controller();
        controller.child_size.height = controller.visible_size.height;
        controller.override_child_size(ComputedData {
            width: controller.child_size.width,
            height: Px(2000),
        });
        let viewport = controller.visible_size;
        controller.apply_input_delta(
            ScrollDelta::new(0.0, -300.0),
            ScrollEventSource::Wheel,
            true,
            &viewport,
            true,
            false,
        );
        assert!(controller.target_position.y < 0.0);
    }
    #[test]
    fn touch_and_programmatic_position_interrupt_inertia() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        let now = test_instant(0);
        controller.start_inertia(now, ScrollVelocity::new(0.0, -1000.0));
        controller.apply_input_delta(
            ScrollDelta::new(0.0, -2.0),
            ScrollEventSource::Touch,
            false,
            &viewport,
            true,
            false,
        );
        assert!(controller.active_inertia.is_none());
        controller.start_inertia(now, ScrollVelocity::new(0.0, -1000.0));
        controller.set_scroll_position(PxPosition::ZERO);
        assert!(!controller.has_pending_animation_frame());
    }
    #[test]
    fn holding_still_does_not_start_inertia_and_release_has_no_velocity() {
        let mut controller = controller();
        let now = test_instant(0);
        controller.push_touch_delta(now, 0.0, -10.0);
        controller.push_touch_delta(now + Duration::from_millis(10), 0.0, -10.0);
        assert!(controller.active_inertia.is_none());
        assert!(
            controller
                .resolve_touch_velocity(now + Duration::from_millis(100))
                .is_zero()
        );
    }

    #[test]
    fn fling_launch_threshold_and_cap_use_the_same_logical_speed_at_each_density() {
        let start = test_instant(0);
        let sample = start + Duration::from_millis(10);
        for density in [1.0, 3.0] {
            let mut controller = controller();
            controller.update_density(density);
            controller.push_touch_delta(start, 0.0, 0.0);
            controller.push_touch_delta(sample, 0.0, -0.4 * density as f32);
            assert!(controller.resolve_touch_velocity(sample).is_zero());

            controller.push_touch_delta(start, 0.0, 0.0);
            controller.push_touch_delta(sample, 0.0, -100.0 * density as f32);
            let logical = controller.resolve_touch_velocity(sample).y / density as f32;
            assert!(
                (logical + 6000.0).abs() < 0.01,
                "Logical fling speed: {logical}"
            );
        }
    }

    #[test]
    fn line_wheel_steps_reach_the_top_from_the_bottom() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        controller.set_scroll_position(PxPosition::new(Px(0), Px(-1900)));
        let mut frame = 0u64;
        let mut steps = 0;
        while controller.child_position.y != 0.0 && steps < 200 {
            controller.apply_input_delta(
                ScrollDelta::new(0.0, 40.0),
                ScrollEventSource::Wheel,
                true,
                &viewport,
                true,
                false,
            );
            steps += 1;
            for _ in 0..30 {
                frame += 1;
                controller.update_scroll_position(
                    test_instant(frame * 16_666_667),
                    DEFAULT_SCROLL_SMOOTHING,
                );
            }
        }
        assert_eq!(
            controller.child_position.y,
            0.0,
            "steps={steps} current={:?} target={:?} target_f32={:?} pending={}",
            controller.child_position,
            controller.target_position,
            controller.target_position_f32,
            controller.has_pending_animation_frame()
        );
    }

    #[test]
    fn pixel_overshoot_reaches_the_top_from_the_bottom() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        controller.set_scroll_position(PxPosition::new(Px(0), Px(-1900)));
        controller.apply_input_delta(
            ScrollDelta::new(0.0, 1900.5),
            ScrollEventSource::Wheel,
            true,
            &viewport,
            true,
            false,
        );
        for frame in 1..=60u64 {
            controller
                .update_scroll_position(test_instant(frame * 16_666_667), DEFAULT_SCROLL_SMOOTHING);
        }
        assert_eq!(
            controller.child_position.y, 0.0,
            "current={:?}",
            controller.child_position
        );
        assert!(!controller.has_pending_animation_frame());
    }

    #[test]
    fn discrete_wheel_notch_eases_towards_its_target() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        controller.apply_input_delta(
            ScrollDelta::new(0.0, -120.0),
            ScrollEventSource::Wheel,
            true,
            &viewport,
            true,
            false,
        );
        assert_eq!(controller.child_position.y, -6.0);
        assert!(controller.has_pending_animation_frame());

        for (elapsed_ms, expected) in [
            (0_u64, -6.0),
            (25, -34.5),
            (50, -63.0),
            (75, -91.5),
            (100, -120.0),
        ] {
            controller.update_scroll_position(
                test_instant((elapsed_ms + 16) * 1_000_000),
                DEFAULT_SCROLL_SMOOTHING,
            );
            assert_eq!(controller.child_position.y, expected, "{elapsed_ms} ms");
        }
        assert!(!controller.has_pending_animation_frame());
    }

    #[test]
    fn a_repeated_frame_tick_leaves_the_wheel_retarget_for_the_next_phase() {
        let mut scroll = controller();
        let viewport = scroll.visible_size;
        let apply = |scroll: &mut ScrollableController| {
            scroll.apply_input_delta(
                ScrollDelta::new(0.0, -120.0),
                ScrollEventSource::Wheel,
                true,
                &viewport,
                true,
                false,
            );
        };
        apply(&mut scroll);
        scroll.update_scroll_position(test_instant(16_000_000), DEFAULT_SCROLL_SMOOTHING);
        apply(&mut scroll);
        for _ in 0..2 {
            scroll.update_scroll_position(test_instant(32_000_000), DEFAULT_SCROLL_SMOOTHING);
            assert!((scroll.child_position().y + 24.24).abs() < 0.001);
        }
        scroll.update_scroll_position(test_instant(48_000_000), DEFAULT_SCROLL_SMOOTHING);
        assert!((scroll.child_position().y + 63.8016).abs() < 0.001);
    }

    #[test]
    fn a_fractional_anchor_translation_preserves_discrete_wheel_timing() {
        let mut scroll = controller();
        let viewport = scroll.visible_size;
        scroll.apply_input_delta(
            ScrollDelta::new(0.0, -120.3),
            ScrollEventSource::Wheel,
            true,
            &viewport,
            true,
            false,
        );
        scroll.update_scroll_position(test_instant(16_000_000), DEFAULT_SCROLL_SMOOTHING);
        scroll.translate_scroll_position(PxPosition::from_f32_xy(0.0, 0.3));
        for (elapsed_ms, expected) in [(25_u64, -34.275), (50, -62.85)] {
            scroll.update_scroll_position(
                test_instant((elapsed_ms + 16) * 1_000_000),
                DEFAULT_SCROLL_SMOOTHING,
            );
            assert!((scroll.child_position().y - expected).abs() < 0.001);
        }
    }

    #[test]
    fn wheel_animation_accumulates_samples_and_restarts_from_the_current_frame() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        let apply = |controller: &mut ScrollableController, y| {
            controller.apply_input_delta(
                ScrollDelta::new(0.0, y),
                ScrollEventSource::Wheel,
                true,
                &viewport,
                true,
                false,
            )
        };
        let tick = |controller: &mut ScrollableController, millis: u64| {
            controller
                .update_scroll_position(test_instant(millis * 1_000_000), DEFAULT_SCROLL_SMOOTHING);
            controller.resume_wheel_retargets();
        };

        assert_eq!(apply(&mut controller, -120.0).y, -120.0);
        assert_eq!(apply(&mut controller, 40.0).y, 40.0);
        assert_eq!(controller.child_position.y, -6.0);
        tick(&mut controller, 16);
        assert_eq!(controller.child_position.y, -12.0);
        assert_eq!(apply(&mut controller, -40.0).y, -40.0);
        assert_eq!(controller.child_position.y, -12.0);
        tick(&mut controller, 36);
        assert_eq!(controller.child_position.y, -38.0);
        tick(&mut controller, 37);
        assert_eq!(controller.child_position.y, -39.0);
        tick(&mut controller, 124);
        assert_eq!(controller.child_position.y, -120.0);
        assert!(!controller.has_pending_animation_frame());
    }

    #[test]
    fn successive_wheel_notches_keep_all_twelve_steps_in_a_scaled_lazy_viewport() {
        use compost_ui::{MOUSE_POINTER_ID, ScrollDeltaUnit, ScrollEventContent, testing::UiTest};

        use crate::{
            md3::{lazy_list::lazy_column, theme::material_theme},
            spacer::spacer,
        };

        let ui = UiTest::new().viewport(540, 868).scale_factor(1.5);
        let viewport = ui.state(ScrollableController::new());
        let mut ui = ui.content(|| {
            material_theme().child(move || {
                lazy_column()
                    .modifier(Modifier::new().fill_max_size())
                    .viewport_controller(viewport)
                    .estimated_item_size(Dp(24.0))
                    .scrollbar_behavior(ScrollBarBehavior::Hidden)
                    .items(256, |_| {
                        spacer().modifier(Modifier::new().fill_max_width().height(Dp(24.0)));
                    });
            });
        });
        ui.frames(24);
        let point = PxPosition::from_f32_xy(220.0, 600.0);
        ui.pointer_move(MOUSE_POINTER_ID, point);
        ui.frames(24);
        assert_eq!(
            ui.run(|| viewport.with(|v| v.visible_size().height)),
            Px(868)
        );

        let reference = [9, 34, 77, 102, 145, 170, 213, 238, 281, 306, 349, 375];
        for direction in [-1.0, 1.0] {
            for step in 1..=12 {
                ui.pointer_scroll_event(
                    MOUSE_POINTER_ID,
                    point,
                    ScrollEventContent {
                        delta_x: 0.0,
                        delta_y: direction,
                        unit: ScrollDeltaUnit::Line,
                        source: ScrollEventSource::Wheel,
                    },
                );
                ui.frames(1);
                let expected = if direction < 0.0 {
                    -43.4 * step as f32
                } else {
                    -43.4 * (12 - step) as f32
                };
                let actual = ui.run(|| viewport.with(|v| v.target_position().y));
                assert!(
                    (actual - expected).abs() < 0.011,
                    "notch {step}, direction {direction}: {actual} vs {expected}"
                );
                let position = ui.run(|| viewport.with(|v| v.child_position().y));
                let displacement = if direction < 0.0 {
                    -position
                } else {
                    520.8 + position
                };
                assert_eq!(
                    displacement.round() as i32,
                    reference[step - 1],
                    "displayed notch {step}, direction {direction}"
                );
            }
            ui.frames(36);
            let expected = if direction < 0.0 { -520.8 } else { 0.0 };
            let actual = ui.run(|| viewport.with(|v| v.child_position().y));
            assert!(
                (actual - expected).abs() < 0.011,
                "settled direction {direction}: {actual} vs {expected}"
            );
        }
    }

    #[test]
    fn continuous_trackpad_delta_keeps_tracking_directly() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        controller.apply_input_delta(
            ScrollDelta::new(0.0, -80.0),
            ScrollEventSource::Wheel,
            false,
            &viewport,
            true,
            false,
        );
        assert_eq!(controller.child_position.y, -80.0);
        assert!(!controller.has_pending_animation_frame());
    }

    #[test]
    fn fresh_viewport_is_not_positioned_until_it_scrolls() {
        let controller = controller();
        assert!(!controller.is_positioned());
    }

    #[test]
    fn viewport_stays_positioned_after_scrolling_back_to_the_top() {
        let mut controller = controller();
        let viewport = controller.visible_size;
        controller.apply_input_delta(
            ScrollDelta::new(0.0, -500.0),
            ScrollEventSource::Wheel,
            true,
            &viewport,
            true,
            false,
        );
        let mut frame = 0u64;
        for _ in 0..40 {
            frame += 1;
            controller
                .update_scroll_position(test_instant(frame * 16_666_667), DEFAULT_SCROLL_SMOOTHING);
        }
        assert!(controller.is_positioned());
        assert_eq!(controller.child_position.y, -500.0);
        controller.apply_input_delta(
            ScrollDelta::new(0.0, 500.0),
            ScrollEventSource::Wheel,
            true,
            &viewport,
            true,
            false,
        );
        for _ in 0..40 {
            frame += 1;
            controller
                .update_scroll_position(test_instant(frame * 16_666_667), DEFAULT_SCROLL_SMOOTHING);
        }
        assert_eq!(controller.child_position(), PxPosition::ZERO);
        assert!(
            controller.is_positioned(),
            "a viewport at the top must not look like a fresh one"
        );
    }

    mod scroll_modifier_api {
        use crate::md3::modifier::ModifierExt as _;

        use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
        use compost_ui::{
            Dp, LayoutCoordinates, Modifier, Px, PxPosition, State, compost, layout::layout,
            modifier::FocusModifierExt as _, remember, testing::UiTest,
        };

        use crate::{column::column, spacer::spacer};

        use super::ScrollableController;

        #[compost]
        fn scroll_modifier_case(
            output: compost_ui::testing::TestProbe<Option<State<ScrollableController>>>,
            positioned_y: Option<compost_ui::testing::TestProbe<f32>>,
        ) {
            let controller = remember(ScrollableController::new);
            output.set(Some(controller));
            layout(compost_ui::layout::Stack)
                .modifier(Modifier::new().vertical_scroll(controller))
                .child(move || {
                    let positioned_y = positioned_y.clone();
                    column().children(move || {
                        let modifier = Modifier::new().height(Dp(400.0)).semantics(SemanticsArgs {
                            test_tag: Some("inner".to_string()),
                            ..SemanticsArgs::clear()
                        });
                        let modifier = if let Some(positioned_y) = positioned_y.clone() {
                            modifier.on_layout_coordinates(move |coords: LayoutCoordinates| {
                                positioned_y.set(coords.window_bounds().y);
                            })
                        } else {
                            modifier
                        };
                        spacer().modifier(modifier);
                    });
                });
        }

        /// Shows 400 dp of something that is no taller than its room, as a drawing of rows is.
        #[compost]
        fn scrollable_modifier_case(
            output: compost_ui::testing::TestProbe<Option<State<ScrollableController>>>,
        ) {
            let controller = remember(ScrollableController::new);
            output.set(Some(controller));
            controller.with_mut(|controller| {
                controller.override_child_size(compost_ui::ComputedData {
                    width: Px(100),
                    height: Px(400),
                });
            });
            layout(compost_ui::layout::Stack)
                .modifier(Modifier::new().scrollable(controller, true, false))
                .child(|| {
                    let tag = SemanticsArgs {
                        test_tag: Some("inner".to_string()),
                        ..SemanticsArgs::clear()
                    };
                    let size = Modifier::new().size(Dp(100.0), Dp(100.0));
                    spacer().modifier(size.semantics(tag));
                });
        }

        #[test]
        fn a_scrollable_node_moves_its_controller_and_leaves_its_content() {
            let output = compost_ui::testing::TestProbe::default();
            let mut session = UiTest::new()
                .content(|| scrollable_modifier_case(output.clone()))
                .viewport(100, 100);
            session.frames(2);
            let at = PxPosition::new(Px(50), Px(50));
            session.pointer_move(compost_ui::MOUSE_POINTER_ID, at);
            session.pointer_scroll(compost_ui::MOUSE_POINTER_ID, at, 0.0, -80.0);
            let snapshot = session.frames(60);
            let controller = output.get().expect("scroll controller");
            let position = session.run(|| controller.with(|c| c.child_position().y));
            assert!((-300.0..0.0).contains(&position), "{position}");
            snapshot.node("inner").y(0);
        }

        #[test]
        fn cached_viewport_publishes_updated_scroll_extent() {
            let output = compost_ui::testing::TestProbe::default();
            let mut session = UiTest::new()
                .content(|| scroll_modifier_case(output.clone()))
                .viewport(100, 100);
            session.frame();
            let controller = output.get().expect("scroll controller");
            controller.with_mut(|c| {
                c.override_child_size(compost_ui::ComputedData {
                    width: Px(100),
                    height: Px(400),
                });
            });
            session.frames(1);
            controller.with_mut(|c| {
                c.override_child_size(compost_ui::ComputedData {
                    width: Px(100),
                    height: Px(800),
                });
            });
            session.frames(1);
            assert_eq!(controller.with(|c| c.child_size().height), Px(800));
            controller.with_mut(|c| c.set_scroll_position(PxPosition::new(Px(0), Px(-650))));
            let snapshot = session.frames(1);
            snapshot.node("inner").y(-650);
        }

        #[test]
        fn vertical_scroll_modifier_reapplies_offset() {
            let output = compost_ui::testing::TestProbe::default();
            let mut session = UiTest::new()
                .content(|| scroll_modifier_case(output.clone()))
                .viewport(100, 100);
            let snapshot = session.frame();
            snapshot.node("inner").y(0);

            let controller = output.get().expect("scroll controller");
            controller.with_mut(|c| {
                c.set_scroll_position(PxPosition::new(Px(0), Px(-40)));
            });

            let snapshot = session.frames(1);
            snapshot.node("inner").y(-40);
        }

        #[test]
        fn vertical_scroll_places_whole_pixels_and_preserves_fractional_motion() {
            let output = compost_ui::testing::TestProbe::default();
            let positioned_y = compost_ui::testing::TestProbe::default();
            let mut session = UiTest::new()
                .content(|| scroll_modifier_case(output.clone()).positioned_y(positioned_y.clone()))
                .viewport(100, 100);
            session.frame();
            let controller = output.get().expect("scroll controller");

            for (position, displayed_y) in [(-0.4, 0.0), (-0.6, -1.0), (-1.6, -2.0)] {
                session.run(|| {
                    controller.with_mut(|controller| {
                        controller.set_scroll_position(PxPosition::from_f32_xy(0.0, position));
                    });
                });
                session.frame();
                assert_eq!(positioned_y.get(), displayed_y);
                assert_eq!(
                    session.run(|| controller.with(|c| c.child_position().y)),
                    position
                );
            }
        }
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "scrollable_focus_tests.rs"]
mod focus_tests;

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "scrollable_tap_tests.rs"]
mod tap_tests;

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "scrollable_extent_tests.rs"]
mod extent_tests;
