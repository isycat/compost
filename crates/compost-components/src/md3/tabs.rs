//! A component for creating a tab-based layout.
//!
//! ## Usage
//!
//! Use to organize related destinations into a horizontal tab strip.
use std::time::Duration;

use std::cell::RefCell;

use compost_foundation::{
    modifier::{InteractionState, ModifierExt as _, SemanticsArgs},
    pointer_gestures::{ScrollGestureConfig, detect_scroll_gestures},
};
use compost_ui::{
    AxisConstraint, Callback, CallbackWith, Color, ComputedData, Constraint, Dp, FocusProperties,
    FocusRequester, FocusState, LayoutResult, MeasurementError, Modifier,
    Px, PxPosition, RenderSlot, RenderSlotWith, State,
    accesskit::Role,
    compost,
    context::provide_context,
    focus, launch,
    layout::{MeasureScope, layout},
    modifier::{FocusModifierExt as _, ModifierCapabilityExt as _},
    remember,
    time::Instant,
    use_context, with_frame_time,
};

use crate::{
    alignment::Alignment,
    animation::{
        Animatable,
        color_motion::ColorMotion,
        cubic_bezier_easing,
        material_motion::{Spec, TweenEasing},
        run_frames,
    },
    boxed::boxed,
    md3::{
        icon::icon as icon_component,
        surface::surface,
        text::{TextAlign, text as text_component},
        theme::{ContentColor, MaterialAlpha, MaterialColorScheme, MaterialTheme},
    },
    painter::Painter,
    shape_def::{RoundedCorner, Shape},
};

use navigation::{TabFocusData, TabListSemantics, TabNavigation};

const DEFAULT_SPATIAL_DAMPING_RATIO: f32 = 0.9;
const DEFAULT_SPATIAL_STIFFNESS: f32 = 700.0;

mod navigation;

#[cfg(test)]
mod accessibility_tests;

/// Visual variants supported by [`tabs`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabsVariant {
    /// Primary tabs.
    #[default]
    Primary,
    /// Secondary tabs.
    Secondary,
}

/// Keyboard activation behavior for [`tabs`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabActivationMode {
    /// Move focus with arrows and select with Enter or Space.
    #[default]
    Manual,
    /// Select the destination when an arrow key moves focus to it.
    Automatic,
}

/// Motion used for selection color and the indicator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabsMotion {
    /// Use the Material spatial and effects springs.
    #[default]
    Spring,
    /// Use the timed Material tab transitions.
    Tween,
}

impl TabsMotion {
    fn content_spec(self, selected: bool) -> Spec {
        match (self, selected) {
            (Self::Spring, true) => Spec::Effects,
            (Self::Spring, false) => Spec::FastEffects,
            (Self::Tween, true) => Spec::Tween {
                delay: Duration::from_millis(100),
                duration: Duration::from_millis(150),
                easing: TweenEasing::Linear,
            },
            (Self::Tween, false) => Spec::Tween {
                delay: Duration::ZERO,
                duration: Duration::from_millis(100),
                easing: TweenEasing::Linear,
            },
        }
    }
}

/// Material Design 3 defaults for [`tabs`].
pub struct TabsDefaults;

impl TabsDefaults {
    /// Default indicator height.
    pub const INDICATOR_HEIGHT: Dp = Dp(3.0);
    /// Default secondary indicator height.
    pub const SECONDARY_INDICATOR_HEIGHT: Dp = Dp(2.0);
    /// Default minimum indicator width.
    pub const INDICATOR_MIN_WIDTH: Dp = Dp(24.0);
    /// Default maximum indicator width.
    pub const INDICATOR_MAX_WIDTH: Option<Dp> = None;
    /// Minimum height for a tab (Material spec uses 48dp).
    pub const MIN_TAB_HEIGHT: Dp = Dp(48.0);
    /// Default internal padding for each tab.
    pub const TAB_PADDING: Dp = Dp(16.0);
    /// Default hover alpha for state layers.
    pub const HOVER_STATE_LAYER_OPACITY: f32 = MaterialAlpha::HOVER;
    /// Default divider height for tab rows.
    pub const DIVIDER_HEIGHT: Dp = Dp(1.0);
    /// Default minimum width for a scrollable tab.
    pub const SCROLLABLE_MIN_TAB_WIDTH: Dp = Dp(90.0);
    /// Default edge padding applied to scrollable tab rows.
    pub const SCROLLABLE_EDGE_PADDING: Dp = Dp(52.0);
    /// Default height for a tab that shows both icon and text.
    pub const LARGE_TAB_HEIGHT: Dp = Dp(72.0);

    /// Default disabled content color.
    pub fn disabled_content_color(scheme: &MaterialColorScheme) -> Color {
        scheme
            .on_surface
            .with_alpha(MaterialAlpha::DISABLED_CONTENT)
    }

    /// Default ripple color derived from the selected content color.
    pub fn ripple_color(selected_content_color: Color) -> Color {
        selected_content_color
    }
}

#[derive(Clone, PartialEq, Copy, Debug)]
struct Spring1D {
    value: f32,
    velocity: f32,
    target: f32,
    origin: f32,
    elapsed: f32,
}

impl Spring1D {
    fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            origin: value,
            elapsed: 0.0,
        }
    }

    fn snap_to(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
        self.origin = value;
        self.elapsed = 0.0;
    }

    fn set_target(&mut self, target: f32) {
        if self.target != target {
            self.origin = self.value;
            self.elapsed = 0.0;
            self.target = target;
        }
    }

    fn update(&mut self, dt: f32, stiffness: f32, damping_ratio: f32) {
        let stiffness = stiffness.max(0.0);
        if stiffness == 0.0 {
            self.snap_to(self.target);
            return;
        }

        let mut motion = Animatable::spring(self.value, stiffness.sqrt(), damping_ratio)
            .with_velocity(self.velocity);
        motion.set_target(self.target);
        self.value = motion.tick(dt);
        self.velocity = motion.velocity();

        if (self.value - self.target).abs() < 0.5 && self.velocity.abs() < 0.5 {
            self.snap_to(self.target);
        }
    }

    fn update_tween(&mut self, dt: f32) {
        self.elapsed += dt;
        let progress = self.elapsed / 0.250;
        if progress >= 1.0 {
            self.snap_to(self.target);
        } else {
            let fraction = cubic_bezier_easing(progress, 0.4, 0.0, 0.2, 1.0);
            self.value = self.origin + (self.target - self.origin) * fraction;
        }
    }

    fn value_px(self) -> Px {
        Px::saturating_from_f32(self.value)
    }

    fn is_animating(self, motion: TabsMotion) -> bool {
        match motion {
            TabsMotion::Spring => {
                (self.value - self.target).abs() >= 0.5 || self.velocity.abs() >= 0.5
            }
            TabsMotion::Tween => self.value != self.target,
        }
    }
}

fn clamp_px(value: Px, min: Px, max: Option<Px>) -> Px {
    let clamped_max = max.unwrap_or(value);
    Px(value.0.max(min.0).min(clamped_max.0))
}

#[derive(Clone, PartialEq)]
struct TabsController {
    density: f64,
    targets: Vec<TabFocusData>,
    focused_requester: Option<FocusRequester>,
    pending_focus: Option<FocusRequester>,
    activation_mode: TabActivationMode,
    motion: TabsMotion,
    active_tab: usize,
    tab_row_scroll_max: Px,
    tab_row_scroll_user_overridden: bool,
    tab_bar_height: Px,
    indicator_initialized: bool,
    tab_row_scroll_initialized: bool,
    motion_request: u64,
    animation: RefCell<TabsAnimation>,
}

impl TabsController {
    fn new(initial_tab: usize) -> Self {
        Self {
            density: compost_ui::dp::scale_factor(),
            targets: Vec::new(),
            focused_requester: None,
            pending_focus: None,
            activation_mode: TabActivationMode::Manual,
            motion: TabsMotion::default(),
            active_tab: initial_tab,
            tab_row_scroll_max: Px(0),
            tab_row_scroll_user_overridden: false,
            tab_bar_height: Px(0),
            indicator_initialized: false,
            tab_row_scroll_initialized: false,
            motion_request: 0,
            animation: RefCell::new(TabsAnimation::default()),
        }
    }

    /// Mirror the caller-owned selected index into the animation state.
    ///
    /// Only subsequent changes retarget the indicator/scroll springs;
    /// identical values are no-ops.
    fn sync_selected(&mut self, index: usize) {
        if index != self.active_tab {
            self.active_tab = index;
            self.tab_row_scroll_user_overridden = false;
            self.animation.get_mut().last_frame = None;
        }
    }

    fn update_density(&mut self, density: f64) {
        let ratio = density / self.density;
        let animation = self.animation.get_mut();
        for spring in [
            &mut animation.indicator_x,
            &mut animation.indicator_width,
            &mut animation.tab_row_scroll_offset,
        ] {
            spring.value = (f64::from(spring.value) * ratio) as f32;
            spring.target = (f64::from(spring.target) * ratio) as f32;
            spring.origin = (f64::from(spring.origin) * ratio) as f32;
            spring.velocity = (f64::from(spring.velocity) * ratio) as f32;
        }
        self.tab_row_scroll_max = Px((f64::from(self.tab_row_scroll_max.0) * ratio) as i32);
        self.tab_bar_height = Px((f64::from(self.tab_bar_height.0) * ratio) as i32);
        self.density = density;
    }

