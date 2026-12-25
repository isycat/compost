//! Visual modifiers for backgrounds and borders.
//!
//! ## Usage
//!
//! Apply shape backgrounds and borders.

use compost_ui::{Color, Dp, DrawModifierContent, DrawModifierContext, DrawModifierNode, PxSize};

use crate::{
    pipelines::shape::command::ShapeCommand,
    shape_def::{ResolvedShape, Shape},
};

pub(super) fn shape_background_command(color: Color, shape: Shape, size: PxSize) -> ShapeCommand {
    match shape.resolve_for_size(size) {
        ResolvedShape::Rounded {
            corner_radii,
            corner_g2,
        } => ShapeCommand::Rect {
            color,
            corner_radii,
            corner_g2,
        },
        ResolvedShape::Ellipse => ShapeCommand::Ellipse { color },
    }
}

pub(crate) fn border_width_px(width: Dp, size: PxSize) -> f32 {
    if !(width.0 >= 0.0) {
        return 0.0;
    }
    let shortest = size.width.to_f32().min(size.height.to_f32());
    width
        .to_pixels_f32()
        .ceil()
        .max(1.0)
        .min((shortest * 0.5).ceil())
}

fn shape_border_command(color: Color, width: Dp, shape: Shape, size: PxSize) -> ShapeCommand {
    let border_width = border_width_px(width, size);
    match shape.resolve_for_size(size) {
        ResolvedShape::Rounded {
            corner_radii,
            corner_g2,
        } => ShapeCommand::OutlinedRect {
            color,
            corner_radii,
            corner_g2,
            border_width,
        },
        ResolvedShape::Ellipse => ShapeCommand::OutlinedEllipse {
            color,
            border_width,
        },
    }
}

#[derive(Clone)]
pub(crate) struct BackgroundModifierNode {
    pub color: Color,
    pub shape: Shape,
}

impl DrawModifierNode for BackgroundModifierNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        {
            let mut metadata = ctx.render_input.metadata_mut();
            let size = metadata
                .computed_data()
                .expect("background modifier must have computed size before record");
            metadata
                .fragment_mut()
                .push_draw_command(shape_background_command(
                    self.color,
                    self.shape,
                    size.into(),
                ));
        }
        content.draw(ctx.render_input);
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ScaledBackgroundModifierNode {
    pub color: Color,
    pub shape: Shape,
    pub scale: [f32; 2],
}

impl DrawModifierNode for ScaledBackgroundModifierNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        {
            let mut metadata = ctx.render_input.metadata_mut();
            let size = metadata
                .computed_data()
                .expect("measured scaled background");
            let (corner_radii, corner_g2) = match self.shape.resolve_for_size(size.into()) {
                ResolvedShape::Rounded {
                    corner_radii,
                    corner_g2,
                } => (corner_radii, corner_g2),
                ResolvedShape::Ellipse => ([-1.0; 4], [0.0; 4]),
            };
            metadata
                .fragment_mut()
                .push_draw_command(ShapeCommand::ScaledRect {
                    color: self.color,
                    corner_radii,
                    corner_g2,
                    scale: self.scale,
                });
        }
        content.draw(ctx.render_input);
    }
}

#[derive(Clone)]
pub(crate) struct BorderModifierNode {
    pub width: Dp,
    pub color: Color,
    pub shape: Shape,
}

impl DrawModifierNode for BorderModifierNode {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        content.draw(ctx.render_input);
        let mut metadata = ctx.render_input.metadata_mut();
        let size = metadata
            .computed_data()
            .expect("border modifier must have computed size before record");
        metadata
            .fragment_mut()
            .push_draw_command(shape_border_command(
                self.color,
                self.width,
                self.shape,
                size.into(),
            ));
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{
        Modifier, State, compost,
        modifier::ModifierCapabilityExt as _,
        remember,
        testing::{TestProbe, UiTest},
    };

    use crate::{
        boxed::boxed,
        md3::{surface::surface, theme::material_theme},
        modifier::ModifierExt as _,
    };

    use super::*;

    #[derive(Clone, Copy, Default, PartialEq)]
    struct FixtureHandles {
        opacity: Option<State<f32>>,
        clipped: Option<State<bool>>,
        stage: Option<State<u8>>,
        clicks: Option<State<usize>>,
    }

