use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    Color, Dp, DrawModifierContent, DrawModifierContext, DrawModifierNode, Modifier, State,
    compost,
    modifier::ModifierCapabilityExt as _,
    remember, scaled_box,
    testing::{TestProbe, UiTest},
};

use crate::{
    alignment::Alignment, boxed::boxed, column::column, modifier::ModifierExt as _,
    shape_def::Shape,
};

const BATCH_COUNT: usize = 300;
const VIEWPORT_WIDTH: u32 = 8 + BATCH_COUNT as u32 * 16;

#[test]
#[ignore = "requires a native GPU adapter"]
fn circular_clips_match_reference_corner_coverage_with_and_without_msaa() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::circular_clips_match_reference_corner_coverage_with_and_without_msaa",
        || {
            for samples in [1, 4] {
                let mut ui = UiTest::new()
                    .viewport(240, 240)
                    .scale_factor(1.5)
                    .samples(samples)
                    .rendered(crate::CompostComponents)
                    .content(|| {
                        boxed()
                            .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                            .children(|| {
                                for (index, radius) in [2.0, 4.0, 6.0, 12.0].into_iter().enumerate()
                                {
                                    use compost_foundation::shape_def::RoundedCorner;
                                    let corner = RoundedCorner::manual(Dp(radius), 2.0);
                                    let shape = Shape::RoundedRectangle {
                                        top_left: corner,
                                        top_right: corner,
                                        bottom_right: corner,
                                        bottom_left: corner,
                                    };
                                    boxed()
                                        .modifier(
                                            Modifier::new()
                                                .offset(
                                                    Dp((4 + index % 2 * 80) as f64),
                                                    Dp((4 + index / 2 * 80) as f64),
                                                )
                                                .size(Dp(64.0), Dp(64.0))
                                                .clip_shape(shape),
                                        )
                                        .children(move || {
                                            boxed().modifier(
                                                Modifier::new()
                                                    .fill_max_size()
                                                    .background(Color::WHITE),
                                            );
                                            if index % 2 == 1 {
                                                crate::md3::text::text("A")
                                                    .modifier(
                                                        Modifier::new().offset(Dp(24.0), Dp(18.0)),
                                                    )
                                                    .color(Color::BLACK);
                                            }
                                            if index >= 2 {
                                                crate::canvas::canvas(
                                                    |scope: crate::canvas::DrawScope| {
                                                        scope.draw_circle(
                                                            [3.0, 3.0],
                                                            2.0,
                                                            Color::BLACK,
                                                        );
                                                    },
                                                )
                                                .modifier(
                                                    Modifier::new()
                                                        .offset(Dp(16.0), Dp(16.0))
                                                        .size(Dp(6.0), Dp(6.0)),
                                                );
                                            }
                                        });
                                }
                            });
                    });
                ui.frames(2);
                let actual = ui.read_pixels();
                for (x, y, gray) in [
                    (6, 6, 0),
                    (7, 6, 149),
                    (8, 6, 242),
                    (54, 6, 255),
                    (99, 6, 242),
                    (100, 6, 149),
                    (101, 6, 0),
                    (129, 6, 117),
                    (127, 7, 35),
                    (131, 6, 249),
                    (11, 126, 78),
                    (12, 126, 163),
                    (14, 126, 251),
                    (138, 126, 40),
                    (139, 126, 110),
                    (143, 126, 253),
                ] {
                    let index = (y * 240 + x) * 4;
                    assert_eq!(
                        &actual[index..index + 4],
                        &[gray, gray, gray, 255],
                        "{samples} samples at ({x}, {y})"
                    );
                }
            }
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn rectangular_child_clips_preserve_the_outer_soft_edge_and_the_color_boundary() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::rectangular_child_clips_preserve_the_outer_soft_edge_and_the_color_boundary",
        || {
            for samples in [1, 4] {
                let mut ui = UiTest::new()
                    .viewport(96, 96)
                    .samples(samples)
                    .scale_factor(1.5)
                    .rendered(crate::CompostComponents)
                    .content(|| {
                        boxed()
                            .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                            .children(|| {
                                let corner = compost_foundation::shape_def::RoundedCorner::manual(
                                    Dp(2.0),
                                    2.0,
                                );
                                let shape = Shape::RoundedRectangle {
                                    top_left: corner,
                                    top_right: corner,
                                    bottom_left: corner,
                                    bottom_right: corner,
                                };
                                crate::row::row()
                                    .modifier(Modifier::new().clip_shape(shape))
                                    .children(|| {
                                        for tint in [Color::RED, Color::BLUE] {
                                            boxed()
                                                .modifier(
                                                    Modifier::new()
                                                        .size(Dp(32.0), Dp(64.0))
                                                        .clip_to_bounds(),
                                                )
                                                .children(move || {
                                                    boxed().modifier(
                                                        Modifier::new()
                                                            .fill_max_size()
                                                            .background(tint),
                                                    );
                                                });
                                        }
                                    });
                            });
                    });
                ui.frames(2);
                let pixels = ui.read_pixels();
                let pixel = |x: usize, y: usize| &pixels[(y * 96 + x) * 4..][..4];
                assert!(matches!(pixel(1, 0), [1..=254, 0, 0, 255]));
                assert!(matches!(pixel(94, 0), [0, 0, 1..=254, 255]));
                assert_eq!(pixel(47, 48), [255, 0, 0, 255]);
                assert_eq!(pixel(48, 48), [0, 0, 255, 255]);
            }
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn unbounded_centered_column_pixels_match_compose_at_both_densities() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::unbounded_centered_column_pixels_match_compose_at_both_densities",
        || {
            let cases: [(f64, &[u8]); 2] = [
                (
                    1.0,
                    include_bytes!(
                        "../../../tests/fixtures/compose-wrap-content/wrap-content-height-100.png"
                    ),
                ),
                (
                    1.5,
                    include_bytes!(
                        "../../../tests/fixtures/compose-wrap-content/wrap-content-height-150.png"
                    ),
                ),
            ];
            for (density, reference) in cases {
                let expected = image::load_from_memory(reference).unwrap().to_rgba8();
                let mut ui = UiTest::new()
                    .viewport(expected.width(), expected.height())
                    .scale_factor(density)
                    .rendered(crate::CompostComponents)
                    .content(|| {
                        boxed()
                            .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                            .children(|| {
                                boxed()
                                    .alignment(Alignment::Center)
                                    .modifier(
                                        Modifier::new().size(Dp(80.0), Dp(44.0)).clip_to_bounds(),
                                    )
                                    .children(|| {
                                        column()
                                            .modifier(
                                                Modifier::new()
                                                    .wrap_content_height(Alignment::Center, true)
                                                    .offset(Dp::ZERO, Dp(-2.0)),
                                            )
                                            .item_spacing(Dp(4.0))
                                            .children(|| {
                                                for color in [Color::RED, Color::GREEN, Color::BLUE]
                                                {
                                                    boxed().modifier(
                                                        Modifier::new()
                                                            .fill_max_width()
                                                            .height(Dp(22.0))
                                                            .background(color),
                                                    );
                                                }
                                            });
                                    });
                            });
                    });
                ui.frames(2);
                let actual = ui.read_pixels();
                assert!(
                    actual == expected.as_raw().as_slice(),
                    "pixels differ at {density}Ãƒâ€”"
                );
            }
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn elevation_shadow_leaves_the_casters_interior_untinted() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::elevation_shadow_leaves_the_casters_interior_untinted",
        || {
            for srgb in [true, false] {
                let mut ui = UiTest::new()
                    .viewport(180, 160)
                    .rendered(crate::test_utils::TestComponents { srgb })
                    .content(|| {
                        boxed()
                            .modifier(Modifier::new().fill_max_size().background(Color::BLUE))
                            .children(|| {
                                boxed().modifier(crate::modifier::elevation_shadow(
                                    Modifier::new()
                                        .offset(Dp(40.0), Dp(40.0))
                                        .size(Dp(100.0), Dp(50.0)),
                                    Dp(24.0),
                                    Shape::RECTANGLE,
                                    Color::GREEN,
                                    Color::GREEN,
                                    true,
                                ));
                            });
                    });
                ui.frames(2);
                let pixels = ui.read_pixels();
                let pixel = |x: usize, y: usize| {
                    let offset = (y * 180 + x) * 4;
                    &pixels[offset..offset + 4]
                };
                assert_eq!(pixel(80, 65), &[0, 0, 255, 255]);
                let penumbra = pixel(80, 96);
                assert!(penumbra[1] > 0);
                assert!(
                    (i32::from(penumbra[1]) + i32::from(penumbra[2]) - 255).abs() <= 3,
                    "sRGB source-over on blue in scene srgb={srgb}: {penumbra:?}"
                );
                assert_eq!(pixel(179, 159), &[0, 0, 255, 255]);
            }
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn rounded_ambient_shadow_reaches_the_inner_edges_around_an_open_center() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::rounded_ambient_shadow_reaches_the_inner_edges_around_an_open_center",
        || {
            use compost_foundation::shape_def::RoundedCorner;

            let mut ui = UiTest::new()
                .viewport(180, 160)
                .rendered(crate::test_utils::TestComponents { srgb: true })
                .content(|| {
                    let corner = RoundedCorner::manual(Dp(12.0), 2.0);
                    let shape = Shape::RoundedRectangle {
                        top_left: corner,
                        top_right: corner,
                        bottom_left: corner,
                        bottom_right: corner,
                    };
                    boxed()
                        .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                        .children(move || {
                            boxed().modifier(crate::modifier::elevation_shadow(
                                Modifier::new()
                                    .offset(Dp(40.0), Dp(40.0))
                                    .size(Dp(100.0), Dp(50.0)),
                                Dp(24.0),
                                shape,
                                Color::GREEN,
                                Color::TRANSPARENT,
                                false,
                            ));
                        });
                });
            ui.frames(2);
            let pixels = ui.read_pixels();
            let green = |x: usize, y: usize| pixels[(y * 180 + x) * 4 + 1];
            assert!(green(85, 46) > 0);
            assert!(green(46, 65) > 0);
            assert_eq!(green(85, 65), 0);
        },
    );
}

#[derive(Clone, Copy, PartialEq)]
struct FractionalTrack;

impl DrawModifierNode for FractionalTrack {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        ctx.render_input
            .metadata_mut()
            .fragment_mut()
            .push_draw_command(super::command::ShapeCommand::FractionalRoundRect {
                color: Color::WHITE,
                extent: [19.5, 16.0],
                corner_radii: [8.0, 2.0, 2.0, 8.0],
            });
        content.draw(ctx.render_input);
    }
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn fractional_round_rect_scales_its_extent_and_preserves_asymmetric_corners() {
    for (scale, last_x, coverage) in [(1.0, 19, 191), (2.0, 39, 128)] {
        let mut view = UiTest::new()
            .viewport(64, 48)
            .rendered(crate::CompostComponents)
            .content(move || {
                boxed()
                    .alignment(Alignment::TopStart)
                    .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                    .children(move || {
                        scaled_box(scale).child(|| {
                            boxed().modifier(
                                Modifier::new()
                                    .size(Dp(20.0), Dp(16.0))
                                    .push_draw(FractionalTrack),
                            );
                        });
                    });
            });
        view.frames(2);
        let pixels = view.read_pixels();
        let at = |x, y| pixel(&pixels, 64, x, y)[0];
        let factor = scale as usize;
        assert_eq!(at(factor, 0), 0);
        assert_eq!(at(18 * factor, 2 * factor), 255);
        assert!(at(last_x, 8 * factor).abs_diff(coverage) <= 1);
        assert_eq!(at(last_x + 1, 8 * factor), 0);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct PaintPatch(State<Color>);

impl DrawModifierNode for PaintPatch {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        ctx.render_input
            .metadata_mut()
            .fragment_mut()
            .push_draw_command(super::command::ShapeCommand::Rect {
                color: self.0.get(),
                corner_radii: [8.0; 4],
                corner_g2: [2.0; 4],
            });
        content.draw(ctx.render_input);
    }
}

#[compost]
fn damage_fixture(probe: TestProbe<Option<DamageHandles>>) {
    let color = remember(|| Color::BLACK);
    let position = remember(|| [Dp(8.25), Dp(9.5)]);
    let visible = remember(|| true);
    let backdrop = remember(|| true);
    probe.set(Some(DamageHandles {
        color,
        position,
        visible,
        backdrop,
    }));
    boxed()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            if backdrop.get() {
                boxed().modifier(Modifier::new().fill_max_size().background(Color::WHITE));
            }
            if visible.get() {
                boxed().modifier(
                    Modifier::new()
                        .offset(position.get()[0], position.get()[1])
                        .size(Dp(32.0), Dp(24.0))
                        .clip_shape(Shape::rounded_rectangle(Dp(6.0)))
                        .push_draw(PaintPatch(color)),
                );
            }
            if backdrop.get() {
                for index in 0..20 {
                    boxed().modifier(
                        Modifier::new()
                            .offset(
                                Dp(64.0 + (index % 5) as f64 * 24.0),
                                Dp(8.0 + (index / 5) as f64 * 24.0),
                            )
                            .size(Dp(20.0), Dp(20.0))
                            .background(Color::BLACK.with_alpha(0.4)),
                    );
                }
            }
        });
}

#[derive(Clone, Copy, PartialEq)]
struct DamageHandles {
    color: State<Color>,
    position: State<[Dp; 2]>,
    visible: State<bool>,
    backdrop: State<bool>,
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn updating_and_moving_a_nested_blurred_layer_matches_a_full_render() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::updating_and_moving_a_nested_blurred_layer_matches_a_full_render",
        || {
            for samples in [1, 4] {
                let view = UiTest::new()
                    .viewport(176, 84)
                    .samples(samples)
                    .rendered(crate::CompostComponents);
                let ink = view.state(Color::RED);
                let x = view.state(16.0);
                let mut view =
                    view.content(|| {
                        boxed()
                            .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
                            .children(move || {
                                boxed()
                                    .modifier(Modifier::new().push_placement(
                                        crate::test_utils::PixelOffset(x.get(), 18.0),
                                    ))
                                    .children(move || {
                                        compost_ui::geometry::rotated_box(25.0)
                                            .modifier(
                                                Modifier::new().size(Dp(40.0), Dp(32.0)).alpha(0.7),
                                            )
                                            .child(move || {
                                                boxed()
                                                    .modifier(
                                                        Modifier::new()
                                                            .fill_max_size()
                                                            .blur_unbounded(Dp(4.0)),
                                                    )
                                                    .children(move || {
                                                        boxed().modifier(
                                                            Modifier::new()
                                                                .offset(Dp(3.0), Dp(6.0))
                                                                .size(Dp(18.0), Dp(8.0))
                                                                .push_draw(PaintPatch(ink)),
                                                        );
                                                    });
                                            });
                                    });
                                boxed().modifier(
                                    Modifier::new()
                                        .offset(Dp(110.0), Dp(15.0))
                                        .size(Dp(32.0), Dp(20.0))
                                        .blur_unbounded(Dp(3.0))
                                        .background(Color::BLACK),
                                );
                            });
                    });
                view.frames(2);
                let mut previous = view.read_pixels();
                for step in 0..3 {
                    view.run(|| match step {
                        0 => ink.set(Color::BLUE),
                        1 => x.set(60.5),
                        _ => x.set(16.0),
                    });
                    view.frames(1);
                    let retained = view.read_pixels();
                    assert_ne!(retained, previous, "step {step} must change pixels");
                    view.resize(176, 84);
                    view.frames(1);
                    let fresh = view.read_pixels();
                    assert_eq!(
                        retained.iter().zip(&fresh).filter(|(a, b)| a != b).count(),
                        0,
                        "partial and full images differ at step {step}, samples {samples}"
                    );
                    previous = retained;
                }
            }
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn editing_clipped_shapes_matches_a_fresh_render() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::editing_clipped_shapes_matches_a_fresh_render",
        || {
            for sample_count in [1, 4] {
                let probe = TestProbe::default();
                let observed = probe.clone();
                let mut renderer = UiTest::new()
                    .viewport(200, 128)
                    .samples(sample_count)
                    .rendered(crate::CompostComponents)
                    .content(move || damage_fixture(probe.clone()));
                renderer.frames(3);
                let handles = observed.get().unwrap();
                let mut previous = renderer.read_pixels();
                for ink in [Color::BLACK.with_alpha(0.25), Color::WHITE, Color::BLACK] {
                    handles.color.set(ink);
                    renderer.frames(1);
                    let partial = renderer.read_pixels();
                    assert_ne!(
                        partial, previous,
                        "changing the fill must change the pixels"
                    );
                    // Recreating the target discards retained pixels and forces a full draw.
                    renderer.resize(200, 128);
                    renderer.frames(1);
                    assert_eq!(
                        partial,
                        renderer.read_pixels(),
                        "fractional clips and translucent pixels match full rendering at MSAA{sample_count}"
                    );
                    previous = partial;
                }
                for position in [[Dp(35.5), Dp(40.25)], [Dp(-16.75), Dp(12.5)]] {
                    handles.position.set(position);
                    renderer.frames(1);
                    let moved = renderer.read_pixels();
                    renderer.resize(200, 128);
                    renderer.frames(1);
                    assert_eq!(
                        moved,
                        renderer.read_pixels(),
                        "moving a clipped patch clears its old pixels at MSAA{sample_count}"
                    );
                }
                handles.visible.set(false);
                renderer.frames(1);
                let removed = renderer.read_pixels();
                renderer.resize(200, 128);
                renderer.frames(1);
                assert_eq!(
                    removed,
                    renderer.read_pixels(),
                    "removing a patch restores the underlying scene at MSAA{sample_count}"
                );
                handles.backdrop.set(false);
                renderer.frames(1);
                assert!(
                    renderer.read_pixels().iter().all(|&channel| channel == 0),
                    "removing the last draws clears the retained target at MSAA{sample_count}"
                );
                renderer.resize(200, 128);
                renderer.frames(1);
                assert!(
                    renderer.read_pixels().iter().all(|&channel| channel == 0),
                    "a fresh empty target is transparent at MSAA{sample_count}"
                );
            }
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn outlined_material_capsules_keep_their_edge_coverage_while_idle() {
    use crate::md3::{
        surface::{SurfaceStyle, surface},
        theme::material_theme,
    };

    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::outlined_material_capsules_keep_their_edge_coverage_while_idle",
        || {
            let mut ui = UiTest::new()
                .viewport(144, 60)
                .scale_factor(1.5)
                .rendered(crate::CompostComponents)
                .content(|| {
                    material_theme().child(|| {
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .fill_max_size()
                                    .background(Color::from_srgba8(12, 15, 29, 255)),
                            )
                            .children(|| {
                                surface()
                                    .modifier(Modifier::new().fill_max_size())
                                    .shape(Shape::CAPSULE)
                                    .style(SurfaceStyle::FilledOutlined {
                                        fill_color: Color::TRANSPARENT,
                                        border_color: Color::from_srgba8(59, 63, 94, 255),
                                        border_width: Dp(1.0),
                                    })
                                    .on_click(|| {});
                            });
                    });
                });
            ui.frames(2);
            let pixels = ui.read_pixels();
            let pixel = |x: usize| &pixels[(32 * 144 + x) * 4..][..4];
            assert_eq!(pixel(0), [54, 58, 87, 255]);
            assert_eq!(pixel(1), [59, 63, 94, 255]);
            assert_eq!(pixel(2), [18, 20, 37, 255]);
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn vertical_mask_blends_fractional_alpha_over_an_opaque_background() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::vertical_mask_blends_fractional_alpha_over_an_opaque_background",
        || {
            let mut ui = UiTest::new()
                .viewport(12, 66)
                .scale_factor(1.5)
                .rendered(crate::CompostComponents)
                .content(|| {
                    boxed()
                        .modifier(
                            Modifier::new()
                                .fill_max_size()
                                .background(Color::from_srgba8(12, 15, 29, 255)),
                        )
                        .children(|| {
                            boxed().modifier(
                                Modifier::new()
                                    .fill_max_size()
                                    .vertical_alpha_mask(0.2, 0.9)
                                    .background(Color::from_srgba8(240, 168, 40, 255)),
                            );
                        });
                });
            ui.frames(2);
            let pixels = ui.read_pixels();
            let pixel = |y: usize| &pixels[(y * 12 + 6) * 4..][..4];
            assert_eq!(pixel(0), [21, 21, 30, 255]);
            assert_eq!(pixel(1), [38, 32, 31, 255]);
            assert_eq!(pixel(33), [240, 168, 40, 255]);
        },
    );
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn resized_scene_uses_logical_viewport_for_fractional_clips() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::resized_scene_uses_logical_viewport_for_fractional_clips",
        || {
            let create = |width, height, sample_count| {
                UiTest::new()
                    .viewport(width, height)
                    .samples(sample_count)
                    .rendered(crate::CompostComponents)
                    .content(|| {
                        damage_fixture(TestProbe::default());
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .offset(Dp(46.0), Dp(34.0))
                                    .size(Dp(32.0), Dp(16.0))
                                    .vertical_alpha_mask(0.1, 0.9)
                                    .clip_shape(Shape::Ellipse),
                            )
                            .children(|| {
                                boxed().modifier(
                                    Modifier::new().fill_max_size().background(Color::RED),
                                );
                            });
                    })
            };
            for sample_count in [1, 4] {
                let mut resized = create(200, 128, sample_count);
                resized.frames(2);
                for (width, height) in [
                    (256, 128),
                    (201, 133),
                    (251, 253),
                    (129, 135),
                    (385, 259),
                    (83, 61),
                ] {
                    resized.resize(width, height);
                    resized.frames(2);
                    let mut exact = create(width, height, sample_count);
                    exact.frames(2);
                    let expected = exact.read_pixels();
                    assert!(
                        expected
                            .chunks_exact(4)
                            .any(|pixel| pixel == [0, 0, 0, 255])
                    );
                    assert_eq!(
                        resized.read_pixels(),
                        expected,
                        "resizing to {width}x{height} must preserve exact pixels at MSAA{sample_count}"
                    );
                }
            }
        },
    );
}

#[compost]
fn batch_fixture(probe: Option<TestProbe<Option<State<bool>>>>) {
    let distinct = remember(|| false);
    if let Some(probe) = probe {
        probe.set(Some(distinct));
    }
    boxed()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            for index in 0..BATCH_COUNT {
                let color = if distinct.get() {
                    Color::from_rgb((20 + index % 15 * 10) as f32 / 255.0, 0.4, 0.6)
                } else {
                    Color::from_rgb(0.8, 0.4, 0.6)
                };
                boxed()
                    .modifier(
                        Modifier::new()
                            .offset(Dp(4.0 + index as f64 * 16.0), Dp(4.0))
                            .size(Dp(12.0), Dp(12.0))
                            .clip_to_bounds(),
                    )
                    .children(move || {
                        boxed().modifier(
                            Modifier::new()
                                .fill_max_size()
                                .background_with_shape(color, Shape::rounded_rectangle(Dp(2.0))),
                        );
                    });
            }
        });
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn many_clipped_shapes_keep_their_positions_and_colors() {
    crate::test_utils::run_isolated_test(
        "pipelines::shape::coverage_tests::many_clipped_shapes_keep_their_positions_and_colors",
        || {
            for sample_count in [1, 4] {
                let probe = TestProbe::<Option<State<bool>>>::default();
                let observed = probe.clone();
                let mut renderer = UiTest::new()
                    .viewport(VIEWPORT_WIDTH, 24)
                    .samples(sample_count)
                    .rendered(crate::CompostComponents)
                    .content(move || batch_fixture().probe(probe.clone()));
                renderer.frames(1);
                let uniform = renderer.read_pixels();
                let first = pixel(&uniform, VIEWPORT_WIDTH, 10, 10);
                assert_eq!(first[3], 255);
                for index in 0..BATCH_COUNT {
                    assert_eq!(
                        pixel(&uniform, VIEWPORT_WIDTH, 10 + index * 16, 10),
                        first,
                        "shape {index} must retain its position"
                    );
                }
                observed.get().unwrap().set(true);
                renderer.frames(2);
                let distinct = renderer.read_pixels();
                let mut previous_red = None;
                for index in 0..BATCH_COUNT {
                    let actual = pixel(&distinct, VIEWPORT_WIDTH, 10 + index * 16, 10);
                    assert_eq!(actual[3], 255);
                    if index % 15 != 0
                        && let Some(previous) = previous_red
                    {
                        assert!(
                            actual[0] > previous,
                            "shape colors must remain distinct and ordered"
                        );
                    }
                    assert_eq!(
                        actual,
                        pixel(&distinct, VIEWPORT_WIDTH, 10 + index % 15 * 16, 10),
                        "shape {index} must retain its color"
                    );
                    previous_red = Some(actual[0]);
                }
                renderer.frames(2);
                assert_eq!(renderer.read_pixels(), distinct);
            }
        },
    );
}