    fn active_tab(&self) -> usize {
        self.active_tab
    }

    fn set_focused_requester(&mut self, requester: Option<FocusRequester>) {
        self.focused_requester = requester;
        self.tab_row_scroll_user_overridden = requester.is_none();
    }

    fn sync_targets(&mut self, targets: Vec<TabFocusData>) {
        if self.focused_requester.is_some_and(|requester| {
            !targets
                .iter()
                .any(|target| target.requester == requester && target.enabled)
        }) {
            let fallback = targets
                .iter()
                .find(|target| target.selected && target.enabled)
                .or_else(|| targets.iter().find(|target| target.enabled))
                .map(|target| target.requester);
            self.focused_requester = fallback;
            self.pending_focus = fallback;
        }
        self.targets = targets;
    }

    fn set_tab_row_scroll_bounds(&mut self, max: Px) {
        self.tab_row_scroll_max = max.max(Px(0));
        let scroll = &mut self.animation.get_mut().tab_row_scroll_offset;
        scroll.snap_to(scroll.value.clamp(0.0, self.tab_row_scroll_max.to_f32()));
    }

    fn tab_row_scroll_max(&self) -> Px {
        self.tab_row_scroll_max
    }

    fn set_tab_bar_height(&mut self, height: Px) {
        self.tab_bar_height = height.max(Px(0));
    }

    fn tab_bar_height(&self) -> Px {
        self.tab_bar_height
    }

    fn set_tab_row_scroll_immediate(&mut self, value: Px) {
        let value = value.max(Px(0)).min(self.tab_row_scroll_max);
        self.animation
            .get_mut()
            .tab_row_scroll_offset
            .snap_to(value.to_f32());
        self.tab_row_scroll_initialized = true;
        self.tab_row_scroll_user_overridden = true;
    }

    fn set_tab_row_scroll_target(&mut self, target: Px) {
        let target = target.max(Px(0)).min(self.tab_row_scroll_max);
        let animation = self.animation.get_mut();
        if !self.tab_row_scroll_initialized {
            animation.tab_row_scroll_offset.snap_to(target.to_f32());
            self.tab_row_scroll_initialized = true;
        } else {
            animation.last_frame = None;
            animation.tab_row_scroll_offset.set_target(target.to_f32());
            self.motion_request = self.motion_request.wrapping_add(1);
        }
    }

    fn set_indicator_targets(&mut self, width: Px, x: Px) {
        let width = width.max(Px(0)).to_f32();
        let x = x.to_f32();
        let animation = self.animation.get_mut();
        if !self.indicator_initialized {
            animation.indicator_width.snap_to(width);
            animation.indicator_x.snap_to(x);
            self.indicator_initialized = true;
        } else {
            animation.last_frame = None;
            animation.indicator_width.set_target(width);
            animation.indicator_x.set_target(x);
            self.motion_request = self.motion_request.wrapping_add(1);
        }
    }
}

#[derive(Clone, PartialEq)]
struct TabsAnimation {
    indicator_x: Spring1D,
    indicator_width: Spring1D,
    tab_row_scroll_offset: Spring1D,
    last_frame: Option<Instant>,
}

