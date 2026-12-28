use compost_foundation::modifier::{ModifierExt as _, Padding};
use compost_ui::{
    Color, ComputedData, Constraint, Dp, DrawModifierContent, DrawModifierContext,
    DrawModifierNode, LayoutModifier, LayoutModifierChild, LayoutModifierInput, LayoutPolicy,
    LayoutResult, MeasurementError, Modifier, PxPosition, State, compost,
    layout::{MeasureScope, PlacementResult, PlacementScope},
    modifier::ModifierCapabilityExt as _,
    remember,
    testing::{TestProbe, UiTest},
};

use crate::{
    boxed::boxed,
    md3::{
        text::{TextShadow, TextSpan, TextSpanStyle, text},
        theme::material_theme,
    },
    modifier::ModifierExt as _,
    pipelines::shape::command::ShapeCommand,
};

#[derive(Clone, Copy, Default, PartialEq)]
struct FixtureHandles {
    direct: Option<State<bool>>,
    inset: Option<State<Dp>>,
    ink: Option<State<Color>>,
    shift: Option<State<Dp>>,
    placed: Option<State<bool>>,
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn light_and_dark_ink_preserve_distinct_edge_coverage_on_srgb_surfaces() {
    let mut ui = UiTest::new()
        .viewport(160, 80)
        .rendered(crate::CompostComponents)
        .content(|| {
            material_theme().child(|| {
                crate::column::column().children(|| {
                    for (ink, background) in
                        [(Color::WHITE, Color::BLACK), (Color::BLACK, Color::WHITE)]
                    {
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .size(Dp(160.0), Dp(40.0))
                                    .background(background),
                            )
                            .children(move || {
                                text("Tournament").color(ink);
                            });
                    }
                });
            });
        });
    ui.frames(1);
    let pixels = ui.read_pixels();
    let (light, dark) = pixels.split_at(160 * 40 * 4);
    let light_ink: u32 = light.chunks_exact(4).map(|p| u32::from(p[0])).sum();
    let dark_ink: u32 = dark.chunks_exact(4).map(|p| u32::from(255 - p[0])).sum();
    assert!(dark_ink > 0 && light_ink > dark_ink);
}

#[compost]
fn padded_text_fixture(probe: TestProbe<FixtureHandles>) {
    let direct = remember(|| false);
    let inset = remember(|| Dp(12.0));
    let ink = remember(|| Color::BLACK);
    probe.set(FixtureHandles {
        direct: Some(direct),
        inset: Some(inset),
        ink: Some(ink),
        ..Default::default()
    });
    material_theme().child(move || {
        boxed()
            .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
            .children(move || {
                let outer = Modifier::new()
                    .background(Color::new(1.0, 0.0, 0.0, 1.0))
                    .border(Dp(2.0), Color::new(0.0, 0.6, 0.0, 1.0))
                    .padding(Padding {
                        left: inset.get(),
                        top: Dp(8.0),
                        right: Dp(16.0),
                        bottom: Dp(10.0),
                    });
                let inner = Modifier::new()
                    .background(Color::new(0.0, 0.0, 1.0, 1.0))
                    .padding(Padding {
                        left: Dp(5.0),
                        top: Dp(6.0),
                        right: Dp(7.0),
                        bottom: Dp(4.0),
                    });
                if direct.get() {
                    text("Padded label")
                        .modifier(outer.then(inner))
                        .color(ink.get());
                } else {
                    boxed().modifier(outer).children(move || {
                        boxed().modifier(inner.clone()).children(move || {
                            text("Padded label").color(ink.get());
                        });
                    });
                }
            });
    });
}