#[compost]
fn fixture() {
    boxed()
        .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
        .children(|| {
            boxed().modifier(
                Modifier::new()
                    .offset(Dp(16.0), Dp(16.0))
                    .size(Dp(32.0), Dp(24.0))
                    .border_with_shape(Dp(2.0), Color::BLACK, Shape::RECTANGLE),
            );
            boxed()
                .modifier(Modifier::new().offset(Dp(48.0), Dp::ZERO))
                .children(|| {
                    scaled_box(0.625).child(|| {
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .offset(Dp(26.0), Dp(26.0))
                                    .size(Dp(32.0), Dp(32.0))
                                    .clip_shape(Shape::RECTANGLE),
                            )
                            .children(|| {
                                boxed().modifier(
                                    Modifier::new()
                                        .required_size(Dp(48.0), Dp(32.0))
                                        .border_with_shape(Dp(3.2), Color::BLACK, Shape::RECTANGLE),
                                );
                            });
                    });
                });
            boxed()
                .modifier(Modifier::new().offset(Dp(64.0), Dp(48.0)))
                .children(|| {
                    scaled_box(0.625).child(|| {
                        boxed().modifier(
                            Modifier::new().size(Dp(48.0), Dp(32.0)).border_with_shape(
                                Dp(2.0),
                                Color::BLACK,
                                Shape::RECTANGLE,
                            ),
                        );
                    });
                });
        });
}