    #[compost]
    fn visual_fixture(probe: TestProbe<FixtureHandles>) {
        let opacity = remember(|| 0.5f32);
        let clipped = remember(|| false);
        probe.set(FixtureHandles {
            opacity: Some(opacity),
            clipped: Some(clipped),
            ..Default::default()
        });
        material_theme().child(move || {
            boxed()
                .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
                .children(move || {
                    let mut modifier = Modifier::new()
                        .size(Dp(40.0), Dp(40.0))
                        .alpha(opacity.get());
                    if clipped.get() {
                        modifier = modifier.clip_to_bounds();
                    }
                    boxed().modifier(modifier).children(|| {
                        surface()
                            .style(Color::new(1.0, 0.0, 0.0, 1.0).into())
                            .modifier(
                                Modifier::new()
                                    .size(Dp(40.0), Dp(40.0))
                                    .offset(Dp(40.0), Dp(0.0)),
                            )
                            .child(|| {});
                    });
                });
        });
    }

    #[test]
    #[ignore = "Requires a native GPU adapter"]
    fn cached_layout_rebuilds_opacity_and_clipping_for_each_record_pass() {
        let probe = TestProbe::default();
        let observed = probe.clone();
        let mut renderer = UiTest::new()
            .viewport(160, 100)
            .rendered(crate::CompostComponents)
            .content(move || visual_fixture(probe.clone()));
        renderer.frames(1);
        let half_opacity = renderer.read_pixels();
        renderer.frames(3);
        let repeated = renderer.read_pixels();
        assert!(
            half_opacity == repeated,
            "constant alpha must not accumulate across cached frames"
        );

        observed.get().opacity.expect("fixture state").set(0.0);
        renderer.frames(3);
        let invisible = renderer.read_pixels();
        assert_eq!(
            invisible, half_opacity,
            "the only child lies outside the isolated layer"
        );
        observed.get().opacity.expect("fixture state").set(1.0);
        renderer.frames(3);
        let visible = renderer.read_pixels();
        assert!(
            visible != invisible,
            "an alpha-zero subtree must become visible again"
        );
        assert!(visible != half_opacity);

        observed.get().clipped.expect("fixture state").set(true);
        renderer.frames(3);
        let clipped = renderer.read_pixels();
        assert!(
            clipped == invisible,
            "the offset child must be clipped outside the container"
        );
        observed.get().clipped.expect("fixture state").set(false);
        renderer.frames(3);
        let unclipped = renderer.read_pixels();
        assert!(
            unclipped == visible,
            "removed clipping must not persist on a layout cache hit"
        );
    }

    #[test]
    #[ignore = "Requires a native GPU adapter"]
    fn half_opacity_composites_overlapping_children_once_and_preserves_modifier_order() {
        let decode = |byte: u8| ((f32::from(byte) / 255.0 + 0.055) / 1.055).powf(2.4);
        let underlay = Color::from_rgb(decode(24), decode(34), decode(56));
        for background_before in [true, false] {
            let mut ui = UiTest::new()
                .viewport(80, 56)
                .rendered(crate::CompostComponents)
                .content(move || {
                    boxed()
                        .modifier(Modifier::new().fill_max_size().background(underlay))
                        .children(move || {
                            let bounds = Modifier::new()
                                .offset(Dp(16.0), Dp(14.0))
                                .size(Dp(40.0), Dp(24.0));
                            let layer = if background_before {
                                bounds.background(Color::GREEN).alpha(0.5)
                            } else {
                                bounds.alpha(0.5).background(Color::GREEN)
                            };
                            boxed().modifier(layer).children(|| {
                                boxed().modifier(
                                    Modifier::new()
                                        .offset(Dp(2.0), Dp(2.0))
                                        .size(Dp(24.0), Dp(16.0))
                                        .background(Color::RED),
                                );
                                boxed().modifier(
                                    Modifier::new()
                                        .offset(Dp(14.0), Dp(2.0))
                                        .size(Dp(24.0), Dp(16.0))
                                        .background(Color::BLUE),
                                );
                            });
                        });
                });
            ui.frame();
            let rgba = ui.read_pixels();
            let pixel = |x: usize, y: usize| &rgba[(y * 80 + x) * 4..(y * 80 + x + 1) * 4];
            assert_eq!(pixel(4, 4), [24, 34, 56, 255]);
            assert_eq!(pixel(35, 22), pixel(49, 22));
            if background_before {
                assert_eq!(pixel(35, 22), [0, 127, 128, 255]);
                assert_eq!(pixel(20, 34), [0, 255, 0, 255]);
            } else {
                assert_eq!(pixel(22, 22), [140, 17, 28, 255]);
                assert_eq!(pixel(35, 22), [12, 17, 156, 255]);
                assert_eq!(pixel(20, 34), [12, 145, 28, 255]);
            }
        }
    }