fn check_padded_drawing() {
    let probe = TestProbe::default();
    let observed = probe.clone();
    let mut renderer = UiTest::new()
        .viewport(480, 240)
        .scale_factor(1.5)
        .rendered(crate::CompostComponents)
        .content(move || padded_text_fixture(probe.clone()));
    renderer.frames(4);
    let reference = renderer.read_pixels();
    let direct = observed.get().direct.expect("direct state");
    direct.set(true);
    renderer.frames(4);
    let actual = renderer.read_pixels();
    assert!(
        reference == actual,
        "layout and draw modifier order must match equivalent nested containers"
    );
    renderer.frames(5);
    assert!(actual == renderer.read_pixels());

    observed.get().inset.expect("padding state").set(Dp(25.0));
    observed.get().ink.expect("ink state").set(Color::WHITE);
    renderer.frames(4);
    let changed = renderer.read_pixels();
    direct.set(false);
    renderer.frames(4);
    assert!(changed == renderer.read_pixels());
    observed.get().inset.expect("padding state").set(Dp(12.0));
    observed.get().ink.expect("ink state").set(Color::BLACK);
    renderer.frames(4);
    assert!(reference == renderer.read_pixels());
    direct.set(true);
    renderer.frames(4);
    assert!(reference == renderer.read_pixels());
    for width in [120, 1, 480] {
        renderer.resize(width, 240);
        renderer.frames(4);
        let direct_pixels = renderer.read_pixels();
        direct.set(false);
        renderer.frames(4);
        assert!(
            direct_pixels == renderer.read_pixels(),
            "drawing layers must recover at viewport width {width}"
        );
        direct.set(true);
        renderer.frames(4);
    }
    assert!(reference == renderer.read_pixels());
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn padded_text_and_ordered_backgrounds_match_nested_containers() {
    crate::test_utils::run_isolated_test(
        "md3::text::drawing_tests::padded_text_and_ordered_backgrounds_match_nested_containers",
        check_padded_drawing,
    );
}

#[derive(Clone, Copy, PartialEq)]
struct ShiftContents {
    offset: Dp,
    placed: bool,
}

impl LayoutModifier for ShiftContents {
    fn measure(
        &self,
        _input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        child.measure(&Constraint::exact(Dp(40.0).into(), Dp(24.0).into()))?;
        if self.placed {
            child.place(PxPosition::new(self.offset.into(), Dp(8.0).into()));
        }
        Ok(LayoutResult::new(ComputedData {
            width: Dp(100.0).into(),
            height: Dp(80.0).into(),
        }))
    }

    fn measure_eq(&self, _other: &Self) -> bool {
        true
    }
}

#[derive(Clone, Copy, PartialEq)]
struct SolidLeaf;

impl LayoutPolicy for SolidLeaf {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        Ok(LayoutResult::new(ComputedData::min_from_constraint(
            scope.parent_constraint().as_ref(),
        )))
    }

    fn place(
        &self,
        _scope: &PlacementScope<'_>,
        _inner: &PlacementResult,
    ) -> Option<PlacementResult> {
        Some(PlacementResult::new())
    }
}

impl DrawModifierNode for SolidLeaf {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, _content: &mut dyn DrawModifierContent) {
        ctx.render_input
            .metadata_mut()
            .fragment_mut()
            .push_draw_command(ShapeCommand::Rect {
                color: Color::new(1.0, 0.0, 0.0, 1.0),
                corner_radii: [0.0; 4],
                corner_g2: [2.0; 4],
            });
    }
}

#[compost]
fn placement_fixture(probe: TestProbe<FixtureHandles>) {
    let shift = remember(|| Dp::ZERO);
    let placed = remember(|| true);
    probe.set(FixtureHandles {
        shift: Some(shift),
        placed: Some(placed),
        ..Default::default()
    });
    boxed()
        .modifier(Modifier::new().fill_max_size().background(Color::WHITE))
        .children(move || {
            compost_ui::layout::layout(SolidLeaf)
                .modifier(Modifier::new().push_layout(ShiftContents {
                    offset: shift.get(),
                    placed: placed.get(),
                }))
                .draw(SolidLeaf);
        });
}

fn check_placement_only_drawing() {
    let probe = TestProbe::default();
    let observed = probe.clone();
    let mut renderer = UiTest::new()
        .viewport(240, 180)
        .scale_factor(1.5)
        .rendered(crate::CompostComponents)
        .content(move || placement_fixture(probe.clone()));
    renderer.frames(1);
    renderer.frames(3);
    let original = renderer.read_pixels();
    let pixel = |pixels: &[u8], x: usize, y: usize| pixels[(y * 240 + x) * 4..][..3].to_vec();
    assert_eq!(pixel(&original, 2, 14), [255, 0, 0]);
    assert_eq!(pixel(&original, 62, 14), [255, 255, 255]);
    observed.get().shift.expect("offset state").set(Dp(12.0));
    renderer.frames(4);
    let shifted = renderer.read_pixels();
    assert_eq!(pixel(&shifted, 2, 14), [255, 255, 255]);
    assert_eq!(pixel(&shifted, 20, 14), [255, 0, 0]);
    assert_eq!(pixel(&shifted, 80, 14), [255, 255, 255]);
    observed.get().placed.expect("placement state").set(false);
    renderer.frames(4);
    let hidden = renderer.read_pixels();
    assert_eq!(pixel(&hidden, 20, 14), [255, 255, 255]);
    observed.get().placed.expect("placement state").set(true);
    observed.get().shift.expect("offset state").set(Dp::ZERO);
    renderer.frames(4);
    assert!(original == renderer.read_pixels());
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn placement_only_content_moves_and_hides() {
    crate::test_utils::run_isolated_test(
        "md3::text::drawing_tests::placement_only_content_moves_and_hides",
        check_placement_only_drawing,
    );
}

#[derive(Clone, PartialEq)]
struct StateInkDraw {
    ink: State<Color>,
}

impl DrawModifierNode for StateInkDraw {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, _content: &mut dyn DrawModifierContent) {
        ctx.render_input
            .metadata_mut()
            .fragment_mut()
            .push_draw_command(ShapeCommand::Rect {
                color: self.ink.get(),
                corner_radii: [0.0; 4],
                corner_g2: [2.0; 4],
            });
    }
}

