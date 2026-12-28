use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{Color, Dp, Modifier, State, compost, testing::UiTest};

use crate::{boxed::boxed, modifier::ModifierExt as _};

#[compost]
fn fixture(radius: State<Dp>, clipped: bool) {
    boxed()
        .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
        .children(move || {
            let frame = if clipped {
                Modifier::new().size(Dp(52.0), Dp(56.0)).clip_to_bounds()
            } else {
                Modifier::new().fill_max_size()
            };
            boxed().modifier(frame).children(move || {
                boxed()
                    .modifier(
                        Modifier::new()
                            .offset(Dp(30.0), Dp(22.0))
                            .size(Dp(20.0), Dp(20.0))
                            .blur_unbounded(radius.get()),
                    )
                    .children(|| {
                        boxed().modifier(Modifier::new().fill_max_size().background(Color::RED));
                        boxed().modifier(Modifier::new().fill_max_size().background(Color::BLUE));
                    });
            });
        });
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn isolated_blur_spreads_the_composited_subtree_without_sampling_the_backdrop() {
    let pixel = |pixels: &[u8], x: usize, y: usize| {
        let start = (y * 80 + x) * 4;
        [
            pixels[start],
            pixels[start + 1],
            pixels[start + 2],
            pixels[start + 3],
        ]
    };
    for clipped in [false, true] {
        let session = UiTest::new()
            .viewport(80, 68)
            .rendered(crate::CompostComponents);
        let radius = session.state(Dp(8.0));
        let mut session = session.content(|| fixture(radius, clipped));
        session.frame();
        let pixels = session.read_pixels();
        let center = pixel(&pixels, 40, 32);
        assert!(center[2] > 170, "blue impulse center {center:?}");
        let edge = pixel(&pixels, 26, 32);
        assert!(edge[2] > 20, "blur extends past the source bounds {edge:?}");
        assert_eq!(edge[0], 0, "red was covered before blurring");
        assert_eq!(edge[3], 255, "blur composited over the opaque backdrop");
        assert_eq!(pixel(&pixels, 5, 32), [0, 0, 0, 255]);

        let at_clip = pixel(&pixels, 55, 32);
        if clipped {
            assert_eq!(at_clip, [0, 0, 0, 255]);
        } else {
            assert!(at_clip[2] > 10, "right halo {at_clip:?}");
        }
    }
}

#[compost]
fn layered_content(position: State<Dp>, color: State<Color>, radius: State<Dp>) {
    boxed()
        .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
        .children(move || {
            boxed().modifier(
                Modifier::new()
                    .offset(position.get(), Dp(10.0))
                    .size(Dp(8.0), Dp(8.0))
                    .background(color.get()),
            );
            boxed().modifier(
                Modifier::new()
                    .offset(Dp(54.0), Dp(10.0))
                    .size(Dp(12.0), Dp(12.0))
                    .blur_unbounded(radius.get())
                    .background(Color::BLUE),
            );
        });
}

#[test]
#[ignore = "requires a native GPU adapter"]
fn changes_outside_and_under_a_blurred_layer_match_fresh_frames() {
    fn setup(
        x: Dp,
        tint: Color,
        blur: Dp,
    ) -> (UiTest<'static>, State<Dp>, State<Color>, State<Dp>) {
        let session = UiTest::new()
            .viewport(96, 42)
            .rendered(crate::CompostComponents);
        let position = session.state(x);
        let color = session.state(tint);
        let radius = session.state(blur);
        (
            session.content(move || layered_content(position, color, radius)),
            position,
            color,
            radius,
        )
    }

    let (mut retained, position, color, radius) = setup(Dp(4.0), Color::RED, Dp(4.0));
    retained.frame();
    let initial = retained.read_pixels();
    for (x, tint, blur) in [
        (4.0, Color::GREEN, 4.0),
        (50.0, Color::RED, 4.0),
        (50.0, Color::RED, 8.0),
    ] {
        retained.run(|| {
            position.set_if_changed(Dp(x));
            color.set_if_changed(tint);
            radius.set_if_changed(Dp(blur));
        });
        retained.frame();
        let (mut fresh, ..) = setup(Dp(x), tint, Dp(blur));
        fresh.frame();
        let actual = retained.read_pixels();
        assert_ne!(actual.as_slice(), initial.as_slice());
        assert_eq!(actual.as_slice(), fresh.read_pixels().as_slice());
    }
}