fn pixel(pixels: &[u8], width: u32, x: usize, y: usize) -> [u8; 4] {
    pixels[(y * width as usize + x) * 4..][..4]
        .try_into()
        .unwrap()
}

fn assert_black(pixels: &[u8], width: u32, x: usize, y: usize, samples: u32) {
    let actual = pixel(pixels, width, x, y);
    assert!(
        actual[..3].iter().all(|channel| *channel <= 1) && actual[3] == 255,
        "fully covered black border pixel ({x},{y}) must stay opaque at MSAA{samples}: {actual:?}"
    );
}

fn assert_white(pixels: &[u8], width: u32, x: usize, y: usize, samples: u32) {
    let actual = pixel(pixels, width, x, y);
    assert!(
        actual[..3].iter().all(|channel| *channel >= 254) && actual[3] == 255,
        "uncovered white pixel ({x},{y}) must stay white at MSAA{samples}: {actual:?}"
    );
}

#[test]
#[ignore = "requires a native GPU adapter supporting one and four samples"]
fn a_line_between_pixels_keeps_its_share_of_each_pixel() {
    let corner = compost_foundation::shape_def::RoundedCorner::manual(Dp(2.0), 2.0);
    for samples in [1, 4] {
        let mut view = UiTest::new()
            .viewport(32, 32)
            .samples(samples)
            .rendered(crate::CompostComponents)
            .content(move || {
                boxed()
                    .alignment(Alignment::TopStart)
                    .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                    .children(move || {
                        scaled_box(0.625).child(move || {
                            boxed().modifier(
                                Modifier::new()
                                    .offset(Dp(16.0), Dp(16.0))
                                    .size(Dp(24.0), Dp(24.0))
                                    .outline(
                                        crate::modifier::Outline {
                                            color: Color::WHITE,
                                            width: Dp(1.0),
                                            gap: Dp::ZERO,
                                            behind: false,
                                            keep_corners: false,
                                        },
                                        Shape::RoundedRectangle {
                                            top_left: corner,
                                            top_right: corner,
                                            bottom_right: corner,
                                            bottom_left: corner,
                                        },
                                    ),
                            );
                        });
                    });
            });
        view.frames(2);
        let pixels = view.read_pixels();
        let line = pixel(&pixels, 32, 9, 16)[0];
        assert!(
            line.abs_diff(159) <= 1,
            "0.625 of the pixel is covered at MSAA{samples}: {line}"
        );
        assert_eq!(pixel(&pixels, 32, 8, 16)[0], 0);
        assert_eq!(pixel(&pixels, 32, 10, 16)[0], 0);
    }
}