    #[compost]
    fn shape_fixture(probe: TestProbe<FixtureHandles>) {
        let stage = remember(|| 0u8);
        let clicks = remember(|| 0usize);
        let raster = remember(|| crate::image::ImageData::from_rgba(vec![0, 0, 255, 255], 1, 1));
        probe.set(FixtureHandles {
            stage: Some(stage),
            clicks: Some(clicks),
            ..Default::default()
        });
        material_theme().child(move || {
            boxed()
                .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
                .children(move || {
                    let mut modifier = Modifier::new()
                        .size(Dp(100.0), Dp(80.0))
                        .push_placement(crate::test_utils::PixelOffset(10.25, 10.75));
                    if stage.get() != 2 {
                        modifier = modifier.clip_shape(Shape::Ellipse);
                    }
                    boxed()
                        .modifier(modifier.background(Color::RED))
                        .children(move || {
                            boxed()
                                .modifier(
                                    Modifier::new()
                                        .size(Dp(80.0), Dp(80.0))
                                        .offset(Dp(60.0), Dp(0.0))
                                        .clip_shape(Shape::rounded_rectangle(Dp(20.0))),
                                )
                                .children(move || {
                                    if stage.get() == 3 {
                                        crate::experiment::hig::glass::glass()
                                            .blur_radius(Dp(4.0))
                                            .contrast(1.1)
                                            .tint_color(Color::BLUE)
                                            .shape(Shape::RECTANGLE)
                                            .modifier(Modifier::new().fill_max_size())
                                            .child(|| {});
                                    } else if stage.get() == 1 {
                                        crate::image::image()
                                            .painter(raster.get())
                                            .modifier(Modifier::new().fill_max_size());
                                    } else {
                                        surface()
                                            .style(Color::BLUE.into())
                                            .elevation(Dp(3.0))
                                            .modifier(Modifier::new().fill_max_size())
                                            .child(|| {});
                                    }
                                    crate::md3::text::text("Mask")
                                        .color(Color::BLACK)
                                        .modifier(Modifier::new().offset(Dp(0.0), Dp(40.0)));
                                });
                        });
                    boxed().modifier(
                        Modifier::new()
                            .size(Dp(20.0), Dp(20.0))
                            .offset(Dp(160.0), Dp(10.0))
                            .background(Color::GREEN),
                    );
                    boxed().modifier(
                        Modifier::new()
                            .size(Dp(20.0), Dp(20.0))
                            .push_placement(crate::test_utils::PixelOffset(-19.75, 200.25))
                            .background(Color::RED),
                    );
                    boxed()
                        .modifier(
                            Modifier::new()
                                .size(Dp(100.0), Dp(80.0))
                                .offset(Dp(10.0), Dp(110.0))
                                .clip_shape(Shape::Ellipse),
                        )
                        .children(move || {
                            crate::md3::button::button()
                                .modifier(Modifier::new().fill_max_size())
                                .shape(Shape::RECTANGLE)
                                .on_click(move || clicks.with_mut(|value| *value += 1))
                                .child(|| {});
                        });
                });
        });
    }

    #[test]
    #[ignore = "requires a GPU adapter"]
    fn nested_clips_preserve_backgrounds_drawn_outside_each_scope() {
        let mut renderer = UiTest::new()
            .viewport(32, 32)
            .rendered(crate::CompostComponents)
            .content(|| {
                boxed()
                    .modifier(
                        Modifier::new()
                            .fill_max_size()
                            .background(Color::RED)
                            .clip_shape(Shape::Ellipse)
                            .background(Color::GREEN)
                            .padding_all(Dp(8.0))
                            .clip_shape(Shape::Ellipse),
                    )
                    .children(|| {
                        boxed().modifier(Modifier::new().fill_max_size().background(Color::BLUE));
                    });
            });
        renderer.frames(2);
        let pixels = renderer.read_pixels();
        let pixel = |x: usize, y: usize| &pixels[(y * 32 + x) * 4..][..4];
        assert_eq!(pixel(1, 1), [255, 0, 0, 255]);
        assert_eq!(pixel(5, 16), [0, 255, 0, 255]);
        assert_eq!(pixel(9, 9), [0, 255, 0, 255]);
        assert_eq!(pixel(16, 16), [0, 0, 255, 255]);
    }

