use compost_foundation::modifier::{InteractionVisualState, ModifierExt as _};
use compost_ui::{
    Color, MOUSE_POINTER_ID, Modifier, PlacementModifierNode, PressKeyEventType, PxPosition, State,
    accesskit::{Orientation, Rect, Role},
    compost, focus,
    modifier::{FocusModifierExt as _, ModifierCapabilityExt as _},
    remember,
    testing::{UiTest, text_matches},
};

use crate::{
    boxed::boxed,
    md3::theme::{MaterialTheme, material_theme},
    modifier::ModifierExt as _,
    test_utils::{assert_pixels_near, pixel_near},
};

use super::{SliderOrientation, SliderSize, centered_slider, range_slider, slider};

#[compost]
fn replaceable_slider_controller(controller: State<super::SliderController>) {
    material_theme().child(move || {
        slider(0.5)
            .controller(controller)
            .accessibility_label("Replaceable slider");
    });
}

#[test]
fn slider_rebinds_focus_after_controller_replacement() {
    let ui = UiTest::new().viewport(320, 80);
    let controller = ui.state(super::SliderController::new());
    let mut ui = ui.content(move || replaceable_slider_controller(controller));
    ui.frame();
    let (id, _) = ui.accessibility_node("Replaceable slider");
    assert!(ui.accessibility_action(id, compost_ui::accesskit::Action::Focus));
    ui.frame();
    assert!(ui.run(|| controller.with(super::SliderController::is_focused)));

    ui.run(|| controller.set(super::SliderController::new()));
    ui.frame();
    let (id, _) = ui.accessibility_node("Replaceable slider");
    assert!(ui.accessibility_action(id, compost_ui::accesskit::Action::Focus));
    ui.frame();
    assert!(ui.run(|| controller.with(super::SliderController::is_focused)));
}

#[compost]
fn slider_bounds_fixture(
    orientation: SliderOrientation,
    explicit_cross: Option<super::Dp>,
    observed: compost_ui::testing::TestProbe<Option<compost_ui::FloatRect>>,
) {
    let modifier = match (orientation, explicit_cross) {
        (SliderOrientation::Horizontal, Some(cross)) => {
            Modifier::new().fill_max_width().height(cross)
        }
        (SliderOrientation::Horizontal, None) => Modifier::new().fill_max_width(),
        (SliderOrientation::Vertical, Some(cross)) => {
            Modifier::new().fill_max_height().width(cross)
        }
        (SliderOrientation::Vertical, None) => Modifier::new().fill_max_height(),
    };
    material_theme().child(move || {
        let observed = observed.clone();
        let modifier = modifier.clone();
        boxed().children(move || {
            let observed = observed.clone();
            slider(1.0)
                .orientation(orientation)
                .value_range(0.0..=3.0)
                .accessibility_label("Slider geometry")
                .modifier(modifier.clone().on_layout_coordinates(
                    move |coordinates: compost_ui::LayoutCoordinates| {
                        observed.set(Some(coordinates.window_bounds()));
                    },
                ));
        });
    });
}

#[test]
fn slider_semantics_extension_respects_rectangular_parent_clip() {
    let observed = compost_ui::testing::TestProbe::default();
    let mut ui = UiTest::new().viewport(320, 100).record_scene().content(|| {
        let observed = observed.clone();
        boxed()
            .modifier(Modifier::new().clip_to_bounds())
            .children(move || {
                slider_bounds_fixture(SliderOrientation::Horizontal, observed.clone());
            });
    });
    ui.frames(2);
    let (_, node) = ui.accessibility_node("Slider geometry");
    let bounds = node.bounds().expect("slider semantics bounds");
    assert_eq!(
        (bounds.x0, bounds.y0, bounds.x1, bounds.y1),
        (0.0, 2.0, 320.0, 46.0)
    );
}

#[test]
fn slider_outer_layout_and_semantics_use_separate_bounds() {
    for (orientation, explicit_cross, viewport, layout, semantics) in [
        (
            SliderOrientation::Horizontal,
            None,
            (320, 100),
            (320.0, 48.0),
            (-10.0, 2.0, 330.0, 46.0),
        ),
        (
            SliderOrientation::Horizontal,
            Some(super::Dp(48.0)),
            (320, 100),
            (320.0, 48.0),
            (-10.0, 2.0, 330.0, 46.0),
        ),
        (
            SliderOrientation::Horizontal,
            Some(super::Dp(60.0)),
            (320, 100),
            (320.0, 60.0),
            (-10.0, 8.0, 330.0, 52.0),
        ),
        (
            SliderOrientation::Horizontal,
            None,
            (320, 40),
            (320.0, 48.0),
            (-10.0, 0.0, 330.0, 40.0),
        ),
        (
            SliderOrientation::Vertical,
            None,
            (100, 320),
            (48.0, 320.0),
            (2.0, -10.0, 46.0, 330.0),
        ),
    ] {
        let observed = compost_ui::testing::TestProbe::default();
        let mut ui = UiTest::new().viewport(viewport.0, viewport.1).content(|| {
            slider_bounds_fixture(orientation, observed.clone())
                .explicit_cross_optional(explicit_cross);
        });
        ui.frames(2);
        let bounds = observed.get().expect("slider layout coordinates");
        let y = if viewport.1 == 40 { -4.0 } else { 0.0 };
        assert_eq!(
            (bounds.x, bounds.y, bounds.width, bounds.height),
            (0.0, y, layout.0, layout.1)
        );
        let (_, node) = ui.accessibility_node("Slider geometry");
        let bounds = node.bounds().expect("slider semantics bounds");
        assert_eq!((bounds.x0, bounds.y0, bounds.x1, bounds.y1), semantics);
    }
}

#[derive(Clone, Default)]
struct KotlinSliderTrace {
    values: Vec<f32>,
    finished: usize,
}

#[compost]
fn kotlin_slider_trace_fixture(trace: compost_ui::testing::TestProbe<KotlinSliderTrace>) {
    let value = remember(|| 1.0_f32);
    material_theme().child(move || {
        let changes = trace.clone();
        let finished = trace.clone();
        crate::column::column().children(move || {
            crate::spacer::spacer().modifier(Modifier::new().height(super::Dp(20.0)));
            slider(value)
                .modifier(Modifier::new().size(super::Dp(320.0), super::Dp(48.0)))
                .accessibility_label("Synergy Weight")
                .value_range(0.0..=3.0)
                .on_change({
                    let changes = changes.clone();
                    move |next| {
                        value.set(next);
                        changes.with_mut(|trace| trace.values.push(next));
                    }
                })
                .on_change_finished({
                    let finished = finished.clone();
                    move || finished.with_mut(|trace| trace.finished += 1)
                });
        });
    });
}

#[test]
fn slider_replays_pinned_kotlin_mouse_tap_and_drag_callbacks() {
    let trace = compost_ui::testing::TestProbe::default();
    let mut ui = UiTest::new()
        .viewport(320, 132)
        .content(|| kotlin_slider_trace_fixture(trace.clone()));
    ui.frame();

    let point = |x: f32| PxPosition::from_f32_xy(x, 44.0);
    let expected = [0.693038_f32, 0.96716774, 1.6875, 2.2535377];
    let check = |count, finished| {
        let observed = trace.get();
        assert_eq!(observed.values, &expected[..count]);
        assert_eq!(observed.finished, finished);
    };

    ui.pointer_move(MOUSE_POINTER_ID, point(75.0));
    ui.frame();
    check(0, 0);
    ui.pointer_press(MOUSE_POINTER_ID, point(75.0), PressKeyEventType::Left);
    ui.frame();
    check(0, 0);
    ui.pointer_release(MOUSE_POINTER_ID, point(75.0), PressKeyEventType::Left);
    ui.frame();
    check(1, 1);
    ui.pointer_move(MOUSE_POINTER_ID, point(100.0));
    ui.frame();
    check(1, 1);
    ui.pointer_press(MOUSE_POINTER_ID, point(100.0), PressKeyEventType::Left);
    ui.frame();
    check(1, 1);
    for (x, count) in [(104.0, 2), (180.0, 3), (240.0, 4)] {
        ui.pointer_move(MOUSE_POINTER_ID, point(x));
        ui.frame();
        check(count, 1);
    }
    ui.pointer_release(MOUSE_POINTER_ID, point(240.0), PressKeyEventType::Left);
    ui.frame();
    check(4, 2);
}