impl Default for TabsAnimation {
    fn default() -> Self {
        Self {
            indicator_x: Spring1D::new(0.0),
            indicator_width: Spring1D::new(0.0),
            tab_row_scroll_offset: Spring1D::new(0.0),
            last_frame: None,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct TabsGeometry {
    indicator_x: Px,
    indicator_width: Px,
    scroll: Px,
}

impl TabsAnimation {
    fn geometry(&self) -> TabsGeometry {
        TabsGeometry {
            indicator_x: self.indicator_x.value_px(),
            indicator_width: self.indicator_width.value_px().max(Px(0)),
            scroll: self.tab_row_scroll_offset.value_px(),
        }
    }

    fn advance(&mut self, motion: TabsMotion, now: Instant) {
        let first = if motion == TabsMotion::Tween {
            0.0
        } else {
            1.0 / 60.0
        };
        let dt = self.last_frame.map_or(first, |last| {
            now.saturating_duration_since(last).as_secs_f32()
        });
        self.last_frame = Some(now);

        for axis in [
            &mut self.indicator_x,
            &mut self.indicator_width,
            &mut self.tab_row_scroll_offset,
        ] {
            match motion {
                TabsMotion::Spring => {
                    axis.update(dt, DEFAULT_SPATIAL_STIFFNESS, DEFAULT_SPATIAL_DAMPING_RATIO)
                }
                TabsMotion::Tween => axis.update_tween(dt),
            }
        }
    }

    fn is_animating(&self, motion: TabsMotion) -> bool {
        self.indicator_x.is_animating(motion)
            || self.indicator_width.is_animating(motion)
            || self.tab_row_scroll_offset.is_animating(motion)
    }
}

impl Default for TabsController {
    fn default() -> Self {
        Self::new(0)
    }
}

#[derive(Clone, PartialEq)]
struct TabsConfig {
    selected: usize,
    on_select: Option<CallbackWith<usize>>,
    modifier: Modifier,
    variant: TabsVariant,
    indicator_color: Color,
    indicator: Option<RenderSlot>,
    container_color: Color,
    active_content_color: Color,
    inactive_content_color: Color,
    indicator_height: Dp,
    indicator_min_width: Dp,
    indicator_max_width: Option<Dp>,
    min_tab_height: Dp,
    tab_padding: Dp,
    enabled: bool,
    disabled_content_color: Color,
    divider_color: Color,
    scrollable: bool,
    edge_padding: Dp,
    min_scrollable_tab_width: Dp,
}

#[derive(Clone, Copy, PartialEq)]
/// The row configuration and selection handles supplied to its tab content.
pub struct TabRow {
    controller: State<TabsController>,
    selected: usize,
    on_select: Option<CallbackWith<usize>>,
    enabled: bool,
    active_content_color: Color,
    inactive_content_color: Color,
    disabled_content_color: Color,
    ripple_color: Color,
    motion: TabsMotion,
    min_tab_height: Dp,
    tab_padding: Dp,
}

#[derive(Clone, PartialEq)]
enum TabTitle {
    Custom(RenderSlot),
    Label {
        text: Option<String>,
        icon: Option<Painter>,
        text_content: Option<RenderSlot>,
        icon_content: Option<RenderSlot>,
    },
}

#[derive(Clone, Copy, PartialEq)]
struct TabIndicatorPadding(Dp);

#[derive(Clone, Copy, PartialEq)]
struct TabActivation {
    selected: usize,
    on_select: Option<CallbackWith<usize>>,
    on_click: Option<Callback>,
}

impl TabBuilder {
    /// Set a custom title slot for the tab and clear built-in label state.
    pub fn title<F, Output>(&self, title: F) -> Self
    where
        F: Fn() -> Output + 'static,
    {
        self.props.configure_deferred("title_slot", move |props| {
            props.title_slot = Some(RenderSlot::new(title))
        });
        let value = None;
        self.props
            .configure("label_text", move |props| props.label_text = value);
        let value = None;
        self.props
            .configure("label_icon", move |props| props.label_icon = value);
        Self { props: self.props }
    }

    /// Set a shared custom title slot for the tab and clear built-in label
    /// state.
    pub fn title_shared(&self, title: impl Into<RenderSlot> + 'static) -> Self {
        self.props.configure_deferred("title_slot", move |props| {
            props.title_slot = Some(title.into())
        });
        let value = None;
        self.props
            .configure("label_text", move |props| props.label_text = value);
        let value = None;
        self.props
            .configure("label_icon", move |props| props.label_icon = value);
        Self { props: self.props }
    }

    /// Set the built-in Material text label for the tab and clear any custom
    /// title slot.
    pub fn label(&self, label: impl Into<String>) -> Self {
        let value = None;
        self.props
            .configure("title_slot", move |props| props.title_slot = value);
        let value = Some(label.into());
        self.props
            .configure("label_text", move |props| props.label_text = value);
        Self { props: self.props }
    }

    /// Set the built-in Material icon for the tab and clear any custom title
    /// slot.
    pub fn icon(&self, icon: impl Into<Painter>) -> Self {
        let value = None;
        self.props
            .configure("title_slot", move |props| props.title_slot = value);
        let value = Some(icon.into());
        self.props
            .configure("label_icon", move |props| props.label_icon = value);
        Self { props: self.props }
    }

    /// Set the built-in Material label and icon for the tab.
    pub fn label_with_icon(&self, label: impl Into<String>, icon: impl Into<Painter>) -> Self {
        self.label(label).icon(icon)
    }
}

/// # tab
///
/// Renders a single tab inside [`tabs`].
///
/// ## Usage
///
/// Use inside a `tabs(selected).content(...)` slot to declare one tab-strip item.
///
/// ## Parameters
///
/// - `row` — row configuration received by the enclosing tabs content slot.
/// - `on_click` — callback invoked when the tab is activated.
/// - `enabled` — whether this tab can be focused or activated.
/// - `title` — custom title slot; primary indicators match its intrinsic width.
///   The slot owns its content padding.
/// - `label` — built-in Material text label for the tab.
/// - `icon` — built-in Material icon for the tab.
/// - `text_content` and `icon_content` — custom content for the standard
///   Material text and icon positions, used when no custom title is supplied.
/// - `accessibility_label` — accessible name override. Authors must provide a
///   nonempty name for icon-only tabs and non-text custom titles.
#[compost]
pub fn tab(
    row: TabRow,
    enabled: Option<bool>,
    #[prop(skip_setter)] title_slot: Option<RenderSlot>,
    #[prop(skip_setter)] label_text: Option<String>,
    #[prop(skip_setter)] label_icon: Option<Painter>,
    text_content: Option<RenderSlot>,
    icon_content: Option<RenderSlot>,
    on_click: Option<Callback>,
    #[prop(into)] accessibility_label: Option<String>,
) {
    let composition = row;
    let focus_requester = remember(FocusRequester::new).get();
    let controller = composition.controller;
    let activation = TabActivation {
        selected: composition.selected,
        on_select: composition.on_select,
        on_click,
    };
    let live_activation = remember(|| activation);
    if live_activation.with(|value| value != &activation) {
        live_activation.set(activation);
    }
    let active_tab = controller.with(|controller| {
        let index = controller
            .targets
            .iter()
            .position(|target| target.requester == focus_requester);
        index.map(|index| index == controller.active_tab())
    });
    let selected = active_tab.unwrap_or(false);
    let enabled = composition.enabled && enabled.unwrap_or(true);
    let interaction = remember(InteractionState::new);
    let activate = Callback::new(move || {
        let index = controller.with(|controller| {
            controller
                .targets
                .iter()
                .position(|target| target.requester == focus_requester && target.enabled)
        });
        if let Some(index) = index {
            let activation = live_activation.get();
            if activation.selected != index
                && let Some(on_select) = activation.on_select
            {
                on_select.call(index);
            }
            if let Some(on_click) = activation.on_click {
                on_click.call();
            }
            focus::defer_keyboard_until_layout();
        }
    });
    let title = if let Some(title_slot) = title_slot {
        TabTitle::Custom(title_slot)
    } else if label_text.is_some()
        || label_icon.is_some()
        || text_content.is_some()
        || icon_content.is_some()
    {
        TabTitle::Label {
            text: label_text,
            icon: label_icon,
            text_content,
            icon_content,
        }
    } else {
        panic!("tab requires title, text, or icon content");
    };
    let accessibility_label = accessibility_label.or_else(|| match &title {
        TabTitle::Label {
            text: Some(text), ..
        } if !text.trim().is_empty() => Some(text.clone()),
        _ => None,
    });
    let target_color = if !enabled {
        composition.disabled_content_color
    } else if selected {
        composition.active_content_color
    } else {
        composition.inactive_content_color
    };
    let color = remember(|| ColorMotion::new(target_color));
    let mounted_color = remember(|| active_tab.is_some());
    if active_tab.is_some() && !mounted_color.get() {
        mounted_color.set(true);
        color.set(ColorMotion::new(target_color));
    }
    let motion = composition.motion;
    launch((target_color, selected, enabled, motion), async move {
        let spec = motion.content_spec(selected);
        let now = with_frame_time(|now| now).await;
        color.with_mut(|motion| motion.retarget(target_color, spec, now, !enabled));
        if color.with(ColorMotion::is_animating) {
            run_frames(color, |motion, now| {
                motion.advance(now);
                motion.is_animating()
            })
            .await;
        }
    });

    let tab_height = composition.min_tab_height;
    tab_trigger().args(TabTriggerArgs {
        controller,
        interaction,
        title,
        enabled,
        selected,
        on_click: Some(activate),
        focus_requester,
        animated_color: enabled.then_some(color),
        target_color,
        ripple_color: composition.ripple_color,
        tab_height,
        tab_padding: composition.tab_padding,
        accessibility_label,
    });
}

/// # tab_label
///
/// Renders a standard Material tab label with optional icon and text.
///
/// ## Usage
///
/// Use inside tab rows to match Material baseline and icon spacing.
///
/// ## Parameters
///
/// - `text` — text shown in the tab.
/// - `icon` — optional icon shown above the text.
/// - `horizontal_text_padding` — horizontal padding applied to the text area.
/// - `icon_size` — size of the icon when present.
///
/// ## Examples
///
/// ```
/// use compost_components::md3::tabs::tab_label;
/// use compost_ui::compost;
/// # use compost_components::md3::theme::{MaterialTheme, material_theme};
///
/// #[compost]
/// fn demo() {
/// #     material_theme()
/// #         .theme(|| MaterialTheme::default())
/// #         .child(|| {
///     tab_label().text("Home");
/// #         });
/// }
/// ```
#[compost]
pub fn tab_label(
    #[prop(into)] text: Option<String>,
    #[prop(into)] icon: Option<Painter>,
    text_content: Option<RenderSlot>,
    icon_content: Option<RenderSlot>,
    horizontal_text_padding: Option<Dp>,
    icon_size: Option<Dp>,
) {
    let has_icon = icon_content.is_some() || icon.is_some();
    let has_text = text_content.is_some() || text.is_some();
    let icon_size = icon_size.unwrap_or(Dp(24.0));
    let padding = horizontal_text_padding.unwrap_or(TabsDefaults::TAB_PADDING);
    let style = use_context::<MaterialTheme>()
        .map(|theme| theme.get().typography.title_small)
        .unwrap_or_else(|| MaterialTheme::default().typography.title_small);

    layout(TabLabelLayout { has_text, has_icon }).child(move || {
        if has_text {
            let text_content = text_content.clone();
            let text = text.clone();
            boxed()
                .modifier(Modifier::new().padding_symmetric(padding, Dp::ZERO))
                .children(move || {
                    let text_content = text_content.clone();
                    let text = text.clone();
                    provide_context(style, move || {
                        let text_content = text_content.clone();
                        let text = text.clone();
                        provide_context(TextAlign::Center, move || {
                            if let Some(content) = &text_content {
                                content.render();
                            } else if let Some(text) = &text {
                                text_component(text.clone());
                            }
                        });
                    });
                });
        }
        if has_icon {
            let icon_content = icon_content.clone();
            let icon = icon.clone();
            boxed().children(move || {
                if let Some(content) = &icon_content {
                    content.render();
                } else if let Some(icon) = &icon {
                    icon_component().painter(icon.clone()).size(icon_size);
                }
            });
        }
    });
}

#[derive(Clone, PartialEq)]
struct TabLabelLayout {
    has_text: bool,
    has_icon: bool,
}

impl compost_ui::LayoutPolicy for TabLabelLayout {
    fn measure_eq(&self, other: &Self) -> bool {
        self == other
    }

    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let parent = scope.parent_constraint();
        let width = parent.width();
        let height = parent.height();
        let children = scope.children();
        let text = if self.has_text {
            children
                .first()
                .map(|child| {
                    child.measure(
                        scope,
                        &Constraint::new(
                            width,
                            AxisConstraint::new(Px::ZERO, height.resolve_max()),
                        ),
                    )
                })
                .transpose()?
        } else {
            None
        };
        let icon = if self.has_icon {
            children
                .get(usize::from(self.has_text))
                .map(|child| child.measure(scope, &Constraint::new(width, height)))
                .transpose()?
        } else {
            None
        };
        let content_width = text
            .map_or(Px::ZERO, |child| child.width)
            .max(icon.map_or(Px::ZERO, |child| child.width));
        let content_height = text.map_or(Px::ZERO, |child| child.height)
            + icon.map_or(Px::ZERO, |child| child.height);
        let spec_height = if text.is_some() && icon.is_some() {
            TabsDefaults::LARGE_TAB_HEIGHT
        } else {
            TabsDefaults::MIN_TAB_HEIGHT
        };
        let icon_to_baseline = Dp(20.0).to_px();
        let size = ComputedData {
            width: width.clamp(content_width),
            height: height.clamp(spec_height.to_px().max(content_height + icon_to_baseline)),
        };
        let mut result = LayoutResult::new(size);
        match (text, icon) {
            (Some(text), Some(icon)) => {
                let text_baselines = text.text_baselines();
                let first = text_baselines.first.unwrap_or(text.height);
                let last = text_baselines.last.unwrap_or(first);
                let baseline_to_indicator = if first == last { Dp(14.0) } else { Dp(6.0) };
                let text_y = size.height - last - baseline_to_indicator.to_px() - Dp(3.0).to_px();
                let icon_y = text_y + first - icon.height - icon_to_baseline;
                result.place_child(
                    text,
                    PxPosition::new(Px((size.width.0 - text.width.0) / 2), text_y),
                );
                result.place_child(
                    icon,
                    PxPosition::new(Px((size.width.0 - icon.width.0) / 2), icon_y),
                );
            }
            (Some(content), None) | (None, Some(content)) => {
                let x = Px((size.width.0 - content.width.0) / 2);
                let y = Px((size.height.0 - content.height.0) / 2);
                result.place_child(content, PxPosition::new(x, y));
            }
            (None, None) => {}
        }
        Ok(result)
    }
}

#[derive(Clone)]
struct TabsLayout {
    args: TabsConfig,
    geometry: State<TabsGeometry>,
    controller: State<TabsController>,
}

impl PartialEq for TabsLayout {
    fn eq(&self, other: &Self) -> bool {
        self.args.selected == other.args.selected
            && self.args.variant == other.args.variant
            && self.args.indicator_height == other.args.indicator_height
            && self.args.indicator_min_width == other.args.indicator_min_width
            && self.args.indicator_max_width == other.args.indicator_max_width
            && self.args.min_tab_height == other.args.min_tab_height
            && self.args.tab_padding == other.args.tab_padding
            && self.args.scrollable == other.args.scrollable
            && self.args.edge_padding == other.args.edge_padding
            && self.args.min_scrollable_tab_width == other.args.min_scrollable_tab_width
    }
}

impl compost_ui::LayoutPolicy for TabsLayout {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let mut result = LayoutResult::default();
        let children = input.children();
        let parent_constraint = *input.parent_constraint().as_ref();

        let container = children[0];
        let divider = children[1];
        let indicator = children[2];
        let title_ids = &children[3..];
        let num_tabs = title_ids.len();
        let targets = title_ids
            .iter()
            .filter_map(|child| child.parent_data::<TabFocusData>(input))
            .collect::<Vec<_>>();
        if self
            .controller
            .with(|controller| controller.targets != targets)
        {
            self.controller
                .with_mut(|controller| controller.sync_targets(targets));
        }
        let active_tab = self
            .controller
            .with(|controller| controller.active_tab())
            .min(num_tabs.saturating_sub(1));
        let reveal_tab = self
            .controller
            .with(|controller| {
                controller.focused_requester.and_then(|requester| {
                    controller
                        .targets
                        .iter()
                        .position(|target| target.requester == requester)
                })
            })
            .unwrap_or(active_tab);

        let title_padding = title_ids
            .iter()
            .map(|title| {
                title
                    .parent_data::<TabIndicatorPadding>(input)
                    .map_or(0.0, |padding| padding.0.to_px().to_f32() * 2.0)
            })
            .collect::<Vec<_>>();
        let indicator_min_width: Px = self.args.indicator_min_width.into();
        let available_width = parent_constraint.width.resolve_max();

        let is_scrollable = self.args.scrollable || available_width.is_none();
        let match_content_size = matches!(self.args.variant, TabsVariant::Primary);

        let (
            final_width,
            strip_width_total,
            tab_widths,
            tab_lefts,
            indicator_widths,
            titles_max_height,
            scroll_target,
        ): (Px, Px, Vec<Px>, Vec<Px>, Vec<Px>, Px, Px) = if !is_scrollable {
            let final_width = available_width.unwrap_or(Px(0));
            let tab_width = if num_tabs == 0 {
                Px(0)
            } else {
                Px(final_width.0 / num_tabs as i32)
            };
            let tab_widths = vec![tab_width; num_tabs];

            let mut titles_max_height = Px(0);
            for (index, &title_id) in title_ids.iter().enumerate() {
                let result = title_id.probe(
                    input,
                    &Constraint::new(
                        AxisConstraint::exact(tab_widths[index]),
                        AxisConstraint::NONE,
                    ),
                )?;
                titles_max_height = titles_max_height.max(result.height);
            }

            let intrinsic_results: Vec<_> = title_ids
                .iter()
                .enumerate()
                .map(|(index, &id)| {
                    id.probe_intrinsic(
                        input,
                        &Constraint::new(
                            AxisConstraint::at_most(tab_widths[index]),
                            AxisConstraint::exact(titles_max_height),
                        ),
                    )
                })
                .collect::<Result<_, _>>()?;

            let indicator_widths: Vec<Px> = title_ids
                .iter()
                .enumerate()
                .map(|(idx, _id)| {
                    if match_content_size {
                        let intrinsic_width = intrinsic_results[idx].width.min(tab_widths[idx]);
                        let content_width =
                            (intrinsic_width.to_f32() - title_padding[idx]).max(0.0);
                        Px::saturating_from_f32(content_width).max(indicator_min_width)
                    } else {
                        tab_widths[idx]
                    }
                })
                .collect();

            let mut left = Px(0);
            let tab_lefts = tab_widths
                .iter()
                .map(|width| {
                    let current = left;
                    left += *width;
                    current
                })
                .collect::<Vec<_>>();

            (
                final_width,
                final_width,
                tab_widths,
                tab_lefts,
                indicator_widths,
                titles_max_height,
                Px(0),
            )
        } else {
            let min_tab_width: Px = self.args.min_scrollable_tab_width.into();
            let edge_padding: Px = self.args.edge_padding.into();

            let mut tab_widths = Vec::with_capacity(num_tabs);
            let mut titles_max_height = Px(0);
            for &title_id in title_ids {
                let result = title_id.probe(
                    input,
                    &Constraint::new(
                        AxisConstraint::at_least(min_tab_width),
                        AxisConstraint::NONE,
                    ),
                )?;
                tab_widths.push(result.width);
                titles_max_height = titles_max_height.max(result.height);
            }

            let intrinsic_results: Vec<_> = title_ids
                .iter()
                .map(|&id| {
                    id.probe_intrinsic(
                        input,
                        &Constraint::new(
                            AxisConstraint::NONE,
                            AxisConstraint::exact(titles_max_height),
                        ),
                    )
                })
                .collect::<Result<_, _>>()?;

            let mut indicator_widths = Vec::with_capacity(num_tabs);
            for (idx, &_title_id) in title_ids.iter().enumerate() {
                let tab_width = tab_widths.get(idx).copied().unwrap_or(Px(0));
                if match_content_size {
                    let intrinsic_width = intrinsic_results[idx].width.min(tab_width);
                    let content_width = (intrinsic_width.to_f32() - title_padding[idx]).max(0.0);
                    let indicator_width =
                        Px::saturating_from_f32(content_width).max(indicator_min_width);
                    indicator_widths.push(indicator_width);
                } else {
                    indicator_widths.push(tab_width);
                }
            }

            let mut tab_lefts = Vec::with_capacity(num_tabs);
            let mut left = edge_padding;
            for width in &tab_widths {
                tab_lefts.push(left);
                left += *width;
            }

            let strip_width_total = left + edge_padding;
            let final_width = available_width.unwrap_or(strip_width_total);

            let max_scroll = (strip_width_total - final_width).max(Px(0));
            let should_update_scroll_bounds = self.controller.with(|c| {
                if c.tab_row_scroll_max != max_scroll {
                    return true;
                }
                let value = c.animation.borrow().tab_row_scroll_offset.value;
                !(0.0..=max_scroll.to_f32()).contains(&value)
            });
            if should_update_scroll_bounds {
                self.controller
                    .with_mut(|c| c.set_tab_row_scroll_bounds(max_scroll));
            }

            let selected_left = tab_lefts.get(reveal_tab).copied().unwrap_or(edge_padding);
            let selected_width = tab_widths.get(reveal_tab).copied().unwrap_or(Px(0));
            let selected_center = selected_left + Px(selected_width.0.saturating_div(2));
            let target_scroll_f = (selected_center.to_f32() - final_width.to_f32() / 2.0)
                .clamp(0.0, max_scroll.to_f32());
            let scroll_target = Px::saturating_from_f32(target_scroll_f);

            (
                final_width,
                strip_width_total,
                tab_widths,
                tab_lefts,
                indicator_widths,
                titles_max_height,
                scroll_target,
            )
        };

        if is_scrollable {
            let should_update_tab_row_scroll_target = self.controller.with(|c| {
                !c.tab_row_scroll_user_overridden
                    && (!c.tab_row_scroll_initialized
                        || (c.animation.borrow().tab_row_scroll_offset.target
                            - scroll_target.to_f32())
                        .abs()
                            > f32::EPSILON)
            });
            if should_update_tab_row_scroll_target {
                self.controller
                    .with_mut(|c| c.set_tab_row_scroll_target(scroll_target));
            }
        }

        {
            let desired_width = indicator_widths.get(active_tab).copied().unwrap_or(Px(0));
            let clamped_width = clamp_px(
                desired_width,
                self.args.indicator_min_width.into(),
                self.args.indicator_max_width.map(|v| v.into()),
            );
            if !is_scrollable
                && self
                    .controller
                    .with(|controller| controller.tab_row_scroll_max != Px(0))
            {
                self.controller
                    .with_mut(|controller| controller.set_tab_row_scroll_bounds(Px(0)));
            }

            let tab_left = tab_lefts.get(active_tab).copied().unwrap_or(Px(0));
            let tab_width = tab_widths.get(active_tab).copied().unwrap_or(Px(0));

            let centered_x = tab_left + Px((tab_width.0 - clamped_width.0) / 2);

            let should_update_indicator_targets = self.controller.with(|c| {
                let animation = c.animation.borrow();
                !c.indicator_initialized
                    || (animation.indicator_width.target - clamped_width.to_f32()).abs()
                        > f32::EPSILON
                    || (animation.indicator_x.target - centered_x.to_f32()).abs() > f32::EPSILON
            });
            if should_update_indicator_targets {
                self.controller
                    .with_mut(|c| c.set_indicator_targets(clamped_width, centered_x));
            }
        }
        let current_geometry = self.controller.with(|c| c.animation.borrow().geometry());
        self.geometry.set_if_changed(current_geometry);
        let TabsGeometry {
            indicator_width,
            indicator_x,
            scroll,
        } = self.geometry.get();
        let current_scroll_px = if is_scrollable { scroll } else { Px(0) };

        let indicator_height: Px = self.args.indicator_height.into();
        let indicator_constraint = Constraint::new(
            AxisConstraint::exact(indicator_width),
            AxisConstraint::exact(indicator_height),
        );
        let _ = indicator.measure(input, &indicator_constraint)?;

        let divider_height: Px = TabsDefaults::DIVIDER_HEIGHT.into();
        let divider_width = if is_scrollable {
            strip_width_total
        } else {
            final_width
        };
        let divider_constraint = Constraint::new(
            AxisConstraint::exact(divider_width),
            AxisConstraint::exact(divider_height),
        );
        let _ = divider.measure(input, &divider_constraint)?;

        let tab_bar_height = titles_max_height.max(self.args.min_tab_height.into());
        let should_update_tab_bar_height =
            self.controller.with(|c| c.tab_bar_height != tab_bar_height);
        if should_update_tab_bar_height {
            self.controller
                .with_mut(|c| c.set_tab_bar_height(tab_bar_height));
        }
        let final_height = tab_bar_height;
        let title_offset_y = Px((tab_bar_height.0 - titles_max_height.0) / 2).max(Px(0));

        for (idx, &title_id) in title_ids.iter().enumerate() {
            let _ = title_id.measure(
                input,
                &Constraint::new(
                    AxisConstraint::exact(tab_widths.get(idx).copied().unwrap_or(Px(0))),
                    AxisConstraint::exact(tab_bar_height),
                ),
            )?;
        }

        let container_constraint = Constraint::new(
            AxisConstraint::exact(final_width),
            AxisConstraint::exact(tab_bar_height),
        );
        let _ = container.measure(input, &container_constraint)?;

        for (i, &title_id) in title_ids.iter().enumerate() {
            let x = tab_lefts.get(i).copied().unwrap_or(Px(0)) - current_scroll_px;
            result.place_child(title_id, PxPosition::new(x, title_offset_y));
        }

        result.place_child(container, PxPosition::new(Px(0), Px(0)));
        result.place_child(
            divider,
            PxPosition::new(
                if is_scrollable {
                    -current_scroll_px
                } else {
                    Px(0)
                },
                tab_bar_height - divider_height,
            ),
        );
        result.place_child(
            indicator,
            PxPosition::new(
                indicator_x - current_scroll_px,
                tab_bar_height - indicator_height,
            ),
        );

        Ok(result.with_size(ComputedData {
            width: final_width,
            height: final_height,
        }))
    }
}

impl compost_ui::DrawModifierNode for TabsLayout {
    fn draw(
        &self,
        ctx: &mut compost_ui::DrawModifierContext<'_, '_>,
        content: &mut dyn compost_ui::DrawModifierContent,
    ) {
        let input = &mut *ctx.render_input;
        input.metadata_mut().set_clips_children(true);
        content.draw(input);
    }
}

/// # tabs
///
/// Renders a Material tab row.
///
/// ## Usage
///
/// Show a row of related destinations and render the selected page outside the
/// tab row.
///
/// ## Parameters
///
/// - `modifier` — modifier chain applied to the tabs subtree.
/// - `variant` — visual variant of the tab row.
/// - `activation_mode` — manual activation by default, or selection with
///   arrows.
/// - `motion` — optional tab indicator and content color motion.
/// - `selected` — index of the active tab.
/// - `on_select` — invoked with the index of a newly activated tab.
/// - `indicator` — optional custom content in the animated indicator bounds.
/// - `indicator_color` — optional override for the active indicator color.
/// - `container_color` — optional override for the tab row background color.
/// - `active_content_color` — optional override for active tab content color.
/// - `inactive_content_color` — optional override for inactive tab content
///   color.
/// - `indicator_height` — optional override for the indicator height.
/// - `indicator_min_width` — optional override for the minimum indicator width.
/// - `indicator_max_width` — optional override for the maximum indicator width.
/// - `min_tab_height` — optional override for the minimum tab height.
/// - `tab_padding` — optional override for the per-tab horizontal padding.
/// - `enabled` — whether the tab row is interactive.
/// - `disabled_content_color` — optional override for disabled tab content
///   color.
/// - `divider_color` — optional override for the divider color.
/// - `scrollable` — use content widths and horizontal scrolling. Fixed rows
///   divide the available width equally among their tabs.
/// - `edge_padding` — optional override for scrollable edge padding.
/// - `min_scrollable_tab_width` — optional override for minimum scrollable tab
///   width.
/// - `content` — tab declarations rendered inside the tab row.
///
/// ## Examples
///
/// ```
/// use compost_components::md3::{
///     tabs::{tab, tabs},
///     text::text,
///     theme::material_theme,
/// };
/// use compost_ui::{remember, compost};
///
/// #[compost]
/// fn demo() {
///     material_theme().child(|| {
///     let selected = remember(|| 1usize);
///     let active_tab = selected.get();
///
///     tabs(selected.get()).on_select(move |index| selected.set(index)).content(move |row| {
///         tab(row)
///             .label("Flights");
///         tab(row)
///             .label("Hotel");
///     });
///
///     if active_tab == 0 {
///         text("Content for Flights");
///     } else {
///         text("Content for Hotel");
///     }
///     });
/// }
/// ```
#[compost]
pub fn tabs(
    selected: usize,
    on_select: Option<CallbackWith<usize>>,
    modifier: Option<Modifier>,
    variant: Option<TabsVariant>,
    activation_mode: Option<TabActivationMode>,
    motion: Option<TabsMotion>,
    indicator_color: Option<Color>,
    indicator: Option<RenderSlot>,
    container_color: Option<Color>,
    active_content_color: Option<Color>,
    inactive_content_color: Option<Color>,
    indicator_height: Option<Dp>,
    indicator_min_width: Option<Dp>,
    indicator_max_width: Option<Dp>,
    min_tab_height: Option<Dp>,
    tab_padding: Option<Dp>,
    enabled: Option<bool>,
    disabled_content_color: Option<Color>,
    divider_color: Option<Color>,
    scrollable: Option<bool>,
    edge_padding: Option<Dp>,
    min_scrollable_tab_width: Option<Dp>,
    content: Option<RenderSlotWith<TabRow>>,
) {
    let modifier = modifier.unwrap_or_default();
    let variant = variant.unwrap_or_default();
    let scrollable = scrollable.unwrap_or(false);
    let scheme = use_context::<MaterialTheme>()
        .expect("MaterialTheme must be provided")
        .get()
        .color_scheme;
    let config = TabsConfig {
        selected,
        on_select,
        modifier,
        variant,
        indicator_color: indicator_color.unwrap_or(scheme.primary),
        indicator,
        container_color: container_color.unwrap_or(scheme.surface),
        active_content_color: active_content_color.unwrap_or(match variant {
            TabsVariant::Primary => scheme.primary,
            TabsVariant::Secondary => scheme.on_surface,
        }),
        inactive_content_color: inactive_content_color.unwrap_or(scheme.on_surface_variant),
        indicator_height: indicator_height.unwrap_or(match variant {
            TabsVariant::Primary => TabsDefaults::INDICATOR_HEIGHT,
            TabsVariant::Secondary => TabsDefaults::SECONDARY_INDICATOR_HEIGHT,
        }),
        indicator_min_width: indicator_min_width.unwrap_or(TabsDefaults::INDICATOR_MIN_WIDTH),
        indicator_max_width,
        min_tab_height: min_tab_height.unwrap_or(TabsDefaults::MIN_TAB_HEIGHT),
        tab_padding: tab_padding.unwrap_or(TabsDefaults::TAB_PADDING),
        enabled: enabled.unwrap_or(true),
        disabled_content_color: disabled_content_color
            .unwrap_or_else(|| TabsDefaults::disabled_content_color(&scheme)),
        divider_color: divider_color.unwrap_or(scheme.outline_variant),
        scrollable,
        edge_padding: edge_padding.unwrap_or(TabsDefaults::SCROLLABLE_EDGE_PADDING),
        min_scrollable_tab_width: min_scrollable_tab_width
            .unwrap_or(TabsDefaults::SCROLLABLE_MIN_TAB_WIDTH),
    };
    // The selected index is owned by the caller; the tab row only mirrors it to
    // drive the indicator and scroll animation.
    let controller = remember(|| TabsController::new(0));
    let density = compost_ui::dp::scale_factor();
    if controller.with(|controller| controller.density != density) {
        controller.with_mut(|controller| controller.update_density(density));
    }
    let activation_mode = activation_mode.unwrap_or_default();
    let motion = motion.unwrap_or_default();
    if controller.with(|controller| controller.motion != motion) {
        controller.with_mut(|controller| controller.motion = motion);
    }
    if controller.with(|controller| controller.activation_mode != activation_mode) {
        controller.with_mut(|controller| controller.activation_mode = activation_mode);
    }
    if controller.with(|controller| controller.pending_focus.is_some()) {
        let requester = controller.with_mut(|controller| controller.pending_focus.take());
        if let Some(requester) = requester {
            requester.request_focus();
            focus::defer_keyboard_until_layout();
        }
    }
    if controller.with(|controller| controller.active_tab()) != selected {
        controller.with_mut(|controller| controller.sync_selected(selected));
    }
    let geometry = remember(TabsGeometry::default);
    let motion_request = controller.with(|controller| controller.motion_request);
    launch((motion_request, motion), async move {
        while controller.with(|controller| controller.animation.borrow().is_animating(motion)) {
            let now = with_frame_time(|now| now).await;
            let position = controller.with(|controller| {
                let mut animation = controller.animation.borrow_mut();
                animation.advance(motion, now);
                animation.geometry()
            });
            geometry.set_if_changed(position);
        }
    });
    let body = tabs_content()
        .args(config)
        .controller(controller)
        .geometry(geometry)
        .motion(motion);
    if let Some(content) = content {
        body.content_shared(content);
    }
}

#[compost]
fn tabs_content(
    args: Option<TabsConfig>,
    controller: Option<State<TabsController>>,
    geometry: Option<State<TabsGeometry>>,
    motion: Option<TabsMotion>,
    content: Option<RenderSlotWith<TabRow>>,
) {
    let args = args.expect("tabs_content requires args to be set");
    let live = remember(|| args.clone());
    if live.with(|value| value != &args) {
        live.set(args.clone());
    }
    let controller = controller.expect("tabs_content requires controller to be set");
    let geometry = geometry.expect("tabs_content requires geometry");
    let motion = motion.unwrap_or_default();

    let layout_args = args.clone();
    let modifier = args
        .modifier
        .clone()
        .push_semantics(TabListSemantics)
        .focus_group(None)
        .on_focus_changed(move |state: FocusState| {
            if !state.has_focus()
                && controller.with(|controller| controller.focused_requester.is_some())
            {
                controller.with_mut(|controller| controller.set_focused_requester(None));
                focus::defer_keyboard_until_layout();
            }
        })
        .pointer_input(controller, move |mut scope| async move {
            detect_scroll_gestures(
                &mut scope,
                ScrollGestureConfig::default(),
                |event, _, scroll| {
                    let is_scrollable = controller.with(|c| c.tab_row_scroll_max() > Px(0));
                    if is_scrollable {
                        let cursor_in_tab_bar = if let Some(pos) = event.cursor_position {
                            let within_x = pos.x >= 0.0 && pos.x < event.size.width.0 as f32;
                            let within_y = pos.y >= 0.0
                                && pos.y < controller.with(|c| c.tab_bar_height()).0 as f32;
                            within_x && within_y
                        } else {
                            false
                        };

                        if cursor_in_tab_bar {
                            let (dx, dy) = scroll.viewport_delta(compost_ui::PxSize {
                                width: event.size.width,
                                height: controller.with(|c| c.tab_bar_height()),
                            });
                            let delta = if dx.abs() >= 0.01 { dx } else { dy };
                            if delta.abs() >= 0.01 {
                                controller.with_mut(|c| {
                                    let current = c.animation.borrow().tab_row_scroll_offset.target;
                                    let max = c.tab_row_scroll_max().to_f32();
                                    let next = (current - delta).clamp(0.0, max);
                                    c.set_tab_row_scroll_immediate(Px::saturating_from_f32(next));
                                });
                                geometry.set_if_changed(
                                    controller.with(|c| c.animation.borrow().geometry()),
                                );
                                scroll.delta_x = 0.0;
                                scroll.delta_y = 0.0;
                            }
                        }
                    }
                },
            )
            .await;
        });

    let policy = TabsLayout {
        args: layout_args,
        controller,
        geometry,
    };
    compost_ui::layout::layout(policy.clone())
        .modifier(modifier)
        .draw(policy)
        .child(move || {
            let args = live.get();
            let ripple_color = TabsDefaults::ripple_color(args.active_content_color);
            let indicator_shape = match args.variant {
                TabsVariant::Primary => Shape::RoundedRectangle {
                    top_left: RoundedCorner::manual(Dp(3.0), 3.0),
                    top_right: RoundedCorner::manual(Dp(3.0), 3.0),
                    bottom_right: RoundedCorner::manual(Dp(0.0), 3.0),
                    bottom_left: RoundedCorner::manual(Dp(0.0), 3.0),
                },
                TabsVariant::Secondary => Shape::RECTANGLE,
            };
            surface()
                .style(args.container_color.into())
                .modifier(Modifier::new().fill_max_size())
                .shape(Shape::RECTANGLE)
                .child(|| {});

            super::divider::horizontal_divider()
                .thickness(TabsDefaults::DIVIDER_HEIGHT)
                .color(args.divider_color);

            if let Some(indicator) = args.indicator.clone() {
                crate::boxed::boxed()
                    .modifier(Modifier::new().fill_max_size())
                    .children_shared(indicator);
            } else {
                surface()
                    .style(args.indicator_color.into())
                    .modifier(Modifier::new().fill_max_size())
                    .shape(indicator_shape)
                    .child(|| {});
            }

            let composition = TabRow {
                controller,
                selected: args.selected,
                on_select: args.on_select,
                enabled: args.enabled,
                active_content_color: args.active_content_color,
                inactive_content_color: args.inactive_content_color,
                disabled_content_color: args.disabled_content_color,
                ripple_color,
                motion,
                min_tab_height: args.min_tab_height,
                tab_padding: args.tab_padding,
            };
            if let Some(content) = content {
                content.render(composition);
            }
        });
}

#[derive(Clone, PartialEq)]
struct TabTriggerArgs {
    controller: State<TabsController>,
    interaction: State<InteractionState>,
    title: TabTitle,
    enabled: bool,
    selected: bool,
    on_click: Option<Callback>,
    focus_requester: FocusRequester,
    animated_color: Option<State<ColorMotion>>,
    target_color: Color,
    ripple_color: Color,
    tab_height: Dp,
    tab_padding: Dp,
    accessibility_label: Option<String>,
}

#[compost]
fn tab_trigger(args: Option<TabTriggerArgs>) {
    let args = args.expect("tab_trigger requires args to be set");
    let live = remember(|| args.clone());
    if live.with(|value| value != &args) {
        live.set(args.clone());
    }
    let controller = args.controller;
    let requester = args.focus_requester;
    let target = TabFocusData {
        requester,
        selected: args.selected,
        enabled: args.enabled,
        activate: args.on_click.expect("tab activation"),
    };
    if controller.with(|controller| {
        controller
            .targets
            .iter()
            .any(|current| current.requester == requester && current != &target)
    }) {
        controller.with_mut(|controller| {
            let mut targets = controller.targets.clone();
            if let Some(current) = targets
                .iter_mut()
                .find(|current| current.requester == requester)
            {
                *current = target;
            }
            controller.sync_targets(targets);
        });
    }
    let tab_stop = controller.with(|controller| {
        if let Some(focused) = controller.focused_requester {
            focused == requester
        } else {
            args.selected
                || (!controller
                    .targets
                    .iter()
                    .any(|target| target.enabled && target.selected)
                    && controller
                        .targets
                        .iter()
                        .find(|target| target.enabled)
                        .is_some_and(|target| target.requester == requester))
        }
    });
    let mut tab_modifier = Modifier::new()
        .semantics(SemanticsArgs {
            selected: Some(args.selected),
            merge_descendants: true,
            ..Default::default()
        })
        .constrain(None, Some(AxisConstraint::at_least(args.tab_height.into())))
        .focus_group(None)
        .focus_properties(
            FocusProperties::new()
                .skip_traversal(!tab_stop)
                .can_focus(args.enabled),
        )
        .push_parent_value(target)
        .push_parent_value(TabIndicatorPadding(match &args.title {
            TabTitle::Custom(_) => Dp::ZERO,
            TabTitle::Label {
                text, text_content, ..
            } if text.is_some() || text_content.is_some() => args.tab_padding,
            TabTitle::Label { .. } => Dp::ZERO,
        }))
        .push_keyboard_input(TabNavigation {
            controller,
            requester,
        });

    if args.enabled {
        tab_modifier = tab_modifier.on_focus_event(move |focus_state: FocusState| {
            if focus_state.has_focus()
                && controller.with(|controller| controller.focused_requester != Some(requester))
            {
                controller.with_mut(|controller| controller.set_focused_requester(Some(requester)));
                focus::defer_keyboard_until_layout();
            }
        });
    }

    let accessibility_label = args.accessibility_label.clone();
    let ripple_color = args.ripple_color;
    let focus_requester = args.focus_requester;
    let on_click = args.on_click;

    surface()
        .style(Color::TRANSPARENT.into())
        .content_alignment(Alignment::Center)
        .modifier(tab_modifier)
        .ripple_color(ripple_color)
        .shape(Shape::RECTANGLE)
        .enabled(args.enabled)
        .interaction_state(args.interaction)
        .focus_requester(focus_requester)
        .accessibility_role(Role::Tab)
        .accessibility_focusable(args.enabled)
        .accessibility_label_optional(accessibility_label)
        .on_click_optional(on_click)
        .child(move || {
            let args = live.get();
            tab_title_content()
                .title(args.title)
                .tab_padding(args.tab_padding)
                .animated_color_optional(args.animated_color)
                .target_color(args.target_color);
        });
}

#[compost]
fn tab_title_content(
    title: Option<TabTitle>,
    tab_padding: Option<Dp>,
    animated_color: Option<State<ColorMotion>>,
    target_color: Option<Color>,
) {
    let title = title.expect("tab_title_content requires title to be set");
    let tab_padding = tab_padding.unwrap_or(TabsDefaults::TAB_PADDING);
    let current = animated_color
        .map(|color| color.with(ColorMotion::value))
        .or(target_color)
        .unwrap_or_default();
    provide_context(ContentColor { current }, move || match title {
        TabTitle::Custom(render) => render.render(),
        TabTitle::Label {
            text,
            icon,
            text_content,
            icon_content,
        } => {
            tab_label()
                .horizontal_text_padding(tab_padding)
                .text_optional(text)
                .icon_optional(icon)
                .text_content_optional(text_content)
                .icon_content_optional(icon_content);
        }
    });
}

#[cfg(test)]
mod tests {