    #[test]
    #[ignore = "requires a GPU adapter"]
    fn faded_groups_look_the_same_wherever_they_stand_and_whatever_they_are_nested_in() {
        #[compost]
        fn faded() {
            boxed()
                .modifier(
                    Modifier::new()
                        .size(Dp(41.0), Dp(33.0))
                        .alpha(0.5)
                        .clip_shape(Shape::rounded_rectangle(Dp(12.0)))
                        .background(Color::BLUE),
                )
                .children(|| {
                    boxed().modifier(
                        Modifier::new()
                            .size(Dp(20.0), Dp(20.0))
                            .offset(Dp(10.0), Dp(6.0))
                            .alpha(0.5)
                            .clip_shape(Shape::Ellipse)
                            .background(Color::RED),
                    );
                    boxed().modifier(
                        Modifier::new()
                            .size(Dp(9.5), Dp(8.5))
                            .offset(Dp(30.0), Dp(20.0))
                            .draw_behind(|scope: crate::canvas::DrawScope| {
                                let size = [scope.width - 0.5, scope.height - 0.5];
                                scope.draw_round_rect([0.25; 2], size, 2.0, Color::GREEN);
                            }),
                    );
                    crate::md3::text::text("Ag").color(Color::BLACK);
                });
        }
        #[compost]
        fn placed(x: i32, y: i32, alpha: f32) {
            boxed()
                .modifier(
                    Modifier::new()
                        .offset(Dp(f64::from(x)), Dp(f64::from(y)))
                        .size(Dp(60.0), Dp(50.0))
                        .alpha(alpha),
                )
                .children(|| faded());
        }
        let mut ui = UiTest::new()
            .viewport(200, 160)
            .samples(4)
            .rendered(crate::CompostComponents)
            .content(|| {
                boxed()
                    .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
                    .children(|| {
                        placed(3, 5, 1.0);
                        placed(130, 90, 1.0);
                        placed(70, 40, 0.5);
                        placed(3, 90, 0.5);
                        placed(190, 40, 0.5);
                    });
            });
        ui.frames(2);
        let pixels = ui.read_pixels();
        let part = |x: usize, y: usize| -> Vec<&[u8]> {
            (y..y + 50)
                .map(|row| &pixels[(row * 200 + x) * 4..][..60 * 4])
                .collect()
        };
        let at = |x: usize, y: usize| &pixels[(y * 200 + x) * 4..][..3];
        assert!(part(3, 5) == part(130, 90));
        assert!(part(70, 40) == part(3, 90));
        assert!((126..=129).contains(&at(40, 30)[0]) && (190..=193).contains(&at(107, 65)[0]));
        assert!(
            at(37, 29)[1] > at(37, 29)[2],
            "what a canvas draws is there"
        );
        assert_eq!(at(3, 5), [255, 255, 255], "the corner is cut");
        assert_eq!(
            at(199, 65)[0],
            at(79, 65)[0],
            "cut by the window, it stays where it is"
        );
    }