#[compost]
fn observed_slider_fixture() {
    let value = remember(|| 0.25_f32);
    material_theme().child(move || {
        slider(value)
            .modifier(Modifier::new().width(super::Dp(300.0)))
            .accessibility_label("Observed weight")
            .on_change(move |next| value.set(next));
    });
}

#[compost]
fn drag_extent_fixture() {
    let value = remember(|| 1.0);
    crate::column::column()
        .modifier(Modifier::new().fill_max_size().padding_all(super::Dp(12.0)))
        .children(move || {
            slider(value)
                .modifier(Modifier::new().fill_max_width())
                .value_range(0.0..=3.0)
                .on_change(move |next| value.set(next));
        });
}

#[test]
fn dragging_preserves_track_extent_and_centers_the_pressed_thumb_at_fractional_density() {
    for (density, x, track_width, width, end_x, start_x) in [
        (1.0, 14, 1172, 2, 966, 200),
        (1.25, 17, 1165, 3, 966, 199),
        (1.5, 21, 1158, 3, 966, 200),
        (1.75, 24, 1151, 4, 965, 199),
    ] {
        let mut ui = UiTest::new()
            .viewport(1200, 240)
            .scale_factor(density)
            .content(|| {
                material_theme().child(|| {
                    drag_extent_fixture();
                });
            });
        ui.frames(3);
        let track = ui.node("spacer").bounds();
        assert_eq!((track.x.0, track.width.0), (x, track_width));
        let point = |x| PxPosition::from_f32_xy(x, 40.0);
        ui.pointer_move(MOUSE_POINTER_ID, point(200.0));
        ui.pointer_press(MOUSE_POINTER_ID, point(200.0), PressKeyEventType::Left);
        ui.frame();
        ui.pointer_move(MOUSE_POINTER_ID, point(216.0));
        ui.frame();
        for (position, expected) in [(968.0, end_x), (200.0, start_x)] {
            ui.pointer_move(MOUSE_POINTER_ID, point(position));
            ui.frame();
            let thumb = ui.node("surface").bounds();
            assert_eq!((thumb.x.0, thumb.width.0), (expected, width));
            assert_eq!(ui.node("spacer").bounds(), track);
        }
        ui.pointer_release(MOUSE_POINTER_ID, point(200.0), PressKeyEventType::Left);
        ui.frame();
    }
}