    use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
    use compost_ui::{Dp, Modifier, Px, PxPosition, compost, remember};

    use crate::{
        animation::test_instant,
        column::column,
        md3::{
            lazy_list::lazy_column,
            theme::{MaterialTheme, material_theme},
        },
        spacer::spacer,
    };

    use super::{Spring1D, TabsController, tab, tab_label, tabs};

    #[derive(Clone, PartialEq)]
    struct TabLabelTextFixture {
        first: Px,
        last: Px,
    }

    impl compost_ui::LayoutPolicy for TabLabelTextFixture {
        fn measure(
            &self,
            _scope: &mut compost_ui::layout::MeasureScope<'_>,
        ) -> Result<compost_ui::LayoutResult, compost_ui::MeasurementError> {
            Ok(compost_ui::LayoutResult::new(compost_ui::ComputedData {
                width: Dp(32.0).to_px(),
                height: Dp(20.0).to_px(),
            })
            .with_text_baselines(self.first, self.last))
        }
    }

    #[compost]
    fn tab_label_baseline_fixture(multiline: bool) {
        tab_label()
            .text_content(move || {
                crate::boxed::boxed()
                    .modifier(Modifier::new().padding_all(Dp(2.0)))
                    .children(move || {
                        let (first, last) = if multiline { (7, 17) } else { (12, 12) };
                        compost_ui::layout::layout(TabLabelTextFixture {
                            first: Dp(f64::from(first)).to_px(),
                            last: Dp(f64::from(last)).to_px(),
                        })
                        .modifier(Modifier::new().semantics(
                            SemanticsArgs {
                                test_tag: Some("baseline-label".into()),
                                ..Default::default()
                            },
                        ));
                    });
            })
            .icon_content(|| {
                spacer().modifier(Modifier::new().size(Dp(24.0), Dp(24.0)).semantics(
                    SemanticsArgs {
                        test_tag: Some("baseline-icon".into()),
                        ..Default::default()
                    },
                ));
            });
    }