    fn check_shape_clipping(samples: u32) {
        use compost_ui::{MOUSE_POINTER_ID, PressKeyEventType, PxPosition};

        let probe = TestProbe::default();

        let observed = probe.clone();

        let mut renderer = UiTest::new()
            .viewport(200, 220)
            .samples(samples)
            .rendered(crate::CompostComponents)
            .content(move || shape_fixture(probe.clone()));
        renderer.frames(8);
        let first = renderer.read_pixels();
        let pixel = |pixels: &[u8], x: usize, y: usize| {
            pixels[(y * 200 + x) * 4..(y * 200 + x) * 4 + 4].to_vec()
        };
        assert_eq!(pixel(&first, 11, 11), [255, 255, 255, 255]);
        assert_eq!(pixel(&first, 60, 25), [255, 0, 0, 255]);
        assert_eq!(pixel(&first, 95, 30), [0, 0, 255, 255]);
        assert_eq!(pixel(&first, 130, 30), [255, 255, 255, 255]);
        assert_eq!(pixel(&first, 165, 15), [0, 255, 0, 255]);
        let coverage_pixels = (11..88)
            .flat_map(|y| (11..55).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let value = pixel(&first, x, y);
                value[0] == 255 && value[1] > 0 && value[1] < 255 && value[1] == value[2]
            })
            .count();
        if samples == 4 {
            assert!(
                pixel(&first, 0, 205)[1] < 255,
                "culling must preserve subpixel coverage at the viewport edge"
            );
            assert!(
                pixel(&first, 60, 10)[1] < 255,
                "fractional draw scissors must preserve the mask's top coverage"
            );
            assert!(
                coverage_pixels > 0,
                "multisample shape edges must retain partial coverage"
            );
        }
        observed.get().stage.expect("stage").set(1);
        renderer.frames(6);
        let raster = renderer.read_pixels();
        assert_eq!(pixel(&raster, 95, 30), [0, 0, 255, 255]);
        assert_eq!(pixel(&raster, 130, 30), [255, 255, 255, 255]);
        observed.get().stage.expect("stage").set(3);
        renderer.frames(6);
        let sampled = renderer.read_pixels();
        assert_eq!(pixel(&sampled, 11, 11), [255, 255, 255, 255]);
        assert_eq!(pixel(&sampled, 130, 30), [255, 255, 255, 255]);
        assert_ne!(pixel(&sampled, 95, 30), [255, 255, 255, 255]);
        observed.get().stage.expect("stage").set(2);
        renderer.frames(6);
        assert_eq!(pixel(&renderer.read_pixels(), 11, 11), [255, 0, 0, 255]);
        observed.get().stage.expect("stage").set(0);
        renderer.frames(6);
        assert!(
            renderer.read_pixels() == first,
            "cached masks must restore exactly"
        );

        let clicks = observed.get().clicks.expect("click state");
        for (x, y, expected) in [(11.0, 111.0, 0), (60.0, 150.0, 1)] {
            let point = PxPosition::from_f32_xy(x, y);
            renderer.pointer_move(MOUSE_POINTER_ID, point);
            renderer.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            renderer.frames(1);
            renderer.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            renderer.frames(3);
            assert_eq!(clicks.get(), expected, "clipped pointer target at {x},{y}");
        }
        renderer.pointer_press(
            MOUSE_POINTER_ID,
            PxPosition::from_f32_xy(60.0, 150.0),
            PressKeyEventType::Left,
        );
        renderer.frames(1);
        let corner = PxPosition::from_f32_xy(11.0, 111.0);
        renderer.pointer_move(MOUSE_POINTER_ID, corner);
        renderer.pointer_release(MOUSE_POINTER_ID, corner, PressKeyEventType::Left);
        renderer.frames(3);
        assert_eq!(
            clicks.get(),
            1,
            "releasing outside the mask cancels activation"
        );
    }

    #[test]
    #[ignore = "Requires a native GPU adapter"]
    fn shape_clips_survive_nested_masks_barriers_and_input_at_one_sample() {
        check_shape_clipping(1);
    }

    #[test]
    #[ignore = "Requires a native GPU adapter"]
    fn shape_clips_survive_nested_masks_barriers_and_input_at_four_samples() {
        check_shape_clipping(4);
    }
    #[test]
    #[ignore = "Requires a native GPU adapter for border pixels"]
    fn border_pixels_match_compose_at_integer_and_fractional_density() {
        for (width, name) in [(0.0, "0.0"), (1.0, "1.0"), (1.5, "1.5")] {
            for extent in [16_u32, 24] {
                let mut ui = UiTest::new()
                    .viewport(extent, extent)
                    .scale_factor(f64::from(extent) / 16.0)
                    .rendered(crate::CompostComponents)
                    .content(move || {
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .fill_max_size()
                                    .background(Color::BLACK)
                                    .border(Dp(width), Color::WHITE),
                            )
                            .children(|| {});
                    });
                ui.frames(3);
                let actual = ui.read_pixels();
                let expected = ::image::open(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                        "tests/fixtures/compose-border/kotlin-border-{name}-{extent}.png"
                    )),
                )
                .unwrap()
                .to_rgba8();
                assert_eq!(actual, *expected.as_raw(), "{name} dp at {extent} px");
            }
        }
    }
}
