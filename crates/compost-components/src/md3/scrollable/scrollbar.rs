//! Scrollbar components for scrollable viewports.
//!
//! ## Usage
//!
//! Show and drag scroll thumbs beside overflowing content.

use std::time::Duration;

use compost_foundation::{
    modifier::ModifierExt as _,
    pointer_gestures::{TapGesture, TapGestureConfig, detect_tap_gestures},
};
use compost_ui::{
    AccessibilityActionHandler, AccessibilityNode, AxisConstraint, Color, ComputedData, Constraint,
    CursorEventContent, DownRequirement, Dp, LayoutResult, MeasurementError, Modifier,
    PointerEventPass, PointerInputScope, PressKeyEventType, Px, PxPosition, SemanticsModifierNode,
    State,
    accesskit::{Action, Role},
    compost, launch_once,
    layout::{MeasureScope, PlacementResult, PlacementScope},
    modifier::ModifierCapabilityExt as _,
    remember,
    time::Instant,
    use_context, with_frame_time,
};

use crate::{
    animation::FrameDelta,
    md3::{
        scrollable::{ScrollBarBehavior, ScrollableController, ScrollbarWheelModifierNode},
        surface::surface,
        text_input::TextInputController,
        theme::{MaterialColorScheme, MaterialTheme},
    },
    modifier::with_pointer_input,
    nested_scroll::NestedScrollConnection,
    shape_def::Shape,
};

/// Material Design 3 defaults for the scrollbar components.
///
/// A Material 3 scrollbar is a rounded thumb over the content; it has no
/// persistent track. The thumb uses the `on-surface` hue at a low opacity so
/// it stays legible on both light and dark surfaces.
pub struct ScrollbarDefaults;

impl ScrollbarDefaults {
    /// Default scrollbar thickness.
    pub const THICKNESS: Dp = Dp(8.0);

    /// Minimum length of the thumb along its scroll axis.
    pub const MIN_THUMB_LENGTH: Dp = Dp(16.0);

    /// Default thumb opacity over the surface.
    pub const THUMB_ALPHA: f32 = 0.5;

    /// Thumb opacity while the pointer hovers or drags the thumb.
    pub const THUMB_HOVER_ALPHA: f32 = 0.7;

    /// Returns the default thumb color for the provided scheme.
    pub fn thumb_color(scheme: &MaterialColorScheme) -> Color {
        scheme.on_surface.with_alpha(Self::THUMB_ALPHA)
    }

    /// Returns the thumb color used while hovering or dragging.
    pub fn thumb_hover_color(scheme: &MaterialColorScheme) -> Color {
        scheme.on_surface.with_alpha(Self::THUMB_HOVER_ALPHA)
    }
}

#[derive(Clone, PartialEq, Copy, Default)]
enum ScrollOrientation {
    #[default]
    Vertical,
    Horizontal,
}

impl ScrollOrientation {
    fn position(self, main: Px, cross: Px) -> PxPosition {
        match self {
            Self::Vertical => PxPosition::new(cross, main),
            Self::Horizontal => PxPosition::new(main, cross),
        }
    }

    fn extent(self, size: ComputedData) -> Px {
        match self {
            Self::Vertical => size.height,
            Self::Horizontal => size.width,
        }
    }

    fn size(self, main: Px, cross: Px) -> compost_ui::PxSize {
        match self {
            Self::Vertical => compost_ui::PxSize::new(cross, main),
            Self::Horizontal => compost_ui::PxSize::new(main, cross),
        }
    }

    fn axis_px(self, point: PxPosition) -> Px {
        match self {
            Self::Vertical => point.y_px(),
            Self::Horizontal => point.x_px(),
        }
    }

    fn cursor(self, point: PxPosition) -> (f32, f32) {
        match self {
            Self::Vertical => (point.y, point.x),
            Self::Horizontal => (point.x, point.y),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct ZeroLayout;

impl compost_ui::LayoutPolicy for ZeroLayout {
    fn measure(&self, _input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        Ok(LayoutResult::new(ComputedData::ZERO))
    }
}

const HOVER_FADE_DURATION_SECS: f32 = 0.2;
const AUTO_HIDE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, PartialEq)]
struct ScrollBarLayout {
    thumb_offset: PxPosition,
}

impl compost_ui::LayoutPolicy for ScrollBarLayout {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let mut result = LayoutResult::default();
        let children = input.children();
        let track = children[0];
        let size = track.measure(input, &Constraint::NONE)?;
        result.place_child(track, PxPosition::ZERO);