    #[test]
    fn tab_label_slots_align_icon_and_text_to_nested_baselines() {
        for (density, multiline, label, icon) in [
            (1.0, false, (18, 43), (22, 11)),
            (1.0, true, (18, 46), (22, 9)),
            (1.5, false, (27, 64), (33, 16)),
            (1.5, true, (27, 68), (33, 13)),
        ] {
            let snapshot = compost_ui::testing::UiTest::new()
                .viewport(225, 150)
                .scale_factor(density)
                .content(move || {
                    crate::boxed::boxed().children(move || {
                        tab_label_baseline_fixture(multiline);
                    });
                })
                .frame();
            snapshot.node("baseline-label").position(label.0, label.1);
            snapshot.node("baseline-icon").position(icon.0, icon.1);
        }
    }

    #[test]
    fn density_changes_preserve_in_flight_indicator_and_scroll_motion() {
        let mut original = TabsController::new(0);
        original.animation.get_mut().indicator_x = Spring1D {
            velocity: 20.0,
            target: 100.0,
            ..Spring1D::new(10.0)
        };
        original.animation.get_mut().indicator_width = Spring1D {
            velocity: 3.0,
            target: 60.0,
            ..Spring1D::new(24.0)
        };
        original.animation.get_mut().tab_row_scroll_offset = Spring1D {
            velocity: 10.0,
            target: 200.0,
            ..Spring1D::new(40.0)
        };
        original.tab_row_scroll_max = Px(1000);
        original.tab_bar_height = Px(48);
        original.animation.get_mut().last_frame = Some(test_instant(0));
        let mut scaled = original.clone();
        scaled.update_density(original.density * 1.5);
        original
            .animation
            .get_mut()
            .advance(original.motion, test_instant(16_666_667));
        scaled
            .animation
            .get_mut()
            .advance(scaled.motion, test_instant(16_666_667));
        for (before, after) in [
            (
                original.animation.borrow().indicator_x,
                scaled.animation.borrow().indicator_x,
            ),
            (
                original.animation.borrow().indicator_width,
                scaled.animation.borrow().indicator_width,
            ),
            (
                original.animation.borrow().tab_row_scroll_offset,
                scaled.animation.borrow().tab_row_scroll_offset,
            ),
        ] {
            assert!((after.value - before.value * 1.5).abs() < 0.0001);
            assert!((after.velocity - before.velocity * 1.5).abs() < 0.001);
            assert_eq!(after.target, before.target * 1.5);
        }
        assert_eq!(scaled.tab_row_scroll_max, Px(1500));
        assert_eq!(scaled.tab_bar_height, Px(72));
        scaled.update_density(original.density);
        assert!(
            (scaled.animation.borrow().indicator_x.value
                - original.animation.borrow().indicator_x.value)
                .abs()
                < 0.0001
        );
        assert!(scaled.animation.borrow().is_animating(scaled.motion));
    }