#[compost]
fn paint_state_fixture(probe: TestProbe<FixtureHandles>) {
    let ink = remember(|| Color::new(1.0, 0.0, 0.0, 1.0));
    probe.set(FixtureHandles {
        ink: Some(ink),
        ..Default::default()
    });
    compost_ui::layout::layout(SolidLeaf)
        .modifier(Modifier::new().fill_max_size())
        .draw(StateInkDraw { ink });
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn paint_state_updates_pixels() {
    crate::test_utils::run_isolated_test(
        "md3::text::drawing_tests::paint_state_updates_pixels",
        || {
            let probe = TestProbe::default();
            let observed = probe.clone();
            let mut renderer = UiTest::new()
                .viewport(64, 48)
                .rendered(crate::CompostComponents)
                .content(move || paint_state_fixture(probe.clone()));
            renderer.frames(1);
            let reference = renderer.read_pixels();
            let pixel = (12 * 64 + 16) * 4;
            assert_eq!(&reference[pixel..pixel + 4], &[255, 0, 0, 255]);
            renderer.frames(3);
            assert!(reference == renderer.read_pixels());
            observed
                .get()
                .ink
                .expect("ink state")
                .set(Color::new(0.0, 0.0, 1.0, 1.0));
            renderer.frames(1);
            let changed = renderer.read_pixels();
            assert_eq!(&changed[pixel..pixel + 4], &[0, 0, 255, 255]);
            renderer.frames(3);
            assert!(changed == renderer.read_pixels());
        },
    );
}

#[test]
#[ignore = "Requires a native GPU adapter for text rendering"]
fn a_letter_is_drawn_whole_where_it_has_less_room_than_it_needs() {
    let ink = |word: &'static str, one_line: bool, room: f64| {
        let mut view = UiTest::new()
            .viewport(48, 48)
            .rendered(crate::CompostComponents)
            .content(move || {
                boxed()
                    .modifier(Modifier::new().width(Dp(room)).height(Dp(40.0)))
                    .children(move || {
                        text(word)
                            .size(Dp(13.0))
                            .color(Color::WHITE)
                            .single_line(one_line);
                    });
            });
        view.frames(2);
        view.read_pixels()
    };
    let whole = ink("S", false, 40.0);
    assert!(whole.iter().any(|byte| *byte > 200));
    for one_line in [false, true] {
        for room in [3.0, 0.0] {
            assert!(ink("S", one_line, room) == whole, "a letter in {room} dp");
        }
    }
    assert!(ink("Search", true, 0.0) == ink("", true, 0.0));
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn a_line_through_the_text_crosses_its_gaps_and_ends_with_it() {
    let mut ui = UiTest::new()
        .viewport(160, 80)
        .rendered(crate::CompostComponents)
        .content(|| {
            material_theme().child(|| {
                boxed()
                    .modifier(
                        Modifier::new()
                            .size(Dp(160.0), Dp(80.0))
                            .background(Color::BLACK),
                    )
                    .children(|| {
                        crate::column::column().children(|| {
                            for struck in [false, true] {
                                text("l l l l")
                                    .modifier(Modifier::new().height(Dp(40.0)))
                                    .color(Color::WHITE)
                                    .size(Dp(24.0))
                                    .strikethrough(struck);
                            }
                        });
                    });
            });
        });
    ui.frames(1);
    let pixels = ui.read_pixels();
    // How many pixels in a row are lit, in the fullest of the rows.
    let fullest = |half: &[u8]| {
        half.chunks_exact(160 * 4)
            .map(|row| row.chunks_exact(4).filter(|pixel| pixel[0] > 60).count())
            .max()
            .unwrap()
    };
    let (plain, struck) = pixels.split_at(160 * 40 * 4);
    assert!(fullest(plain) < 20);
    assert!((30..140).contains(&fullest(struck)));
}

/// A shadow has one colour, whatever the colours of the text above it.
#[test]
#[ignore = "requires a native GPU adapter"]
fn a_shadow_keeps_its_colour_under_a_coloured_span() {
    let mut ui = UiTest::new()
        .viewport(120, 40)
        .rendered(crate::CompostComponents)
        .content(|| {
            material_theme().child(|| {
                let white = TextSpanStyle {
                    color: Some(Color::WHITE),
                    ..TextSpanStyle::default()
                };
                text("XXXX")
                    .modifier(
                        Modifier::new()
                            .size(Dp(120.0), Dp(40.0))
                            .background(Color::BLACK),
                    )
                    .spans(vec![TextSpan::new(0..4, white)])
                    .color(Color::BLACK)
                    .size(Dp(24.0))
                    .shadow(TextShadow {
                        color: Color::RED,
                        offset: PxPosition::from_f32_xy(64.0, 0.0),
                        blur_sigma: 0.0,
                    });
            });
        });
    ui.frames(1);
    let pixels = ui.read_pixels();
    let brightest = |channel: usize| {
        (pixels.chunks_exact(120 * 4))
            .flat_map(|row| row[70 * 4..].chunks_exact(4))
            .map(|pixel| pixel[channel])
            .max()
            .unwrap()
    };
    assert!(brightest(0) > 200);
    assert!(brightest(1) < 100);
}