        let thumb = children[1];
        thumb.measure(input, &Constraint::NONE)?;
        result.place_child(thumb, self.thumb_offset);

        Ok(result.with_size(size.size()))
    }

    fn measure_eq(&self, _other: &Self) -> bool {
        true
    }

    fn placement_eq(&self, other: &Self) -> bool {
        self.thumb_offset == other.thumb_offset
    }

    fn place(
        &self,
        input: &PlacementScope<'_>,
        _inner: &PlacementResult,
    ) -> Option<PlacementResult> {
        let mut result = LayoutResult::default();
        let children = input.children();
        let Some(&track) = children.first() else {
            return Some(result.into_placement_result());
        };
        result.place_child(track, PxPosition::ZERO);
        let Some(&thumb) = children.get(1) else {
            return Some(result.into_placement_result());
        };
        result.place_child(thumb, self.thumb_offset);
        Some(result.into_placement_result())
    }
}

#[derive(Clone, PartialEq)]
struct ScrollBarConfig {
    total: Px,
    visible: Px,
    offset: Px,
    explicit_offset: bool,
    thickness: Dp,
    target: ScrollbarTarget,
    scrollbar_behavior: ScrollBarBehavior,
    track_color: Color,
    thumb_color: Color,
    thumb_hover_color: Color,
    scrollbar_controller: Option<ScrollBarController>,
}

#[derive(Clone, Copy, PartialEq)]
enum ScrollbarTarget {
    Viewport(State<ScrollableController>),
    Editor(State<TextInputController>),
}

impl ScrollBarConfig {
    fn thumb(&self) -> ScrollThumb {
        ScrollThumb::new(
            self.visible,
            self.total,
            self.offset,
            ScrollbarDefaults::MIN_THUMB_LENGTH.to_pixels_f32(),
        )
    }

    fn target_position(&self, orientation: ScrollOrientation) -> PxPosition {
        match self.target {
            ScrollbarTarget::Viewport(state) => state.with(|c| c.target_position()),
            ScrollbarTarget::Editor(_) => orientation.position(self.offset, Px::ZERO),
        }
    }