    #[compost]
    fn idle_tabs_probe() {
        material_theme().theme(MaterialTheme::default).child(|| {
            tabs_row();
        });
    }

    #[test]
    fn tabs_stop_rebuilding_after_the_indicator_settles() {
        let mut session = compost_ui::testing::UiTest::new()
            .content(idle_tabs_probe)
            .viewport(1000, 900);
        session.frame();
        session.frames(89);
        for _ in 0..8 {
            session.frames(1);
            assert_eq!(
                session
                    .work()
                    .count("tabs_row", compost_ui::testing::WorkPhase::Build),
                0
            );
        }
    }

    #[compost]
    fn tab_animation_page() {
        spacer().modifier(Modifier::new().height(Dp(11.0)));
    }

    #[compost]
    fn animated_tab_row_fixture(selected: compost_ui::State<usize>) {
        material_theme()
            .theme(MaterialTheme::default)
            .child(move || {
                column().children(move || {
                    tabs(selected.get())
                        .motion(super::TabsMotion::Tween)
                        .indicator(|| {
                            spacer().modifier(Modifier::new().semantics(SemanticsArgs {
                                test_tag: Some("animated-tab-indicator".into()),
                                ..Default::default()
                            }));
                        })
                        .content(|row| {
                            tab(row).label("First");
                            tab(row).label("Second");
                        });
                    tab_animation_page();
                });
            });
    }