#[test]
#[ignore = "requires a native GPU adapter supporting one and four samples"]
fn native_borders_keep_fully_covered_pixels_opaque_at_integer_and_fractional_clipped_geometry() {
    for sample_count in [1, 4] {
        let mut renderer = UiTest::new()
            .viewport(112, 88)
            .samples(sample_count)
            .rendered(crate::CompostComponents)
            .content(fixture);
        renderer.frames(8);
        let pixels = renderer.read_pixels();
        for x in [24, 32, 40] {
            assert_black(&pixels, 112, x, 16, sample_count);
            assert_black(&pixels, 112, x, 17, sample_count);
            assert_white(&pixels, 112, x, 18, sample_count);
            assert_white(&pixels, 112, x, 15, sample_count);
        }
        for y in [24, 28, 32] {
            assert_black(&pixels, 112, 16, y, sample_count);
            assert_black(&pixels, 112, 17, y, sample_count);
            assert_white(&pixels, 112, 18, y, sample_count);
        }
        // The transformed border covers [16.25,18.25) vertically, so row 17 is
        // wholly inside.
        for x in [72, 76, 80] {
            assert_black(&pixels, 112, x, 17, sample_count);
            assert_white(&pixels, 112, x, 20, sample_count);
        }
        assert_white(&pixels, 112, 87, 17, sample_count);
        // A native 2dp border becomes 1.25 physical pixels; its first pixel
        // remains wholly covered.
        for x in [72, 76, 80] {
            assert_black(&pixels, 112, x, 48, sample_count);
            assert_white(&pixels, 112, x, 50, sample_count);
        }
        assert_white(&pixels, 112, 72, 47, sample_count);
    }
}