#[test]
fn observed_slider_updates_accessible_progress_during_drag_without_composing() {
    use compost_ui::testing::WorkPhase;

    let mut ui = UiTest::new()
        .viewport(340, 90)
        .auto_advance(false)
        .content(observed_slider_fixture);
    ui.frame();
    let (_, control) = ui.accessibility_node("Observed weight");
    assert_eq!(control.numeric_value(), Some(0.25));
    let bounds = control.bounds().expect("visible slider bounds");
    let point = |fraction| {
        PxPosition::from_f32_xy(
            (bounds.x0 + (bounds.x1 - bounds.x0) * fraction) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    };
    ui.pointer_press(MOUSE_POINTER_ID, point(0.25), PressKeyEventType::Left);
    ui.frame();
    ui.pointer_move(MOUSE_POINTER_ID, point(0.45));
    ui.frame();
    assert_eq!(ui.work().phase(WorkPhase::Build).count(), 0);
    ui.pointer_move(MOUSE_POINTER_ID, point(0.75));
    ui.frame();
    assert_eq!(ui.work().phase(WorkPhase::Build).count(), 0);
    assert_eq!(
        ui.work().executed::<super::Slider>(WorkPhase::Measure),
        0,
        "moving a pressed thumb only changes its placement and track drawing"
    );
    let (_, control) = ui.accessibility_node("Observed weight");
    let current = control.numeric_value().expect("normalized slider progress");
    assert!((0.74..0.78).contains(&current), "progress was {current}");
}

#[compost]
fn ranged_slider_fixture(events: compost_ui::testing::TestProbe<Vec<(f32, bool)>>) {
    let value = remember(|| 30.0_f32);
    material_theme().child(move || {
        slider(value)
            .modifier(Modifier::new().width(super::Dp(300.0)))
            .accessibility_label("Ranged slider")
            .value_range(20.0..=60.0)
            .steps(3)
            .on_change({
                let events = events.clone();
                move |next| {
                    value.set(next);
                    events.with_mut(|events| events.push((next, false)));
                }
            })
            .on_change_finished({
                let events = events.clone();
                move || events.with_mut(|events| events.push((value.get(), true)))
            });
    });
}

#[test]
fn ranged_slider_reports_application_units_and_finishes_each_input_action_once() {
    use compost_ui::{
        KeyboardEvent,
        accesskit::Action,
        testing::WorkPhase,
        winit::{event::ElementState, keyboard::NamedKey},
    };

    let events = compost_ui::testing::TestProbe::default();
    let mut ui = UiTest::new()
        .viewport(340, 90)
        .auto_advance(false)
        .content(|| ranged_slider_fixture(events.clone()));
    ui.frame();
    let (id, slider) = ui.accessibility_node("Ranged slider");
    assert_eq!(slider.numeric_value(), Some(30.0));
    assert_eq!(slider.min_numeric_value(), Some(20.0));
    assert_eq!(slider.max_numeric_value(), Some(60.0));
    let bounds = slider.bounds().expect("slider bounds");
    let point = |fraction| {
        PxPosition::from_f32_xy(
            (bounds.x0 + (bounds.x1 - bounds.x0) * fraction) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    };

    ui.pointer_press(MOUSE_POINTER_ID, point(0.25), PressKeyEventType::Left);
    ui.frame();
    ui.pointer_move(MOUSE_POINTER_ID, point(0.30));
    ui.frame();
    assert_eq!(ui.work().phase(WorkPhase::Build).count(), 0);
    assert!(events.get().is_empty());
    ui.pointer_move(MOUSE_POINTER_ID, point(0.5));
    ui.frame();
    assert_eq!(ui.work().phase(WorkPhase::Build).count(), 0);
    assert_eq!(events.get(), vec![(40.0, false)]);
    ui.pointer_release(MOUSE_POINTER_ID, point(0.5), PressKeyEventType::Left);
    ui.frames(2);
    assert_eq!(events.get(), vec![(40.0, false), (40.0, true)]);

    ui.press_key(NamedKey::ArrowRight);
    ui.frame();
    assert_eq!(events.get().last(), Some(&(50.0, false)));
    ui.inject_key_event(KeyboardEvent::named(
        NamedKey::ArrowRight,
        ElementState::Released,
    ));
    ui.frame();
    assert_eq!(events.get().last(), Some(&(50.0, true)));

    assert!(ui.accessibility_action(id, Action::Increment));
    ui.frame();
    assert_eq!(&events.get()[4..], &[(60.0, false), (60.0, true)]);
    assert_eq!(
        ui.accessibility_node("Ranged slider").1.numeric_value(),
        Some(60.0)
    );
    assert!(ui.accessibility_action(id, Action::Increment));
    ui.frame();
    assert_eq!(events.get().len(), 6);

    ui.pointer_press(MOUSE_POINTER_ID, point(0.25), PressKeyEventType::Left);
    ui.frame();
    ui.pointer_release(MOUSE_POINTER_ID, point(0.25), PressKeyEventType::Left);
    ui.frames(2);
    assert_eq!(&events.get()[6..], &[(30.0, false), (30.0, true)]);
}

const OVERRIDE_ACTIVE: Color = Color::new(0.0, 1.0, 1.0, 1.0);
const OVERRIDE_INACTIVE: Color = Color::new(1.0, 0.0, 1.0, 1.0);
const OVERRIDE_ACTIVE_TICK: Color = Color::new(1.0, 0.3, 0.0, 1.0);
const OVERRIDE_INACTIVE_TICK: Color = Color::new(0.0, 0.2, 1.0, 1.0);
const OVERRIDE_THUMB: Color = Color::new(1.0, 1.0, 0.0, 1.0);

#[derive(Clone, Copy, Debug, Default)]
enum Kind {
    #[default]
    Single,
    Centered,
    Range,
}

impl Kind {
    fn layout_bounds(self, ui: &mut UiTest) -> Rect {
        let component = match self {
            Self::Single => "slider_content",
            Self::Centered => "centered_slider_content",
            Self::Range => "range_slider_content",
        };
        let bounds = ui.node(component).bounds();
        Rect {
            x0: bounds.x.0 as f64,
            y0: bounds.y.0 as f64,
            x1: (bounds.x + bounds.width).0 as f64,
            y1: (bounds.y + bounds.height).0 as f64,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
enum Palette {
    #[default]
    Light,
    Dark,
    Contrast,
}

impl Palette {
    fn theme(self) -> MaterialTheme {
        match self {
            Self::Light => MaterialTheme::default(),
            Self::Dark => MaterialTheme::from_seed(Color::BLUE, true),
            Self::Contrast => {
                let mut theme = MaterialTheme::default();
                theme.color_scheme.primary = Color::RED;
                theme.color_scheme.secondary_container = Color::GREEN;
                theme.color_scheme.on_secondary_container = Color::BLACK;
                theme.color_scheme.surface_variant = Color::BLUE;
                theme.color_scheme.on_surface = Color::new(0.0, 0.3, 0.8, 1.0);
                theme.color_scheme.surface = Color::new(0.2, 0.2, 0.2, 1.0);
                theme
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct FractionalOrigin(PxPosition);

impl PlacementModifierNode for FractionalOrigin {
    fn transform_position(&self, position: PxPosition) -> PxPosition {
        position + self.0
    }
}

#[derive(Clone, Copy, Default)]
struct Settings {
    presentation_state: Option<InteractionVisualState>,
    kind: Kind,
    size: SliderSize,
    orientation: SliderOrientation,
    reversed: bool,
    disabled: bool,
    steps: usize,
    length: Option<f64>,
    inset_icon: bool,
    origin: Option<(f64, f64)>,
    palette: Palette,
    background: Option<Color>,
    overrides: bool,
    override_ticks: bool,
    references: bool,
    stops: Option<bool>,
    indicator: super::SliderValueIndicatorVisibility,
    value_label: Option<&'static str>,
    start_value_label: Option<&'static str>,
    end_value_label: Option<&'static str>,
    removed: bool,
    clip_slider: bool,
}

#[derive(Clone, Copy, Default)]
struct FixtureHandles {
    settings: Option<State<Settings>>,
    controller: Option<State<super::SliderController>>,
    value: Option<State<f32>>,
    range: Option<State<(f32, f32)>>,
}

#[compost]
fn fixture(observed: compost_ui::testing::TestProbe<FixtureHandles>) {
    let settings = remember(Settings::default);
    let controller = remember(super::SliderController::new);
    observed.with_mut(|handles| handles.controller = Some(controller));
    let value = remember(|| 0.25_f32);
    let range = remember(|| (0.25_f32, 0.75_f32));
    observed.with_mut(|handles| handles.settings = Some(settings));
    observed.with_mut(|handles| handles.value = Some(value));
    observed.with_mut(|handles| handles.range = Some(range));
    material_theme()
        .theme(move || settings.with(|settings| settings.palette.theme()))
        .child(move || {
            boxed()
                .modifier(Modifier::new().fill_max_size().background(
                    settings.with(|settings| settings.background.unwrap_or(Color::WHITE)),
                ))
                .children(move || {
                    let settings = settings.get();
                    let modifier = if let Some((x, y)) = settings.origin {
                        Modifier::new().push_placement(FractionalOrigin(PxPosition::from_f32_xy(
                            super::Dp(x).to_pixels_f32(),
                            super::Dp(y).to_pixels_f32(),
                        )))
                    } else {
                        Modifier::new().offset(super::Dp(40.0), super::Dp(40.0))
                    };
                    let modifier = match settings.orientation {
                        SliderOrientation::Horizontal => {
                            modifier.width(super::Dp(settings.length.unwrap_or(280.0)))
                        }
                        SliderOrientation::Vertical => {
                            modifier.height(super::Dp(settings.length.unwrap_or(280.0)))
                        }
                    };
                    let modifier = if settings.clip_slider {
                        modifier.clip_to_bounds()
                    } else {
                        modifier
                    };
                    if !settings.removed {
                        match settings.kind {
                            Kind::Single => {
                                slider(value.get())
                                    .controller(controller)
                                    .presentation_state_optional(settings.presentation_state)
                                    .modifier(modifier)
                                    .on_change(move |next| value.set(next))
                                    .size(settings.size)
                                    .inset_icon_optional(settings.inset_icon.then(|| {
                                        crate::md3::material_icons::filled::ARROW_UPWARD_SVG.into()
                                    }))
                                    .orientation(settings.orientation)
                                    .reverse_direction(settings.reversed)
                                    .disabled(settings.disabled)
                                    .steps(settings.steps)
                                    .active_track_color_optional(
                                        settings.overrides.then_some(OVERRIDE_ACTIVE),
                                    )
                                    .inactive_track_color_optional(
                                        settings.overrides.then_some(OVERRIDE_INACTIVE),
                                    )
                                    .thumb_color_optional(
                                        settings.overrides.then_some(OVERRIDE_THUMB),
                                    )
                                    .active_tick_color_optional(
                                        settings.override_ticks.then_some(OVERRIDE_ACTIVE_TICK),
                                    )
                                    .inactive_tick_color_optional(
                                        settings.override_ticks.then_some(OVERRIDE_INACTIVE_TICK),
                                    )
                                    .show_stop_indicator_optional(settings.stops)
                                    .value_indicator(settings.indicator)
                                    .value_label_optional(settings.value_label.map(str::to_string))
                                    .accessibility_label("Value");
                            }
                            Kind::Centered => {
                                centered_slider(value.get())
                                    .controller(controller)
                                    .presentation_state_optional(settings.presentation_state)
                                    .modifier(modifier)
                                    .on_change(move |next| value.set(next))
                                    .size(settings.size)
                                    .orientation(settings.orientation)
                                    .reverse_direction(settings.reversed)
                                    .disabled(settings.disabled)
                                    .steps(settings.steps)
                                    .active_track_color_optional(
                                        settings.overrides.then_some(OVERRIDE_ACTIVE),
                                    )
                                    .inactive_track_color_optional(
                                        settings.overrides.then_some(OVERRIDE_INACTIVE),
                                    )
                                    .thumb_color_optional(
                                        settings.overrides.then_some(OVERRIDE_THUMB),
                                    )
                                    .active_tick_color_optional(
                                        settings.override_ticks.then_some(OVERRIDE_ACTIVE_TICK),
                                    )
                                    .inactive_tick_color_optional(
                                        settings.override_ticks.then_some(OVERRIDE_INACTIVE_TICK),
                                    )
                                    .show_stop_indicator_optional(settings.stops)
                                    .value_indicator(settings.indicator)
                                    .value_label_optional(settings.value_label.map(str::to_string))
                                    .accessibility_label("Value");
                            }
                            Kind::Range => {
                                range_slider(range.get())
                                    .modifier(modifier)
                                    .on_change(move |next| range.set(next))
                                    .size(settings.size)
                                    .orientation(settings.orientation)
                                    .reverse_direction(settings.reversed)
                                    .disabled(settings.disabled)
                                    .steps(settings.steps)
                                    .active_track_color_optional(
                                        settings.overrides.then_some(OVERRIDE_ACTIVE),
                                    )
                                    .inactive_track_color_optional(
                                        settings.overrides.then_some(OVERRIDE_INACTIVE),
                                    )
                                    .thumb_color_optional(
                                        settings.overrides.then_some(OVERRIDE_THUMB),
                                    )
                                    .active_tick_color_optional(
                                        settings.override_ticks.then_some(OVERRIDE_ACTIVE_TICK),
                                    )
                                    .inactive_tick_color_optional(
                                        settings.override_ticks.then_some(OVERRIDE_INACTIVE_TICK),
                                    )
                                    .show_stop_indicator_optional(settings.stops)
                                    .value_indicator(settings.indicator)
                                    .start_value_label_optional(
                                        settings.start_value_label.map(str::to_string),
                                    )
                                    .end_value_label_optional(
                                        settings.end_value_label.map(str::to_string),
                                    )
                                    .accessibility_label("Interval");
                            }
                        }
                    }
                    if settings.references {
                        let scheme = settings.palette.theme().color_scheme;
                        let active = if settings.overrides {
                            OVERRIDE_ACTIVE
                        } else {
                            scheme.primary
                        };
                        let inactive = if settings.overrides {
                            OVERRIDE_INACTIVE
                        } else {
                            scheme.secondary_container
                        };
                        let thumb = if settings.overrides {
                            OVERRIDE_THUMB
                        } else {
                            scheme.primary
                        };
                        for (index, layers) in [
                            vec![active],
                            vec![inactive],
                            vec![thumb],
                            vec![if settings.override_ticks {
                                OVERRIDE_ACTIVE_TICK
                            } else {
                                scheme.on_primary
                            }],
                            vec![if settings.override_ticks {
                                OVERRIDE_INACTIVE_TICK
                            } else {
                                scheme.on_secondary_container
                            }],
                            vec![scheme.on_surface.with_alpha(0.38)],
                            vec![scheme.on_surface.with_alpha(0.12)],
                            vec![scheme.surface, scheme.on_surface.with_alpha(0.38)],
                            vec![scheme.inverse_on_surface],
                            vec![
                                scheme.on_surface.with_alpha(0.12),
                                scheme.on_surface.with_alpha(0.38),
                            ],
                            vec![scheme.inverse_surface],
                            vec![scheme.inverse_on_surface],
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            boxed()
                                .modifier(
                                    Modifier::new()
                                        .offset(
                                            super::Dp(200.0 + (index % 5) as f64 * 20.0),
                                            super::Dp(200.0 + (index / 5) as f64 * 20.0),
                                        )
                                        .size(super::Dp(10.0), super::Dp(10.0)),
                                )
                                .children(move || {
                                    for color in &layers {
                                        boxed().modifier(
                                            Modifier::new().fill_max_size().background(*color),
                                        );
                                    }
                                });
                        }
                    }
                });
        });
}

fn control(renderer: &UiTest, label: &str) -> compost_ui::accesskit::Node {
    renderer
        .accessibility_snapshot()
        .unwrap()
        .nodes
        .into_iter()
        .find(|(_, node)| text_matches(node.label(), label))
        .expect("control")
        .1
}

fn click(renderer: &mut UiTest, x: f64, y: f64) {
    let position = PxPosition::from_f32_xy(x as f32, y as f32);
    renderer.pointer_move(MOUSE_POINTER_ID, position);
    renderer.pointer_press(MOUSE_POINTER_ID, position, PressKeyEventType::Left);
    renderer.frames(1);
    renderer.pointer_release(MOUSE_POINTER_ID, position, PressKeyEventType::Left);
    renderer.frames(2);
}

fn drag(renderer: &mut UiTest, from: PxPosition, to: PxPosition) {
    renderer.pointer_move(MOUSE_POINTER_ID, from);
    renderer.pointer_press(MOUSE_POINTER_ID, from, PressKeyEventType::Left);
    renderer.frames(1);
    for fraction in [0.25, 0.5, 0.75, 1.0] {
        renderer.pointer_move(
            MOUSE_POINTER_ID,
            PxPosition::from_f32_xy(
                from.x + (to.x - from.x) * fraction,
                from.y + (to.y - from.y) * fraction,
            ),
        );
        renderer.frames(1);
    }
    renderer.pointer_release(MOUSE_POINTER_ID, to, PressKeyEventType::Left);
    renderer.frames(2);
}

fn check_orientation() {
    let observed = compost_ui::testing::TestProbe::default();
    let mut renderer = UiTest::new()
        .viewport(500, 500)
        .scale_factor(1.5)
        .rendered(crate::CompostComponents)
        .content(|| fixture(observed.clone()));
    renderer.frames(2);
    let settings = observed.get().settings.unwrap();
    for kind in [Kind::Single, Kind::Centered, Kind::Range] {
        for size in [
            SliderSize::ExtraSmall,
            SliderSize::Small,
            SliderSize::Medium,
            SliderSize::Large,
            SliderSize::ExtraLarge,
        ] {
            settings.set(Settings {
                kind,
                size,
                ..Default::default()
            });
            renderer.frames(2);
            let label = if matches!(kind, Kind::Range) {
                "Interval"
            } else {
                "Value"
            };
            let horizontal = control(&renderer, label).bounds().unwrap();
            let original = renderer.read_pixels();
            let handle_ids: Vec<_> = renderer
                .accessibility_snapshot()
                .unwrap()
                .nodes
                .into_iter()
                .filter(|(_, node)| node.role() == Role::Slider)
                .map(|(id, _)| id)
                .collect();
            for reversed in [false, true] {
                settings.with_mut(|settings| {
                    settings.orientation = SliderOrientation::Vertical;
                    settings.reversed = reversed;
                });
                renderer.frames(2);
                let vertical = control(&renderer, label).bounds().unwrap();
                assert_eq!(vertical.width(), horizontal.height());
                assert_eq!(vertical.height(), horizontal.width());
                let actual = renderer.read_pixels();
                let mut visible = 0;
                let mut rough_corners = 0;
                for y in vertical.y0 as usize..vertical.y1 as usize {
                    for x in vertical.x0 as usize..vertical.x1 as usize {
                        let main = y - vertical.y0 as usize;
                        let hx = horizontal.x0 as usize
                            + if reversed {
                                horizontal.width() as usize - 1 - main
                            } else {
                                main
                            };
                        let hy = horizontal.y0 as usize + x - vertical.x0 as usize;
                        let actual_offset = (y * 500 + x) * 4;
                        let expected_offset = (hy * 500 + hx) * 4;
                        let mut rough = false;
                        for channel in 0..4 {
                            let diff = actual[actual_offset + channel]
                                .abs_diff(original[expected_offset + channel]);
                            assert!(
                                diff <= 20,
                                "orientation pixel at {x},{y}, {kind:?}, {size:?}, reversed={reversed}, channel={channel}: {} != {}",
                                actual[actual_offset + channel],
                                original[expected_offset + channel]
                            );
                            rough |= diff > 3;
                        }
                        rough_corners += usize::from(rough);
                        visible += usize::from(actual[actual_offset] < 250);
                    }
                }
                // The edge of a corner is covered a little differently along the two axes.
                assert!(
                    rough_corners <= 2,
                    "{rough_corners} pixels, {kind:?}, {size:?}"
                );
                assert!(
                    visible > 500,
                    "the visible track and handle must be compared"
                );
                for (_, node) in renderer.accessibility_snapshot().unwrap().nodes {
                    if node.role() == Role::Slider {
                        assert_eq!(node.orientation(), Some(Orientation::Vertical));
                    }
                }
                assert_eq!(
                    renderer
                        .accessibility_snapshot()
                        .unwrap()
                        .nodes
                        .into_iter()
                        .filter(|(_, node)| node.role() == Role::Slider)
                        .map(|(id, _)| id)
                        .collect::<Vec<_>>(),
                    handle_ids,
                    "axis changes preserve handle identity and logical traversal order"
                );
            }
        }
    }

    for orientation in [SliderOrientation::Horizontal, SliderOrientation::Vertical] {
        settings.set(Settings {
            orientation,
            steps: 3,
            ..Default::default()
        });
        renderer.frames(2);
        let without = renderer.read_pixels();
        settings.with_mut(|settings| settings.inset_icon = true);
        renderer.frames(2);
        let with = renderer.read_pixels();
        assert_pixels_near(&without, &with, 500);
    }
    for orientation in [SliderOrientation::Horizontal, SliderOrientation::Vertical] {
        settings.set(Settings {
            orientation,
            steps: 3,
            origin: Some((40.333333333, 40.5)),
            length: Some(273.0),
            ..Default::default()
        });
        renderer.frames(1);
        let rect = control(&renderer, "Value").bounds().unwrap();
        let expected = match orientation {
            SliderOrientation::Horizontal => (45.5, 63.75),
            SliderOrientation::Vertical => (63.5, 45.75),
        };
        assert_eq!((rect.x0, rect.y0), expected);
        let first = renderer.read_pixels();
        renderer.frames(12);
        assert_pixels_near(&first, &renderer.read_pixels(), 500);
    }
    settings.set(Settings {
        size: SliderSize::Medium,
        inset_icon: true,
        ..Default::default()
    });
    renderer.frames(2);
    let horizontal_icon = renderer.read_pixels();
    for reversed in [false, true] {
        settings.with_mut(|settings| {
            settings.orientation = SliderOrientation::Vertical;
            settings.reversed = reversed;
        });
        renderer.frames(2);
        let vertical_icon = renderer.read_pixels();
        for y in 0..36 {
            for x in 0..36 {
                let source = ((81 + y) * 500 + 72 + x) * 4;
                let target = (((if reversed { 432 } else { 72 }) + y) * 500 + 81 + x) * 4;
                for channel in 0..4 {
                    assert!(
                        horizontal_icon[source + channel].abs_diff(vertical_icon[target + channel])
                            <= 3,
                        "inset glyph stays upright, reversed={reversed}, {x},{y}, channel={channel}"
                    );
                }
            }
        }
    }

    settings.set(Settings {
        size: SliderSize::Medium,
        inset_icon: true,
        palette: Palette::Contrast,
        ..Default::default()
    });
    for fraction in [0.0, 0.01] {
        observed.get().value.unwrap().set(fraction);
        renderer.frames(2);
        let pixels = renderer.read_pixels();
        let mut ink = 0;
        let mut first_ink = usize::MAX;
        for y in 81..117 {
            for x in 90..150 {
                let offset = (y * 500 + x) * 4;
                if pixels[offset..offset + 3]
                    .iter()
                    .all(|channel| *channel < 16)
                {
                    ink += 1;
                    first_ink = first_ink.min(x);
                }
            }
        }
        assert!(
            ink > 80,
            "low-value inset icons must remain complete and use the inactive-track foreground, value={fraction}, ink={ink}"
        );
        if fraction == 0.0 {
            assert_eq!(
                first_ink, 91,
                "a zero-value M inset icon starts 6dp after the handle and its trailing gap"
            );
        }
    }
    observed.get().value.unwrap().set(0.25);

    for kind in [Kind::Single, Kind::Centered, Kind::Range] {
        for reversed in [false, true] {
            settings.set(Settings {
                kind,
                orientation: SliderOrientation::Vertical,
                reversed,
                steps: 3,
                ..Default::default()
            });
            observed.get().value.unwrap().set(0.25);
            observed.get().range.unwrap().set((0.25, 0.75));
            renderer.frames(2);
            let rect = kind.layout_bounds(&mut renderer);
            let x = (rect.x0 + rect.x1) / 2.0;
            let minimum = if reversed {
                rect.y1 - 2.0
            } else {
                rect.y0 + 2.0
            };
            let maximum = if reversed {
                rect.y0 + 2.0
            } else {
                rect.y1 - 2.0
            };
            click(&mut renderer, x, minimum);
            if matches!(kind, Kind::Range) {
                assert_eq!(observed.get().range.unwrap().get(), (0.0, 0.75));
            } else {
                assert_eq!(observed.get().value.unwrap().get(), 0.0);
            }
            click(&mut renderer, x, maximum);
            if matches!(kind, Kind::Range) {
                assert_eq!(observed.get().range.unwrap().get(), (0.0, 1.0));
            } else {
                assert_eq!(observed.get().value.unwrap().get(), 1.0);
            }
            let press = PxPosition::from_f32_xy(x as f32, maximum as f32);
            let middle = PxPosition::from_f32_xy(x as f32, ((rect.y0 + rect.y1) / 2.0) as f32);
            drag(&mut renderer, press, middle);
            if matches!(kind, Kind::Range) {
                assert_eq!(observed.get().range.unwrap().get(), (0.0, 0.5));
                let press = PxPosition::from_f32_xy(x as f32, minimum as f32);
                let end = PxPosition::from_f32_xy(x as f32, maximum as f32);
                drag(&mut renderer, press, end);
                assert_eq!(
                    observed.get().range.unwrap().get(),
                    (0.5, 0.5),
                    "dragging cannot cross the peer handle"
                );
                observed.get().range.unwrap().set((0.0, 1.0));
                renderer.frames(2);
            } else {
                assert_eq!(observed.get().value.unwrap().get(), 0.5);
                click(&mut renderer, x, maximum);
            }
            settings.with_mut(|settings| settings.disabled = true);
            renderer.frames(2);
            click(&mut renderer, x, (rect.y0 + rect.y1) / 2.0);
            if matches!(kind, Kind::Range) {
                assert_eq!(observed.get().range.unwrap().get(), (0.0, 1.0));
            } else {
                assert_eq!(observed.get().value.unwrap().get(), 1.0);
            }
            let before = renderer.read_pixels();
            for (length, pixels) in [(0.0, 0.0), (1.0, 2.0), (280.0, 420.0)] {
                settings.with_mut(|settings| settings.length = Some(length));
                renderer.frames(2);
                assert_eq!(kind.layout_bounds(&mut renderer).height(), pixels);
            }
            assert_eq!(
                renderer.read_pixels(),
                before,
                "collapsed length must recover its pixels"
            );
        }
    }
    check_controlled_steps(&mut renderer, settings, &observed);
    check_color_states_and_markers(&mut renderer, settings, &observed);
}

fn check_color_states_and_markers(
    renderer: &mut UiTest,
    settings: State<Settings>,
    observed: &compost_ui::testing::TestProbe<FixtureHandles>,
) {
    let pixel = |pixels: &[u8], x: usize, y: usize| -> [u8; 4] {
        pixels[(y * 500 + x) * 4..(y * 500 + x + 1) * 4]
            .try_into()
            .unwrap()
    };
    for palette in [Palette::Light, Palette::Dark, Palette::Contrast] {
        for (overrides, override_ticks) in [(false, false), (true, false), (true, true)] {
            for kind in [Kind::Single, Kind::Centered, Kind::Range] {
                for orientation in [SliderOrientation::Horizontal, SliderOrientation::Vertical] {
                    for reversed in [false, true] {
                        for disabled in [false, true] {
                            observed.get().value.unwrap().set(0.75);
                            observed.get().range.unwrap().set((0.25, 0.75));
                            settings.set(Settings {
                                kind,
                                orientation,
                                reversed,
                                disabled,
                                palette,
                                overrides,
                                override_ticks,
                                size: SliderSize::Medium,
                                steps: 7,
                                references: true,
                                background: Some(Color::new(0.4, 0.2, 0.1, 1.0)),
                                ..Default::default()
                            });
                            focus::clear_focus(true);
                            renderer.frames(1);
                            let rect = kind.layout_bounds(renderer);
                            let point = |main: usize, cross: usize| {
                                let main = if reversed { 419 - main } else { main };
                                let (x, y) = if orientation == SliderOrientation::Horizontal {
                                    (main, cross)
                                } else {
                                    (cross, main)
                                };
                                (rect.x0 as usize + x, rect.y0 as usize + y)
                            };
                            let pixels = renderer.read_pixels();
                            for y in rect.y0 as usize..rect.y0 as usize + 7 {
                                for x in rect.x0 as usize..rect.x0 as usize + 7 {
                                    assert_eq!(
                                        pixel(&pixels, x, y),
                                        pixel(&pixels, 250, 250),
                                        "unplaced markers must not draw at the control origin: {kind:?}, {orientation:?}, reversed={reversed}, disabled={disabled}"
                                    );
                                }
                            }
                            let reference = |index: usize| {
                                pixel(&pixels, 307 + (index % 5) * 30, 307 + (index / 5) * 30)
                            };
                            let active_main = match kind {
                                Kind::Single => 100,
                                Kind::Centered => 250,
                                Kind::Range => 200,
                            };
                            let active_tick = match kind {
                                Kind::Single => 163,
                                Kind::Centered => 260,
                                Kind::Range => 210,
                            };
                            let inactive_tick = if matches!(kind, Kind::Single) {
                                352
                            } else {
                                62
                            };
                            let single = matches!(kind, Kind::Single);
                            let stop = if single { 399 } else { 402 };
                            let endpoint_tick = if single { 399 } else { 408 };
                            let mut probes = vec![
                                (
                                    active_main,
                                    27,
                                    if disabled { 5 } else { 0 },
                                    "active track",
                                ),
                                (350, 27, if disabled { 6 } else { 1 }, "inactive track"),
                                (
                                    if single { 314 } else { 309 },
                                    39,
                                    if disabled { 7 } else { 2 },
                                    "handle",
                                ),
                                (active_tick, 39, if disabled { 8 } else { 3 }, "active tick"),
                                (
                                    inactive_tick,
                                    39,
                                    if disabled { 9 } else { 4 },
                                    "inactive tick",
                                ),
                                (
                                    stop,
                                    39,
                                    if disabled {
                                        9
                                    } else if single {
                                        0
                                    } else {
                                        4
                                    },
                                    "end stop",
                                ),
                                (
                                    408,
                                    39,
                                    if disabled { 6 } else { 1 },
                                    "endpoint tick replaced by stop",
                                ),
                            ];
                            if !matches!(kind, Kind::Single) {
                                probes.push((18, 39, if disabled { 9 } else { 4 }, "start stop"));
                                probes.push((
                                    12,
                                    39,
                                    if disabled { 6 } else { 1 },
                                    "start tick replaced by stop",
                                ));
                            }
                            for (main, cross, expected, name) in probes {
                                let (x, y) = point(main, cross);
                                let actual = pixel(&pixels, x, y);
                                let expected = reference(expected);
                                assert!(
                                    actual
                                        .iter()
                                        .zip(expected)
                                        .all(|(actual, expected)| actual.abs_diff(expected) <= 2),
                                    "{name}: {actual:?} != {expected:?}; {kind:?}, {palette:?}, {orientation:?}, reversed={reversed}, disabled={disabled}, overrides={overrides}"
                                );
                            }
                            settings.with_mut(|settings| settings.stops = Some(false));
                            renderer.frames(2);
                            let without_stops = renderer.read_pixels();
                            let (x, y) = point(endpoint_tick, 39);
                            let index = if disabled { 9 } else { 4 };
                            let expected = pixel(
                                &without_stops,
                                307 + (index % 5) * 30,
                                307 + (index / 5) * 30,
                            );
                            assert!(
                                pixel(&without_stops, x, y)
                                    .iter()
                                    .zip(expected)
                                    .all(|(actual, expected)| actual.abs_diff(expected) <= 2),
                                "removing stops must retain endpoint ticks: {:?} != {:?}; {kind:?}, {palette:?}, {orientation:?}, reversed={reversed}, disabled={disabled}, overrides={overrides}",
                                pixel(&without_stops, x, y),
                                expected
                            );
                            if !disabled {
                                let (x, y) = point(309, 39);
                                click(renderer, x as f64, y as f64);
                                let focused = renderer.read_pixels();
                                let (x, y) = point(if single { 307 } else { 305 }, 39);
                                assert_eq!(
                                    pixel(&focused, x, y),
                                    pixel(&focused, 250, 250),
                                    "focused handle gap must not contain a tick: {kind:?}, {orientation:?}, reversed={reversed}"
                                );
                            }
                            focus::clear_focus(true);
                            settings.with_mut(|settings| settings.stops = Some(true));
                            observed.get().value.unwrap().set(1.0);
                            observed.get().range.unwrap().set((0.0, 1.0));
                            renderer.frames(2);
                            let endpoints = renderer.read_pixels();
                            let (x, y) = point(if single { 409 } else { 402 }, 39);
                            assert_eq!(
                                pixel(&endpoints, x, y),
                                pixel(&endpoints, 250, 250),
                                "a collapsed inactive track must not leave a floating end stop"
                            );
                            if matches!(kind, Kind::Range) {
                                let (x, y) = point(18, 39);
                                assert_eq!(
                                    pixel(&endpoints, x, y),
                                    pixel(&endpoints, 250, 250),
                                    "a collapsed inactive track must not leave a floating start stop"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    settings.set(Settings {
        size: SliderSize::Medium,
        ..Default::default()
    });
    observed.get().value.unwrap().set(0.75);
    focus::clear_focus(true);
    renderer.frames(2);
    settings.with_mut(|settings| settings.palette = Palette::Contrast);
    renderer.frames(2);
    assert_eq!(pixel(&renderer.read_pixels(), 160, 87), [255, 0, 0, 255]);
    settings.with_mut(|settings| settings.reversed = true);
    renderer.frames(2);
    assert_eq!(
        pixel(&renderer.read_pixels(), 379, 87),
        [255, 0, 0, 255],
        "unrelated changes keep the provided theme"
    );
    settings.with_mut(|settings| {
        settings.palette = Palette::Dark;
        settings.references = true;
    });
    renderer.frames(1);
    let changed = renderer.read_pixels();
    assert_eq!(
        pixel(&changed, 379, 87),
        pixel(&changed, 307, 307),
        "a changed theme reaches its readers"
    );
}

fn check_controlled_steps(
    renderer: &mut UiTest,
    settings: State<Settings>,
    observed: &compost_ui::testing::TestProbe<FixtureHandles>,
) {
    let value = observed.get().value.unwrap();
    let range = observed.get().range.unwrap();
    for kind in [Kind::Single, Kind::Centered, Kind::Range] {
        for orientation in [SliderOrientation::Horizontal, SliderOrientation::Vertical] {
            for reversed in [false, true] {
                settings.set(Settings {
                    kind,
                    orientation,
                    reversed,
                    steps: 3,
                    ..Default::default()
                });
                for (supplied, expected, supplied_range, expected_range) in [
                    (0.31, 0.25, (0.31, 0.59), (0.25, 0.5)),
                    (0.625, 0.75, (0.86, 0.21), (0.75, 0.75)),
                    (f32::NAN, 0.0, (f32::NAN, f32::NAN), (0.0, 0.0)),
                    (
                        f32::INFINITY,
                        1.0,
                        (f32::NEG_INFINITY, f32::INFINITY),
                        (0.0, 1.0),
                    ),
                ] {
                    value.set(supplied);
                    range.set(supplied_range);
                    renderer.frames(2);
                    if matches!(kind, Kind::Range) {
                        let start = control(renderer, "Interval start");
                        let end = control(renderer, "Interval end");
                        assert_eq!(start.numeric_value(), Some(expected_range.0 as f64));
                        assert_eq!(start.max_numeric_value(), Some(expected_range.1 as f64));
                        assert_eq!(end.numeric_value(), Some(expected_range.1 as f64));
                        assert_eq!(end.min_numeric_value(), Some(expected_range.0 as f64));
                    } else {
                        assert_eq!(
                            control(renderer, "Value").numeric_value(),
                            Some(expected as f64)
                        );
                    }
                    assert_eq!(value.get().to_bits(), supplied.to_bits());
                    assert_eq!(range.get().0.to_bits(), supplied_range.0.to_bits());
                    assert_eq!(range.get().1.to_bits(), supplied_range.1.to_bits());
                    let coerced = renderer.read_pixels();
                    value.set(expected);
                    range.set(expected_range);
                    renderer.frames(2);
                    assert_pixels_near(&coerced, &renderer.read_pixels(), 500);
                }
                value.set(0.31);
                range.set((0.31, 0.59));
                settings.with_mut(|settings| settings.steps = 0);
                renderer.frames(2);
                let continuous = renderer.read_pixels();
                if matches!(kind, Kind::Range) {
                    assert_eq!(
                        control(renderer, "Interval start").numeric_value(),
                        Some(0.31_f32 as f64)
                    );
                } else {
                    assert_eq!(
                        control(renderer, "Value").numeric_value(),
                        Some(0.31_f32 as f64)
                    );
                }
                for steps in [3, 0] {
                    settings.with_mut(|settings| settings.steps = steps);
                    renderer.frames(2);
                }
                assert_pixels_near(&continuous, &renderer.read_pixels(), 500);
                assert_eq!(value.get(), 0.31);
                assert_eq!(range.get(), (0.31, 0.59));
            }
        }
    }
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn vertical_slider_pixels_pointer_semantics_and_length_recovery() {
    crate::test_utils::run_isolated_test(
        "md3::slider::orientation_tests::vertical_slider_pixels_pointer_semantics_and_length_recovery",
        check_orientation,
    );
}

fn check_value_indicators() {
    use super::SliderValueIndicatorVisibility as Visibility;

    let observed = compost_ui::testing::TestProbe::default();

    let mut renderer = UiTest::new()
        .viewport(500, 500)
        .scale_factor(1.5)
        .frame_step(std::time::Duration::from_millis(20))
        .rendered(crate::CompostComponents)
        .content(|| fixture(observed.clone()));
    renderer.frames(3);
    let settings = observed.get().settings.unwrap();
    let value = observed.get().value.unwrap();
    let range = observed.get().range.unwrap();
    assert!(
        observed_labels(&renderer).is_empty(),
        "value indicators are optional and hidden by default"
    );
    settings.with_mut(|s| {
        s.origin = Some((800.0, 800.0));
    });
    renderer.frames(25);
    let without_offscreen_label = renderer.read_pixels();
    settings.with_mut(|s| s.indicator = Visibility::Always);
    renderer.frames(25);
    let offscreen = renderer.read_pixels();
    assert!(
        offscreen == without_offscreen_label,
        "an initially offscreen handle does not record an unmeasured label"
    );
    settings.with_mut(|s| {
        s.origin = Some((80.0, 80.0));
        s.indicator = Visibility::OnInteraction;
        s.clip_slider = true;
        s.references = true;
    });
    renderer.frames(12);
    assert!(observed_labels(&renderer).is_empty());
    let original = renderer.read_pixels();
    renderer.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(230.0, 153.0));
    renderer.frames(25);
    assert!(
        observed_labels(&renderer).is_empty(),
        "hover alone does not show a value label"
    );
    click(&mut renderer, 230.0, 153.0);
    renderer.frames(25);
    let labels = observed_labels(&renderer);
    assert_eq!(
        labels.len(),
        1,
        "pressing the real slider focuses its handle and reveals the label"
    );
    for _ in 0..6 {
        renderer.frames(1);
        assert_eq!(
            renderer
                .work()
                .count("value_indicator", compost_ui::testing::WorkPhase::Build),
            0,
            "settled value labels do not keep rebuilding at rest"
        );
    }
    let bounds = labels[0].1;
    assert!(bounds.width.0 >= 72, "48dp minimum label width: {bounds:?}");
    assert_eq!(bounds.height.0, 66, "44dp label height");
    assert_eq!(
        (bounds.y + bounds.height).0,
        117,
        "4dp gap above the handle"
    );
    let snapshot = renderer.accessibility_snapshot().unwrap();
    assert_eq!(
        snapshot
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::Slider)
            .count(),
        1
    );
    let visible_default = renderer.read_pixels();
    settings.with_mut(|s| s.value_label = Some("Warm"));
    renderer.frames(3);
    assert_eq!(
        observed_labels(&renderer)[0].0,
        "Warm",
        "retained labels read current props"
    );
    assert_eq!(control(&renderer, "Value").value(), Some("Warm"));
    let image = renderer.read_pixels();
    assert!(
        image != visible_default,
        "changing a retained label updates its actual glyph pixels"
    );
    let pixel = |pixels: &[u8], x: usize, y: usize| -> [u8; 3] {
        pixels[(y * 500 + x) * 4..(y * 500 + x) * 4 + 3]
            .try_into()
            .unwrap()
    };
    let rect = observed_labels(&renderer)[0].1;
    let has_foreground = |pixels: &[u8], rect: compost_ui::PxRect, expected: [u8; 3]| {
        (rect.y.0 as usize..(rect.y + rect.height).0 as usize).any(|y| {
            (rect.x.0 as usize..(rect.x + rect.width).0 as usize).any(|x| {
                pixel(pixels, x, y)
                    .into_iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(b) <= 2)
            })
        })
    };
    assert_eq!(
        pixel(
            &image,
            (rect.x.0 + 5) as usize,
            (rect.y.0 + rect.height.0 / 2) as usize
        ),
        pixel(&image, 307, 367),
        "the label uses inverse surface above the slider's own clip"
    );
    assert!(
        has_foreground(&image, rect, pixel(&image, 337, 367)),
        "the label glyphs use inverse on surface"
    );
    settings.with_mut(|s| s.palette = Palette::Dark);
    renderer.frames(4);
    let dark = renderer.read_pixels();
    let rect = observed_labels(&renderer)[0].1;
    assert_eq!(
        pixel(
            &dark,
            (rect.x.0 + 5) as usize,
            (rect.y.0 + rect.height.0 / 2) as usize
        ),
        pixel(&dark, 307, 367),
        "a retained label follows the current dark theme"
    );
    assert!(
        has_foreground(&dark, rect, pixel(&dark, 337, 367)),
        "the retained glyphs follow the dark inverse on surface role"
    );
    settings.with_mut(|s| s.palette = Palette::Light);
    renderer.frames(4);
    let custom = renderer.read_pixels();
    assert!(custom != original);
    value.set(0.8);
    renderer.frames(3);
    assert!(
        observed_labels(&renderer)[0].1.x > bounds.x,
        "the label follows programmatic value changes"
    );
    focus::clear_focus(true);
    renderer.frames(12);
    assert!(
        observed_labels(&renderer).is_empty(),
        "blur settles the hide animation"
    );
    settings.with_mut(|s| {
        s.indicator = Visibility::Always;
        s.value_label = None;
    });
    value.set(0.25);
    renderer.frames(25);
    assert_eq!(observed_labels(&renderer)[0].0, "25");
    assert_eq!(control(&renderer, "Value").value(), Some("25%"));
    value.set(0.245);
    renderer.frames(3);
    assert_eq!(
        observed_labels(&renderer)[0].0,
        "25",
        "percentage labels round halfway upward"
    );
    assert_eq!(control(&renderer, "Value").value(), Some("25%"));
    let before_resize = renderer.read_pixels();
    renderer.resize(1, 1);
    renderer.frames(3);
    assert!(
        renderer
            .read_pixels()
            .chunks_exact(4)
            .all(|pixel| pixel[..3] == [255, 255, 255]),
        "collapsed page bounds do not retain a label"
    );
    renderer.resize(500, 500);
    renderer.frames(4);
    assert_pixels_near(&before_resize, &renderer.read_pixels(), 500);

    settings.with_mut(|s| {
        s.origin = Some((0.0, 0.0));
    });
    value.set(0.0);
    renderer.frames(3);
    let edge = observed_labels(&renderer)[0].1;
    assert!(edge.x.0 >= 12);
    assert!(
        edge.y.0 >= 72,
        "the label flips below a handle at the window top: {edge:?}"
    );
    assert!(edge.x + edge.width <= compost_ui::Px(488));
    value.set(0.25);
    settings.with_mut(|s| {
        s.origin = Some((80.0, 80.0));
        s.orientation = SliderOrientation::Vertical;
        s.reversed = true;
    });
    renderer.frames(3);
    let vertical = observed_labels(&renderer)[0].1;
    assert_eq!(
        (vertical.x + vertical.width).0,
        117,
        "4dp gap beside the vertical handle"
    );
    assert!(
        vertical.y.0 > 380 && (vertical.y + vertical.height).0 <= 488,
        "the label follows reversed vertical values and remains inside the window: {vertical:?}"
    );
    for kind in [Kind::Single, Kind::Centered] {
        settings.with_mut(|s| {
            s.kind = kind;
            s.orientation = SliderOrientation::Horizontal;
            s.reversed = false;
            s.origin = Some((80.0, 80.0));
        });
        value.set(0.25);
        renderer.frames(25);
        assert_eq!(observed_labels(&renderer).len(), 1);
        assert_eq!(
            (observed_labels(&renderer)[0].1.y + observed_labels(&renderer)[0].1.height).0,
            117
        );
    }
    settings.with_mut(|s| {
        s.kind = Kind::Range;
        s.start_value_label = Some("Low");
        s.end_value_label = Some("High");
    });
    range.set((0.2, 0.8));
    renderer.frames(25);
    let labels = observed_labels(&renderer);
    assert_eq!(labels.len(), 2);
    assert!(labels.iter().any(|(label, _)| label == "Low"));
    assert!(labels.iter().any(|(label, _)| label == "High"));
    assert_eq!(control(&renderer, "Interval start").value(), Some("Low"));
    assert_eq!(control(&renderer, "Interval end").value(), Some("High"));
    settings.with_mut(|s| s.disabled = true);
    renderer.frames(12);
    assert!(
        observed_labels(&renderer).is_empty(),
        "disabled handles hide both labels"
    );
    settings.with_mut(|s| {
        s.disabled = false;
        s.removed = true;
    });
    renderer.frames(3);
    assert!(
        observed_labels(&renderer).is_empty(),
        "removing the slider removes its popups"
    );
    settings.with_mut(|s| {
        s.removed = false;
        s.kind = Kind::Single;
        s.value_label = Some("Back");
    });
    renderer.frames(25);
    assert_eq!(
        observed_labels(&renderer)[0].0,
        "Back",
        "a newly mounted slider shows only its own label"
    );
    settings.with_mut(|s| s.indicator = Visibility::Hidden);
    renderer.frames(3);
    assert!(
        observed_labels(&renderer).is_empty(),
        "switching the feature off removes the popup"
    );
    settings.set(Settings {
        origin: Some((80.0, 80.0)),
        indicator: Visibility::OnInteraction,
        clip_slider: true,
        references: true,
        ..Default::default()
    });
    value.set(0.25);
    focus::clear_focus(true);
    renderer.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(490.0, 490.0));
    renderer.frames(25);
    assert_pixels_near(&original, &renderer.read_pixels(), 500);
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn slider_value_indicators_follow_handles_props_visibility_and_lifetime() {
    crate::test_utils::run_isolated_test(
        "md3::slider::orientation_tests::slider_value_indicators_follow_handles_props_visibility_and_lifetime",
        check_value_indicators,
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn presentation_uses_native_handle_geometry_without_starting_interaction() {
    crate::test_utils::run_isolated_test(
        "md3::slider::orientation_tests::presentation_uses_native_handle_geometry_without_starting_interaction",
        || {
            let observed = compost_ui::testing::TestProbe::default();
            let mut renderer = UiTest::new()
                .viewport(500, 500)
                .rendered(crate::CompostComponents)
                .content(|| fixture(observed.clone()));
            renderer.frames(3);
            let settings = observed.get().settings.unwrap();
            let controller = observed.get().controller.unwrap();
            for kind in [Kind::Single, Kind::Centered] {
                for orientation in [SliderOrientation::Horizontal, SliderOrientation::Vertical] {
                    settings.set(Settings {
                        kind,
                        orientation,
                        overrides: true,
                        presentation_state: Some(InteractionVisualState::Pressed),
                        ..Default::default()
                    });
                    renderer.frames(3);
                    let before = observed.get().value.unwrap().get();
                    assert!(!controller.with(|controller| controller.is_dragging()));
                    assert!(!controller.with(|controller| controller.is_focused()));
                    let semantics = renderer.accessibility_snapshot().unwrap();
                    let id = semantics
                        .nodes
                        .iter()
                        .find(|(_, node)| text_matches(node.label(), "Value"))
                        .unwrap()
                        .0;
                    assert_ne!(semantics.focus, id);
                    let pressed = renderer.read_pixels();
                    let thumb_span = |pixels: &[u8]| {
                        let points: Vec<_> = pixels
                            .chunks_exact(4)
                            .enumerate()
                            .filter(|(_, pixel)| pixel[0] > 240 && pixel[1] > 240 && pixel[2] < 240)
                            .map(|(index, _)| {
                                if orientation == SliderOrientation::Horizontal {
                                    index % 500
                                } else {
                                    index / 500
                                }
                            })
                            .collect();
                        assert!(
                            !points.is_empty(),
                            "native yellow thumb pixels must be visible: {kind:?}, {orientation:?}"
                        );
                        points.iter().max().unwrap() - points.iter().min().unwrap() + 1
                    };
                    assert_eq!(
                        thumb_span(&pressed),
                        2,
                        "pressed handle uses the native two-pixel width"
                    );
                    settings.with_mut(|settings| settings.presentation_state = None);
                    renderer.frames(3);
                    let resting = renderer.read_pixels();
                    settings.with_mut(|settings| {
                        settings.presentation_state = Some(InteractionVisualState::Focus)
                    });
                    renderer.frames(3);
                    let focus_preview = renderer.read_pixels();
                    let changed: Vec<_> = focus_preview
                        .chunks_exact(4)
                        .zip(resting.chunks_exact(4))
                        .enumerate()
                        .filter(|(_, (focused, pressed))| !pixel_near(focused, pressed))
                        .map(|(index, _)| (index % 500, index / 500))
                        .collect();
                    let ring_width = changed.iter().map(|point| point.0).max().unwrap()
                        - changed.iter().map(|point| point.0).min().unwrap()
                        + 1;
                    let ring_height = changed.iter().map(|point| point.1).max().unwrap()
                        - changed.iter().map(|point| point.1).min().unwrap()
                        + 1;
                    assert_eq!(
                        (ring_width, ring_height),
                        if orientation == SliderOrientation::Horizontal {
                            (20, 64)
                        } else {
                            (64, 20)
                        }
                    );
                    assert!(
                        renderer.accessibility_action(id, compost_ui::accesskit::Action::Focus)
                    );
                    renderer.frames(3);
                    assert!(controller.with(|controller| controller.is_focused()));
                    assert!(controller.with(|controller| controller.focus.is_focus_visible()));
                    assert_pixels_near(&focus_preview, &renderer.read_pixels(), 500);
                    settings.with_mut(|settings| {
                        settings.presentation_state = Some(InteractionVisualState::Pressed)
                    });
                    renderer.frames(3);
                    assert_pixels_near(&focus_preview, &renderer.read_pixels(), 500);
                    focus::clear_focus(true);
                    renderer.frames(3);

                    settings.with_mut(|settings| settings.presentation_state = None);
                    renderer.frames(3);
                    assert_eq!(thumb_span(&renderer.read_pixels()), 4);
                    assert_eq!(observed.get().value.unwrap().get(), before);
                    settings.with_mut(|settings| {
                        settings.disabled = true;
                        settings.presentation_state = Some(InteractionVisualState::Pressed);
                    });
                    renderer.frames(3);
                    let disabled = renderer.read_pixels();
                    settings.with_mut(|settings| settings.presentation_state = None);
                    renderer.frames(3);
                    assert_pixels_near(&disabled, &renderer.read_pixels(), 500);
                }
            }
        },
    );
}

#[test]
fn local_indicator_tracks_thumb_outside_slider_clip_and_hides_when_offscreen() {
    let observed = compost_ui::testing::TestProbe::default();
    let mut ui = UiTest::new()
        .viewport(500, 400)
        .content(|| fixture(observed.clone()));
    ui.frame();
    let handles = observed.get();
    let settings = handles.settings.unwrap();
    settings.with_mut(|settings| {
        settings.origin = Some((80.0, 80.0));
        settings.clip_slider = true;
        settings.indicator = super::SliderValueIndicatorVisibility::Always;
    });
    ui.frames(35);
    let labels = observed_labels(&ui);
    let [(label, rect)] = labels.as_slice() else {
        panic!("expected one label: {labels:?}")
    };
    assert_eq!(label, "25");
    assert!(rect.y + rect.height < compost_ui::Px(80));
    handles.value.unwrap().set(0.75);
    settings.with_mut(|settings| settings.origin = Some((96.0, 80.0)));
    ui.frames(3);
    let labels = observed_labels(&ui);
    assert_eq!(labels[0].0, "75");
    assert!(labels[0].1.x > rect.x + compost_ui::Px(16));
    settings.with_mut(|settings| settings.origin = Some((800.0, 800.0)));
    ui.frames(3);
    assert!(observed_labels(&ui).is_empty());
}

fn observed_labels(renderer: &UiTest) -> Vec<(String, compost_ui::PxRect)> {
    renderer
        .inspect_components()
        .nodes()
        .iter()
        .filter_map(|node| {
            let semantics = node.semantics()?;
            if semantics.key.as_deref() != Some("slider-value-label") {
                return None;
            }
            Some((semantics.label.clone()?, node.bounds()?.rounded()))
        })
        .collect()
}