    #[test]
    fn moving_tab_indicator_does_not_rebuild_the_row_or_page() {
        use std::time::Duration;

        use compost_ui::testing::{UiTest, WorkPhase};

        let ui = UiTest::new().viewport(320, 132).auto_advance(false);
        let selected = ui.state(0);
        let mut ui = ui.content(move || animated_tab_row_fixture(selected));
        let initial = ui.frame().node("animated-tab-indicator").bounds().x;
        selected.set(1);
        ui.frame();

        let mut previous = initial;
        let mut moved = false;
        for _ in 0..7 {
            let snapshot = ui.advance(Duration::from_millis(32));
            let x = snapshot.node("animated-tab-indicator").bounds().x;
            if x != previous {
                moved = true;
                for name in [
                    "tabs",
                    "tabs_content",
                    "tab",
                    "tab_trigger",
                    "tab_animation_page",
                ] {
                    assert_eq!(ui.work().count(name, WorkPhase::Build), 0, "{name}");
                }
            }
            previous = x;
        }
        assert!(moved, "the indicator must move during the test");
        assert!(previous > initial);
    }

    #[compost]
    fn tabs_row() {
        let selected = remember(|| 0usize);
        column().children(move || {
            tabs(selected.get())
                .on_select(move |index| selected.set(index))
                .content(move |row| {
                    tab(row).label("Flights");
                    tab(row).label("Hotels");
                    tab(row).label("Trains");
                });
            if selected.get() == 1 {
                spacer().modifier(Modifier::new().width(Dp(10.0)).height(Dp(10.0)).semantics(
                    SemanticsArgs {
                        test_tag: Some("hotels-active".to_string()),
                        ..Default::default()
                    },
                ));
            }
        });
    }

    #[compost]
    fn tabs_click_probe() {
        material_theme()
            .theme(MaterialTheme::default)
            .child(move || {
                lazy_column().item(move || {
                    tabs_row();
                });
            });
    }

    #[test]
    fn clicking_middle_tab_selects_middle_tab() {
        let mut session = compost_ui::testing::UiTest::new()
            .content(tabs_click_probe)
            .viewport(300, 200);
        session.frame();

        // Three equal tabs span the 300px viewport, so the middle tab covers
        // x in [100, 200] and its center is at x = 150.
        let position = PxPosition::new(Px::new(150), Px::new(24));
        session.pointer_move(compost_ui::MOUSE_POINTER_ID, position);
        session.frames(1);
        session.click_at(position);
        session.frames(37).node("hotels-active").exists();
    }