    fn move_to(&self, orientation: ScrollOrientation, position: PxPosition, immediate: bool) {
        match self.target {
            ScrollbarTarget::Viewport(state) => state.with_mut(|c| {
                if immediate {
                    c.set_scroll_position(position);
                } else {
                    c.set_target_position(position);
                }
            }),
            ScrollbarTarget::Editor(state) => state.with_mut(|c| {
                c.set_scrollbar_offset(
                    -orientation.axis_px(position),
                    orientation == ScrollOrientation::Horizontal,
                );
            }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
/// Mutable state shared by a scrollbar and its viewport.
pub struct ScrollBarInteractionState {
    /// Whether the scrollbar's thumb is currently being dragged.
    pub is_dragging: bool,
    /// Whether the active pointer press started on the thumb.
    pub pressed_on_thumb: bool,
    /// Whether the scrollbar's thumb is currently being hovered.
    pub is_hovered: bool,
    /// Blend from the resting thumb color (0.0) to the hover color (1.0).
    pub hover_progress: f32,
    /// Counts scroll activity; each change restarts the AutoHide timeout.
    pub scroll_activity: u64,
    /// Whether the scrollbar should be visible (for AutoHide behavior).
    pub should_be_visible: bool,
}

/// An explicit owner of the interaction state shared by a scrollbar and viewport.
#[derive(Clone, Copy, PartialEq)]
pub struct ScrollBarController {
    owner: ScrollBarOwner,
}

#[derive(Clone, Copy, PartialEq)]
enum ScrollBarOwner {
    External(State<ScrollBarInteractionState>),
    Viewport {
        controller: State<ScrollableController>,
        vertical: bool,
    },
}

impl ScrollBarController {
    /// Shares a component-owned scrollbar interaction state.
    pub fn new(state: State<ScrollBarInteractionState>) -> Self {
        Self {
            owner: ScrollBarOwner::External(state),
        }
    }

    pub(crate) fn viewport(controller: State<ScrollableController>, vertical: bool) -> Self {
        Self {
            owner: ScrollBarOwner::Viewport {
                controller,
                vertical,
            },
        }
    }

    /// Reads the current interaction state.
    pub fn read(&self) -> ScrollBarInteractionState {
        match self.owner {
            ScrollBarOwner::External(state) => state.get(),
            ScrollBarOwner::Viewport {
                controller,
                vertical,
            } => controller.with(|controller| {
                if vertical {
                    controller.scrollbar_state_v
                } else {
                    controller.scrollbar_state_h
                }
            }),
        }
    }

    /// Updates the owning state and invalidates its readers.
    pub fn with_mut<R>(&self, update: impl FnOnce(&mut ScrollBarInteractionState) -> R) -> R {
        match self.owner {
            ScrollBarOwner::External(state) => state.with_mut(update),
            ScrollBarOwner::Viewport {
                controller,
                vertical,
            } => controller.with_mut(|controller| {
                update(if vertical {
                    &mut controller.scrollbar_state_v
                } else {
                    &mut controller.scrollbar_state_h
                })
            }),
        }
    }
}

fn compute_thumb_color(
    state: &ScrollBarInteractionState,
    thumb_color: Color,
    thumb_hover_color: Color,
) -> Color {
    thumb_color.lerp(&thumb_hover_color, state.hover_progress.clamp(0.0, 1.0))
}

fn hover_target(state: &ScrollBarInteractionState) -> f32 {
    if state.is_hovered { 1.0 } else { 0.0 }
}
fn should_show_scrollbar(args: &ScrollBarConfig, state: &ScrollBarController) -> bool {
    match args.scrollbar_behavior {
        ScrollBarBehavior::AlwaysVisible => true,
        ScrollBarBehavior::Hidden => false,
        ScrollBarBehavior::AutoHide => {
            let state_guard = state.read();
            state_guard.should_be_visible || state_guard.is_dragging || state_guard.is_hovered
        }
    }
}

fn needs_scrollbar_frame_tick(state: &ScrollBarInteractionState, auto_hide: bool) -> bool {
    state.hover_progress != hover_target(state) || (auto_hide && state.should_be_visible)
}

/// Frame-driven hover fades and AutoHide timeouts of one scrollbar.
#[derive(Default)]
struct ScrollBarFrames {
    delta: FrameDelta,
    activity: Option<(u64, Instant)>,
}

impl ScrollBarFrames {
    fn advance(
        &mut self,
        state: &mut ScrollBarInteractionState,
        auto_hide: bool,
        now: Instant,
    ) -> bool {
        let dt = self.delta.step(now);
        let target = hover_target(state);
        let step = dt / HOVER_FADE_DURATION_SECS;
        state.hover_progress = if state.hover_progress < target {
            (state.hover_progress + step).min(target)
        } else {
            (state.hover_progress - step).max(target)
        };
        if auto_hide && state.should_be_visible {
            let since = match self.activity {
                Some((activity, since)) if activity == state.scroll_activity => since,
                _ => {
                    self.activity = Some((state.scroll_activity, now));
                    now
                }
            };
            if now.saturating_duration_since(since) > AUTO_HIDE_TIMEOUT {
                state.should_be_visible = false;
            }
        }
        needs_scrollbar_frame_tick(state, auto_hide)
    }
}

async fn run_scrollbar_frames(state: ScrollBarController, auto_hide: bool) {
    let mut frames = ScrollBarFrames::default();
    loop {
        let running = with_frame_time(|now| {
            let mut next = state.read();
            let running = frames.advance(&mut next, auto_hide, now);
            if next != state.read() {
                state.with_mut(|state| *state = next);
            }
            running
        })
        .await;
        if !running {
            break;
        }
    }
}

fn mark_scroll_activity(state: &ScrollBarController, behavior: &ScrollBarBehavior) {
    if matches!(*behavior, ScrollBarBehavior::AutoHide) {
        state.with_mut(|state_guard| {
            state_guard.scroll_activity = state_guard.scroll_activity.wrapping_add(1);
            state_guard.should_be_visible = true;
        });
    }
}

fn compute_thumb_progress(args: &ScrollBarConfig) -> f32 {
    let extent = args.total - args.visible;
    if extent <= Px::ZERO {
        0.0
    } else {
        (args.offset.to_f32().abs() / extent.to_f32()).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy)]
struct ScrollThumb {
    length: f64,
    travel: f64,
    content_range: f64,
    position: f64,
}

impl ScrollThumb {
    fn new(visible: Px, total: Px, offset: Px, minimum: f32) -> Self {
        let visible = f64::from(visible.positive());
        let total = f64::from(total.positive()).max(visible);
        let fraction = if total > 0.0 { visible / total } else { 1.0 };
        let length = (visible * fraction).max(f64::from(minimum));
        let travel = (visible - length).max(0.0);
        let content_range = total - visible;
        let progress = if content_range > 0.0 {
            (f64::from(offset.abs()) / content_range).min(1.0)
        } else {
            0.0
        };
        Self {
            length,
            travel,
            content_range,
            position: progress * travel,
        }
    }

    fn extent(self) -> Px {
        Px(self.length.round() as i32)
    }

    fn start(self) -> Px {
        Px(self.position.round() as i32)
    }

    fn drag_target(
        self,
        orientation: ScrollOrientation,
        position: f64,
        fallback: PxPosition,
    ) -> PxPosition {
        if self.travel == 0.0 {
            return fallback;
        }
        let fraction = (position / self.travel).clamp(0.0, 1.0);
        let offset = -(fraction * self.content_range).round() as f32;
        match orientation {
            ScrollOrientation::Vertical => PxPosition {
                y: offset,
                ..fallback
            },
            ScrollOrientation::Horizontal => PxPosition {
                x: offset,
                ..fallback
            },
        }
    }
}

fn cursor_on_thumb(
    orientation: ScrollOrientation,
    cursor: PxPosition,
    thickness: Px,
    offset: f32,
    extent: Px,
) -> bool {
    let (main, cross) = orientation.cursor(cursor);
    cross >= 0.0 && cross < thickness.to_f32() && main >= offset && main < offset + extent.to_f32()
}

fn apply_scrollbar_semantics(
    accessibility: &mut AccessibilityNode,
    action_handler: &mut Option<AccessibilityActionHandler>,
    args: &ScrollBarConfig,
    state: &ScrollBarController,
    orientation: ScrollOrientation,
) {
    accessibility.role = Some(Role::ScrollBar);
    accessibility.label = Some(
        match orientation {
            ScrollOrientation::Vertical => "Vertical scrollbar",
            ScrollOrientation::Horizontal => "Horizontal scrollbar",
        }
        .to_string(),
    );

    let progress = compute_thumb_progress(args).clamp(0.0, 1.0);
    accessibility.numeric_value = Some(progress as f64);
    accessibility.min_numeric_value = Some(0.0);
    accessibility.max_numeric_value = Some(1.0);
    accessibility.focusable = true;
    accessibility.actions.clear();
    accessibility.actions.push(Action::Increment);
    accessibility.actions.push(Action::Decrement);

    let args_clone = args.clone();
    let state_clone = *state;
    *action_handler = Some(Box::new(move |action| match action {
        Action::Increment => {
            scroll_accessibility_step(&args_clone, &state_clone, orientation, true)
        }
        Action::Decrement => {
            scroll_accessibility_step(&args_clone, &state_clone, orientation, false)
        }
        _ => {}
    }));
}

struct ScrollbarSemanticsModifierNode {
    args: ScrollBarConfig,
    state: ScrollBarController,
    orientation: ScrollOrientation,
}

impl SemanticsModifierNode for ScrollbarSemanticsModifierNode {
    fn apply(
        &self,
        accessibility: &mut AccessibilityNode,
        action_handler: &mut Option<AccessibilityActionHandler>,
    ) {
        apply_scrollbar_semantics(
            accessibility,
            action_handler,
            &self.args,
            &self.state,
            self.orientation,
        );
    }
}

fn scroll_accessibility_step(
    args: &ScrollBarConfig,
    state: &ScrollBarController,
    orientation: ScrollOrientation,
    increment: bool,
) {
    let step_amount = (args.visible.to_f32() * 0.1).max(1.0);
    let step_px = Px::from_f32(step_amount);
    let delta = match orientation {
        ScrollOrientation::Vertical => {
            let dy = if increment { -step_px } else { step_px };
            PxPosition::new(Px::ZERO, dy)
        }
        ScrollOrientation::Horizontal => {
            let dx = if increment { -step_px } else { step_px };
            PxPosition::new(dx, Px::ZERO)
        }
    };

    let new_target = args
        .target_position(orientation)
        .saturating_offset(delta.x_px(), delta.y_px());
    args.move_to(orientation, new_target, false);

    mark_scroll_activity(state, &args.scrollbar_behavior);
}

struct ThumbDrag(ScrollBarController);

impl Drop for ThumbDrag {
    fn drop(&mut self) {
        let alive = match self.0.owner {
            ScrollBarOwner::External(state) => state.is_alive(),
            ScrollBarOwner::Viewport { controller, .. } => controller.is_alive(),
        };
        if alive {
            self.0.with_mut(|state| {
                state.pressed_on_thumb = false;
                state.is_dragging = false;
            });
        }
    }
}

async fn drag_thumb(
    mut scope: PointerInputScope,
    orientation: ScrollOrientation,
    live: State<ScrollBarConfig>,
    state: ScrollBarController,
) {
    while let Some(down) = scope
        .await_first_down(
            PointerEventPass::Main,
            Some(PressKeyEventType::Left),
            DownRequirement::Any,
        )
        .await
    {
        let mut previous = down.position;
        let mut excess = 0.0;
        state.with_mut(|state| {
            state.pressed_on_thumb = true;
            state.is_dragging = true;
        });
        let _drag = ThumbDrag(state);
        'drag: loop {
            let event = scope.await_pointer_event(PointerEventPass::Main).await;
            if event.is_cancelled() {
                return;
            }
            for mut change in event.changes.iter().cloned() {
                if change.pointer_id != down.change.pointer_id {
                    continue;
                }
                match change.content {
                    CursorEventContent::Moved(position) => {
                        if change.is_consumed() {
                            break 'drag;
                        }
                        let delta = event.local_to_window.inverse_vector(
                            position - previous.replace(position).unwrap_or(position),
                        );
                        let delta = f64::from(orientation.cursor(delta).0);
                        let args = live.get();
                        let thumb = args.thumb();
                        let current = match args.target {
                            ScrollbarTarget::Viewport(c)
                                if !args.explicit_offset && thumb.content_range > 0.0 =>
                            {
                                let scrolled =
                                    c.with(|c| orientation.cursor(c.child_position()).0.abs());
                                (f64::from(scrolled) / thumb.content_range).min(1.0) * thumb.travel
                            }
                            _ => thumb.position,
                        };
                        let to = (current + delta + excess).clamp(0.0, thumb.travel);
                        excess += delta - (to - current);
                        args.move_to(
                            orientation,
                            thumb.drag_target(orientation, to, args.target_position(orientation)),
                            true,
                        );
                        mark_scroll_activity(&state, &args.scrollbar_behavior);
                        change.consume();
                    }
                    CursorEventContent::Released(PressKeyEventType::Left)
                    | CursorEventContent::Cancelled(PressKeyEventType::Left) => break 'drag,
                    _ => {}
                }
            }
        }
    }
}

fn update_hover_state(is_on_thumb: bool, state: &ScrollBarController) {
    if is_on_thumb != state.read().is_hovered {
        state.with_mut(|state_guard| state_guard.is_hovered = is_on_thumb);
    }
}

fn handle_press(
    orientation: ScrollOrientation,
    args: &ScrollBarConfig,
    state: &ScrollBarController,
    cursor_pos: Option<PxPosition>,
) {
    let thumb = args.thumb();
    let thickness = args.thickness.to_px();
    let within_track = cursor_pos
        .map(|pos| cursor_on_thumb(orientation, pos, thickness, 0.0, args.visible))
        .unwrap_or(false);
    let thumb_offset = thumb.start().to_f32();
    let is_on_thumb = cursor_pos
        .map(|pos| cursor_on_thumb(orientation, pos, thickness, thumb_offset, thumb.extent()))
        .unwrap_or(false);
    if within_track
        && !is_on_thumb
        && let Some(cursor_pos) = cursor_pos
    {
        let position = f64::from(orientation.cursor(cursor_pos).0) - thumb.length * 0.5;
        let new_target_pos =
            thumb.drag_target(orientation, position, args.target_position(orientation));
        args.move_to(orientation, new_target_pos, false);
        mark_scroll_activity(state, &args.scrollbar_behavior);
    }
}

/// # scrollbar_v
///
/// Draw a vertical scrollbar for a scroll viewport.
///
/// ## Usage
///
/// Show and drag the vertical offset of overflowing content.
///
/// ## Parameters
///
/// - `total` — content extent in physical pixels; defaults to controller
///   content.
/// - `visible` — viewport extent in physical pixels; defaults to controller
///   viewport.
/// - `offset` — current scroll offset; defaults to the controller position.
/// - `thickness` — thickness of the scrollbar track.
/// - `controller` — scroll controller the scrollbar reads and drives.
/// - `scrollbar_behavior` — visibility behavior (always, auto-hide, hidden).
/// - `track_color`, `thumb_color`, `thumb_hover_color` — themed colors.
/// - `scrollbar_controller` — shared interaction state; created internally when
///   absent.
///
/// Without a viewport, wheel input passes to ancestors.
#[compost]
pub fn scrollbar_v(
    total: Option<Px>,
    visible: Option<Px>,
    offset: Option<Px>,
    thickness: Option<Dp>,
    controller: Option<State<ScrollableController>>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    track_color: Option<Color>,
    thumb_color: Option<Color>,
    thumb_hover_color: Option<Color>,
    scrollbar_controller: Option<ScrollBarController>,
    modifier: Option<Modifier>,
) {
    scrollbar(
        ScrollOrientation::Vertical,
        ScrollbarTarget::Viewport(controller.expect("scrollbar_v requires controller")),
    )
    .total_optional(total)
    .visible_optional(visible)
    .offset_optional(offset)
    .thickness_optional(thickness)
    .scrollbar_behavior_optional(scrollbar_behavior)
    .track_color_optional(track_color)
    .thumb_color_optional(thumb_color)
    .thumb_hover_color_optional(thumb_hover_color)
    .scrollbar_controller_optional(scrollbar_controller)
    .modifier_optional(modifier);
}

/// # scrollbar_h
///
/// Draw a horizontal scrollbar for a scroll viewport.
///
/// ## Usage
///
/// Show and drag the horizontal offset of overflowing content.
///
/// ## Parameters
///
/// - `total` — content extent in physical pixels; defaults to controller
///   content.
/// - `visible` — viewport extent in physical pixels; defaults to controller
///   viewport.
/// - `offset` — current scroll offset; defaults to the controller position.
/// - `thickness` — thickness of the scrollbar track.
/// - `controller` — scroll controller the scrollbar reads and drives.
/// - `scrollbar_behavior` — visibility behavior (always, auto-hide, hidden).
/// - `track_color`, `thumb_color`, `thumb_hover_color` — themed colors.
/// - `scrollbar_controller` — shared interaction state; created internally when
///   absent.
///
/// Without a viewport, wheel input passes to ancestors.
#[compost]
pub fn scrollbar_h(
    total: Option<Px>,
    visible: Option<Px>,
    offset: Option<Px>,
    thickness: Option<Dp>,
    controller: Option<State<ScrollableController>>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    track_color: Option<Color>,
    thumb_color: Option<Color>,
    thumb_hover_color: Option<Color>,
    scrollbar_controller: Option<ScrollBarController>,
    modifier: Option<Modifier>,
) {
    scrollbar(
        ScrollOrientation::Horizontal,
        ScrollbarTarget::Viewport(controller.expect("scrollbar_h requires controller")),
    )
    .total_optional(total)
    .visible_optional(visible)
    .offset_optional(offset)
    .thickness_optional(thickness)
    .scrollbar_behavior_optional(scrollbar_behavior)
    .track_color_optional(track_color)
    .thumb_color_optional(thumb_color)
    .thumb_hover_color_optional(thumb_hover_color)
    .scrollbar_controller_optional(scrollbar_controller)
    .modifier_optional(modifier);
}

#[compost]
pub(crate) fn editor_scrollbar(controller: State<TextInputController>, horizontal: bool) {
    let metrics = controller.with(|c| c.scrollbar_metrics());
    if metrics.visible > Px::ZERO && metrics.total > metrics.visible {
        scrollbar(
            if horizontal {
                ScrollOrientation::Horizontal
            } else {
                ScrollOrientation::Vertical
            },
            ScrollbarTarget::Editor(controller),
        )
        .total(metrics.total)
        .visible(metrics.visible)
        .offset(-metrics.offset);
    }
}

#[compost]
fn scrollbar(
    orientation: ScrollOrientation,
    target: ScrollbarTarget,
    total: Option<Px>,
    visible: Option<Px>,
    offset: Option<Px>,
    thickness: Option<Dp>,
    scrollbar_behavior: Option<ScrollBarBehavior>,
    track_color: Option<Color>,
    thumb_color: Option<Color>,
    thumb_hover_color: Option<Color>,
    scrollbar_controller: Option<ScrollBarController>,
    modifier: Option<Modifier>,
) {
    let explicit_offset = offset.is_some();
    let (total, visible, offset) = match target {
        ScrollbarTarget::Viewport(state) => state.with(|c| {
            (
                total.unwrap_or_else(|| orientation.extent(c.child_size())),
                visible.unwrap_or_else(|| orientation.extent(c.visible_size())),
                offset.unwrap_or_else(|| orientation.axis_px(c.child_position())),
            )
        }),
        ScrollbarTarget::Editor(_) => (
            total.unwrap_or_default(),
            visible.unwrap_or_default(),
            offset.unwrap_or_default(),
        ),
    };
    let thickness = thickness.unwrap_or(ScrollbarDefaults::THICKNESS);
    let scrollbar_behavior = scrollbar_behavior.unwrap_or_default();
    let scheme = use_context::<MaterialTheme>()
        .map(|theme| theme.get().color_scheme)
        .unwrap_or_default();
    let track_color = track_color.unwrap_or(Color::TRANSPARENT);
    let thumb_color = thumb_color.unwrap_or_else(|| ScrollbarDefaults::thumb_color(&scheme));
    let thumb_hover_color =
        thumb_hover_color.unwrap_or_else(|| ScrollbarDefaults::thumb_hover_color(&scheme));
    let args = ScrollBarConfig {
        total,
        visible,
        offset,
        explicit_offset,
        thickness,
        target,
        scrollbar_behavior,
        track_color,
        thumb_color,
        thumb_hover_color,
        scrollbar_controller,
    };
    let state = if let Some(state) = args.scrollbar_controller {
        state
    } else {
        ScrollBarController::new(remember(ScrollBarInteractionState::default))
    };

    let live = remember(|| args.clone());
    if live.with(|current| current != &args) {
        live.set(args.clone());
    }
    let nested_scroll_connection = NestedScrollConnection::nearest();
    let auto_hide = matches!(args.scrollbar_behavior, ScrollBarBehavior::AutoHide);
    if needs_scrollbar_frame_tick(&state.read(), auto_hide) {
        launch_once(run_scrollbar_frames(state, auto_hide));
    }

    let should_show = should_show_scrollbar(&args, &state);

    if !should_show {
        compost_ui::layout::layout(ZeroLayout).modifier(modifier.unwrap_or_default());
        return;
    }

    if args.visible <= Px::ZERO || args.total <= Px::ZERO || args.thickness <= Dp::ZERO {
        compost_ui::layout::layout(ZeroLayout).modifier(modifier.unwrap_or_default());
        return;
    }

    let thickness = args.thickness.to_px();
    let track_extent = args.visible;
    let thumb = args.thumb();
    let thumb_extent = thumb.extent();
    let has_overflow = thumb.travel > 0.0;
    let track_color = if has_overflow {
        args.track_color
    } else {
        args.track_color.with_alpha(0.0)
    };

    let modifier = with_pointer_input(modifier.unwrap_or_default(), move |input| {
        let args = live.get();
        let thumb = args.thumb();
        let offset = thumb.start().to_f32();
        let on_thumb = input.cursor_position_rel.is_some_and(|position| {
            cursor_on_thumb(
                orientation,
                position,
                args.thickness.to_px(),
                offset,
                thumb.extent(),
            )
        });
        update_hover_state(on_thumb, &state);
    })
    .pointer_input((orientation, state), move |mut scope| async move {
        detect_tap_gestures(
            &mut scope,
            TapGestureConfig {
                pass: if matches!(target, ScrollbarTarget::Editor(_)) {
                    PointerEventPass::Initial
                } else {
                    PointerEventPass::Main
                },
                consume_down: matches!(target, ScrollbarTarget::Editor(_)),
                consume_up: matches!(target, ScrollbarTarget::Editor(_)),
                ..Default::default()
            },
            |gesture| match gesture {
                TapGesture::Pressed(down) => {
                    let args = live.get();
                    handle_press(orientation, &args, &state, down.local_position);
                }
                _ => {}
            },
        )
        .await;
    });
    let modifier = if let ScrollbarTarget::Viewport(controller) = target {
        modifier.pointer_input(
            (
                controller,
                state,
                args.scrollbar_behavior.clone(),
                nested_scroll_connection.clone(),
            ),
            move |scope| {
                let node = ScrollbarWheelModifierNode {
                    controller,
                    connection: nested_scroll_connection.clone(),
                    scrollbar_controller: state,
                    behavior: live.with(|args| args.scrollbar_behavior.clone()),
                };
                async move {
                    node.detect(scope).await;
                }
            },
        )
    } else {
        modifier
    };
    let modifier = modifier.push_semantics(ScrollbarSemanticsModifierNode {
        args: args.clone(),
        state,
        orientation,
    });

    let thumb_color = if has_overflow {
        compute_thumb_color(&state.read(), args.thumb_color, args.thumb_hover_color)
    } else {
        args.thumb_color.with_alpha(0.0)
    };

    compost_ui::layout::layout(ScrollBarLayout {
        thumb_offset: orientation.position(thumb.start(), Px::ZERO),
    })
    .modifier(modifier)
    .child(move || {
        for (extent, color, is_thumb) in [
            (track_extent, track_color, false),
            (thumb_extent, thumb_color, true),
        ] {
            let size = orientation.size(extent, thickness);
            let modifier = Modifier::new().constrain(
                Some(AxisConstraint::exact(size.width)),
                Some(AxisConstraint::exact(size.height)),
            );
            let modifier = if is_thumb && has_overflow {
                modifier.pointer_input((orientation, state), move |scope| {
                    drag_thumb(scope, orientation, live, state)
                })
            } else {
                modifier
            };
            surface()
                .modifier(modifier)
                .style(color.into())
                .shape(Shape::CAPSULE)
                .child(|| {});
        }
    });
}

#[cfg(test)]
mod tests {
    use compost_ui::{Color, Px, PxPosition};

    use crate::animation::test_instant;

    use super::{
        AUTO_HIDE_TIMEOUT, HOVER_FADE_DURATION_SECS, ScrollBarFrames, ScrollBarInteractionState,
        ScrollOrientation, ScrollThumb, compute_thumb_color,
    };

    fn nanos(seconds: f32) -> u64 {
        (seconds * 1_000_000_000.0) as u64
    }

    #[test]
    fn minimum_thumb_uses_the_scaled_extent_and_preserves_cross_axis_scroll() {
        let thumb = ScrollThumb::new(Px(360), Px(15000), Px(-5856), 24.0);
        assert_eq!(thumb.extent(), Px(24));
        assert_eq!(thumb.start(), Px(134));
        let position = thumb.drag_target(
            ScrollOrientation::Vertical,
            thumb.position + 1.0,
            PxPosition::from_f32_xy(-7.0, -5856.0),
        );
        assert_eq!(position, PxPosition::from_f32_xy(-7.0, -5900.0));
    }

    #[test]
    fn thumb_color_fades_towards_the_hover_color_over_frames() {
        let thumb = Color::new(1.0, 0.0, 0.0, 0.4);
        let hovered = Color::new(1.0, 0.0, 0.0, 0.6);
        let mut state = ScrollBarInteractionState::default();
        let mut frames = ScrollBarFrames::default();

        assert_eq!(compute_thumb_color(&state, thumb, hovered), thumb);

        state.is_hovered = true;
        assert!(frames.advance(&mut state, false, test_instant(0)));
        assert_eq!(compute_thumb_color(&state, thumb, hovered), thumb);

        let half = frames.advance(
            &mut state,
            false,
            test_instant(nanos(HOVER_FADE_DURATION_SECS / 2.0)),
        );
        assert!(half);
        let midway = compute_thumb_color(&state, thumb, hovered);
        assert!(midway.a > thumb.a + 1e-3 && midway.a < hovered.a - 1e-3);

        let running = frames.advance(
            &mut state,
            false,
            test_instant(nanos(HOVER_FADE_DURATION_SECS)),
        );
        assert!(!running);
        let faded = compute_thumb_color(&state, thumb, hovered);
        assert!((faded.a - hovered.a).abs() < 1e-5);
    }

    #[test]
    fn auto_hide_timeout_restarts_with_scroll_activity() {
        let mut state = ScrollBarInteractionState {
            should_be_visible: true,
            ..Default::default()
        };
        let mut frames = ScrollBarFrames::default();
        let timeout = AUTO_HIDE_TIMEOUT.as_nanos() as u64;

        assert!(frames.advance(&mut state, true, test_instant(0)));
        state.scroll_activity += 1;
        assert!(frames.advance(&mut state, true, test_instant(timeout / 2)));
        assert!(frames.advance(&mut state, true, test_instant(timeout + 1)));
        assert!(state.should_be_visible);
        assert!(!frames.advance(&mut state, true, test_instant(timeout / 2 + timeout + 1)));
        assert!(!state.should_be_visible);
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "scrollbar_bindings_tests.rs"]
mod bindings_tests;