    #[test]
    fn fixed_tabs_leave_undivided_pixels_at_the_end_of_the_row() {
        let mut ui = compost_ui::testing::UiTest::new()
            .viewport(322, 100)
            .content(|| {
                material_theme().child(|| {
                    tabs(0).content(|row| {
                        tab(row).label("Flights");
                        tab(row).label("Hotels");
                        tab(row).label("Trains");
                    });
                });
            });
        ui.frame();
        let tree = ui.inspect_accessibility().unwrap();
        let bounds: Vec<_> = tree
            .reading_order()
            .filter(|(_, node)| node.role() == compost_ui::accesskit::Role::Tab)
            .map(|(_, node)| {
                let rect = node.bounds().unwrap();
                (rect.x0, rect.x1)
            })
            .collect();
        assert_eq!(bounds, [(0.0, 107.0), (107.0, 214.0), (214.0, 321.0)]);
    }
}

#[cfg(test)]
mod custom_title_tests {

    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Dp, Modifier, Px, State, compost, remember};

    use crate::{md3::theme::material_theme, spacer::spacer};

    use super::{TabsController, tab, tabs};

    #[derive(Clone, Copy, Default)]
    struct FixtureHandles {
        controller: Option<State<TabsController>>,
        selected: Option<State<usize>>,
        scrollable: Option<State<bool>>,
    }

    #[compost]
    fn fixture(observed: compost_ui::testing::TestProbe<FixtureHandles>) {
        let selected = remember(|| 0usize);
        let scrollable = remember(|| false);
        observed.with_mut(|handles| handles.selected = Some(selected));
        observed.with_mut(|handles| handles.scrollable = Some(scrollable));
        material_theme().child(move || {
            let observed = observed.clone();
            tabs(selected.get())
                .on_select(move |index| selected.set(index))
                .scrollable(scrollable.get())
                .modifier(Modifier::new().width(Dp(300.0)))
                .content(move |row| {
                    observed.with_mut(|handles| handles.controller = Some(row.controller));
                    tab(row).accessibility_label("Eighty").title(|| {
                        spacer().modifier(Modifier::new().width(Dp(80.0)).height(Dp(24.0)));
                    });
                    tab(row).accessibility_label("One twenty").title(|| {
                        spacer().modifier(Modifier::new().width(Dp(120.0)).height(Dp(24.0)));
                    });
                });
        });
    }

    #[test]
    fn primary_custom_title_indicator_uses_unpadded_slot_width_in_both_row_modes() {
        let observed = compost_ui::testing::TestProbe::default();
        let mut session = compost_ui::testing::UiTest::new()
            .content(|| fixture(observed.clone()))
            .viewport(300, 100);
        session.frame();
        let selected = observed.get().selected.unwrap();
        let scrollable = observed.get().scrollable.unwrap();
        let controller = observed.get().controller.unwrap();
        for scrolling in [false, true] {
            scrollable.set(scrolling);
            for (index, width) in [(0, 80), (1, 120)] {
                selected.set(index);
                session.frames(90);
                assert_eq!(
                    controller.with(|c| c.animation.borrow().geometry().indicator_width),
                    Px(width)
                );
            }
        }
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod small_custom_title_tests {
    use std::time::Duration;

    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{
        Color, Dp, Modifier, Px, State,
        accesskit::{Action, Node, NodeId, Role},
        compost, remember,
        testing::UiTest,
    };

    use crate::{
        md3::theme::{MaterialTheme, material_theme},
        modifier::ModifierExt as _,
        spacer::spacer,
    };

    use super::{TabsController, tab, tabs};

    #[derive(Clone, Copy, Default)]
    struct FixtureHandles {
        controller: Option<State<TabsController>>,
        selected: Option<State<usize>>,
        scrollable: Option<State<bool>>,
    }

    #[compost]
    fn fixture(observed: compost_ui::testing::TestProbe<FixtureHandles>) {
        let selected = remember(|| 0usize);
        let scrollable = remember(|| false);
        observed.with_mut(|handles| handles.selected = Some(selected));
        observed.with_mut(|handles| handles.scrollable = Some(scrollable));
        material_theme()
            .theme(|| {
                let mut theme = MaterialTheme::default();
                theme.color_scheme.primary = Color::RED;
                theme.color_scheme.surface = Color::WHITE;
                theme
            })
            .child(move || {
                let observed = observed.clone();
                tabs(selected.get())
                    .on_select(move |index| selected.set(index))
                    .scrollable(scrollable.get())
                    .min_scrollable_tab_width(Dp::ZERO)
                    .edge_padding(Dp::ZERO)
                    .modifier(Modifier::new().width(Dp(300.0)))
                    .content(move |row| {
                        observed.with_mut(|handles| handles.controller = Some(row.controller));
                        tab(row).accessibility_label("Small title").title(|| {
                            spacer().modifier(
                                Modifier::new()
                                    .width(Dp(32.0))
                                    .height(Dp(16.0))
                                    .background(Color::BLUE),
                            );
                        });
                        tab(row).accessibility_label("Minimum title").title(|| {
                            spacer().modifier(
                                Modifier::new()
                                    .width(Dp(16.0))
                                    .height(Dp(16.0))
                                    .background(Color::BLUE),
                            );
                        });
                    });
            });
    }

    fn node(renderer: &UiTest, label: &str, role: Role) -> (NodeId, Node) {
        renderer
            .accessibility_snapshot()
            .unwrap()
            .nodes
            .into_iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(label))
            .unwrap_or_else(|| panic!("missing {role:?} {label}"))
    }

    #[test]
    #[ignore = "requires a native GPU adapter"]
    fn gpu_small_custom_title_indicators_exclude_minimum_interactive_padding() {
        crate::test_utils::run_isolated_test(
            "md3::tabs::small_custom_title_tests::gpu_small_custom_title_indicators_exclude_minimum_interactive_padding",
            || {
                let observed = compost_ui::testing::TestProbe::default();
                let mut renderer = UiTest::new()
                    .viewport(300, 100)
                    .frame_step(Duration::from_millis(20))
                    .rendered(crate::CompostComponents)
                    .content(|| fixture(observed.clone()));
                renderer.frames(12);
                let selected = observed.get().selected.unwrap();
                let scrollable = observed.get().scrollable.unwrap();
                let controller = observed.get().controller.unwrap();
                for scrolling in [false, true] {
                    scrollable.set(scrolling);
                    renderer.frames(90);
                    for (index, label, visual_width, indicator_width) in
                        [(0, "Small title", 32, 32), (1, "Minimum title", 16, 24)]
                    {
                        let target_node = node(&renderer, label, Role::Tab).0;
                        assert!(renderer.accessibility_action(target_node, Action::Click));
                        renderer.frames(90);
                        assert_eq!(selected.get(), index);
                        assert_eq!(
                            renderer.accessibility_snapshot().unwrap().focus,
                            target_node
                        );
                        compost_ui::focus::clear_focus(true);
                        renderer.frames(12);
                        assert_ne!(
                            renderer.accessibility_snapshot().unwrap().focus,
                            target_node
                        );
                        assert_eq!(selected.get(), index);
                        let target = node(&renderer, label, Role::Tab).1.bounds().unwrap();
                        assert_eq!(target.x1 - target.x0, if scrolling { 48.0 } else { 150.0 });
                        assert_eq!(target.y1 - target.y0, 48.0);
                        let center = (target.x0 + target.x1) * 0.5;
                        assert_eq!(
                            controller.with(|c| c.animation.borrow().geometry().indicator_width),
                            Px(indicator_width)
                        );
                        let pixels = renderer.read_pixels();
                        let width = renderer.physical_size().width;
                        let mut visual = Vec::new();
                        for y in target.y0 as u32..target.y1 as u32 {
                            for x in target.x0 as u32..target.x1 as u32 {
                                let offset = ((y * width + x) * 4) as usize;
                                if pixels[offset] < 30
                                    && pixels[offset + 1] < 30
                                    && pixels[offset + 2] > 240
                                {
                                    visual.push((x, y));
                                }
                            }
                        }
                        assert!(
                            !visual.is_empty(),
                            "no blue title paint within {target:?} after clearing focus"
                        );
                        let left = visual.iter().map(|(x, _)| *x).min().unwrap();
                        let right = visual.iter().map(|(x, _)| *x).max().unwrap() + 1;
                        let top = visual.iter().map(|(_, y)| *y).min().unwrap();
                        let bottom = visual.iter().map(|(_, y)| *y).max().unwrap() + 1;
                        assert_eq!(
                            (right - left, bottom - top),
                            (visual_width as u32, 16),
                            "title paint bbox={:?}",
                            (left, top, right, bottom)
                        );
                        assert_eq!(visual.len(), visual_width * 16);
                        assert_eq!((f64::from(left) + f64::from(right)) * 0.5, center);
                        assert_eq!(
                            (f64::from(top) + f64::from(bottom)) * 0.5,
                            (target.y0 + target.y1) * 0.5,
                            "the full natural title paint must remain centered within the interaction target",
                        );
                        let y = target.y1 as u32 - 1;
                        let painted = (0..width)
                            .filter(|x| {
                                let offset = ((y * width + x) * 4) as usize;
                                pixels[offset] > 240
                                    && pixels[offset + 1] < 30
                                    && pixels[offset + 2] < 30
                            })
                            .collect::<Vec<_>>();
                        assert_eq!(painted.len(), indicator_width as usize);
                        assert_eq!(
                            (f64::from(*painted.first().unwrap())
                                + f64::from(*painted.last().unwrap())
                                + 1.0)
                                * 0.5,
                            center,
                            "the visual indicator must remain centered within the full interaction target",
                        );
                    }
                }
            },
        );
    }
}
