use std::rc::Rc;

use compost_ui::{Color, DrawModifierContent, DrawModifierContext, DrawModifierNode};

use crate::pipelines::shape::command::ShapeCommand;

/// Paint for a background.
#[derive(Clone, PartialEq)]
pub struct Brush(Paint);

#[derive(Clone, PartialEq)]
enum Paint {
    Solid(Color),
    Linear {
        start: [f32; 2],
        end: [f32; 2],
        stops: Rc<[(f32, Color)]>,
    },
}

impl From<Color> for Brush {
    fn from(color: Color) -> Self {
        Self(Paint::Solid(color))
    }
}

impl Brush {
    /// Creates a clamped gradient in local pixel coordinates. Repeated stop
    /// positions produce hard color transitions. Positive infinity at an
    /// endpoint denotes the corresponding edge of the drawing bounds.
    pub fn linear_gradient(
        start: [f32; 2],
        end: [f32; 2],
        stops: impl IntoIterator<Item = (f32, Color)>,
    ) -> Self {
        let mut stops: Vec<_> = stops.into_iter().collect();
        assert!(stops.len() >= 2, "a gradient needs at least two colors");
        let mut previous = 0.0;
        for (at, _) in &mut stops {
            assert!(at.is_finite(), "gradient stops must be finite");
            *at = at.clamp(previous, 1.0);
            previous = *at;
        }
        Self(Paint::Linear {
            start,
            end,
            stops: stops.into(),
        })
    }

    pub(super) fn solid(&self) -> Option<Color> {
        match self.0 {
            Paint::Solid(color) => Some(color),
            _ => None,
        }
    }
}

impl DrawModifierNode for Brush {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        if let Paint::Linear { start, end, stops } = &self.0 {
            let mut metadata = ctx.render_input.metadata_mut();
            let size = metadata.computed_data().expect("measured gradient");
            let dimensions = [size.width.to_f32(), size.height.to_f32()];
            let resolve = |point: [f32; 2]| -> [f32; 2] {
                std::array::from_fn(|i| {
                    if point[i] == f32::INFINITY {
                        dimensions[i]
                    } else {
                        point[i]
                    }
                })
            };
            let [x, y] = resolve(*start);
            let [ex, ey] = resolve(*end);
            let dx = ex - x;
            let dy = ey - y;
            let length_squared = dx * dx + dy * dy;
            let fragment = metadata.fragment_mut();
            let last = stops[stops.len() - 1];
            if length_squared > 0.0 && length_squared.is_finite() {
                let projection = [
                    dx * dimensions[0] / length_squared,
                    dy * dimensions[1] / length_squared,
                    -(x * dx + y * dy) / length_squared,
                ];
                let min = projection[2] + projection[0].min(0.0) + projection[1].min(0.0);
                let max = projection[2] + projection[0].max(0.0) + projection[1].max(0.0);
                let mut emit = |(lo, a): (f32, Color), (hi, b): (f32, Color)| {
                    if lo < hi && hi > min && lo <= max && (a.a > 0.0 || b.a > 0.0) {
                        fragment.push_draw_command(ShapeCommand::GradientBand {
                            projection,
                            interval: [lo, hi],
                            colors: [a, b],
                        });
                    }
                };
                emit((f32::MIN, stops[0].1), stops[0]);
                for pair in stops.windows(2) {
                    emit(pair[0], pair[1]);
                }
                emit(last, (f32::MAX, last.1));
            } else {
                fragment.push_draw_command(super::visual::shape_background_command(
                    last.1,
                    crate::shape_def::Shape::RECTANGLE,
                    size.into(),
                ));
            }
        }
        content.draw(ctx.render_input);
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Color, Dp, Modifier, testing::UiTest};

    use crate::{CompostComponents, column::column, modifier::ModifierExt as _, spacer::spacer};

    use super::Brush;

    #[test]
    #[ignore = "Requires a native GPU adapter for gradient compositing"]
    fn a_gradient_paints_its_node_and_no_pixel_beside_it() {
        for samples in [1, 4] {
            let mut view = UiTest::new()
                .viewport(32, 32)
                .samples(samples)
                .rendered(CompostComponents)
                .content(|| {
                    let steps = Brush::linear_gradient(
                        [0.0, 0.0],
                        [0.0, 10.0],
                        [
                            (0.0, Color::WHITE),
                            (0.5, Color::WHITE),
                            (0.5, Color::RED),
                            (1.0, Color::RED),
                        ],
                    );
                    column()
                        .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                        .children(move || {
                            spacer().modifier(
                                Modifier::new()
                                    .offset(Dp(8.0), Dp(8.0))
                                    .size(Dp(12.0), Dp(10.0))
                                    .background(steps.clone()),
                            );
                        });
                });
            view.frames(2);
            let pixels = view.read_pixels();
            for (index, pixel) in pixels.chunks_exact(4).enumerate() {
                let (x, y) = (index % 32, index / 32);
                let inside = (8..20).contains(&x) && (8..18).contains(&y);
                assert_eq!(
                    pixel[0],
                    if inside { 255 } else { 0 },
                    "{x},{y} at {samples} samples"
                );
            }
        }
    }

    #[test]
    #[ignore = "Requires a native GPU adapter for gradient compositing"]
    fn gradient_stops_preserve_steps_and_interpolate_premultiplied_color() {
        let hue = Color::from_srgba8(204, 204, 102, 255);
        let mut view = UiTest::new()
            .viewport(128, 32)
            .rendered(CompostComponents)
            .content(move || {
                column()
                    .modifier(
                        Modifier::new()
                            .fill_max_size()
                            .background(Color::from_srgba8(17, 17, 17, 255)),
                    )
                    .children(move || {
                        let area = Modifier::new().size(Dp(128.0), Dp(16.0));
                        spacer().modifier(area.clone().background(Brush::linear_gradient(
                            [0.0, 0.0],
                            [100.0, 0.0],
                            [
                                (0.0, hue.with_alpha(0.09)),
                                (0.2, hue.with_alpha(0.09)),
                                (0.2, hue.with_alpha(0.06)),
                                (0.4, hue.with_alpha(0.06)),
                                (0.4, hue.with_alpha(0.02)),
                                (0.6, hue.with_alpha(0.02)),
                                (0.6, Color::TRANSPARENT),
                                (1.0, Color::TRANSPARENT),
                            ],
                        )));
                        spacer().modifier(area.background(Brush::linear_gradient(
                            [0.5, 0.0],
                            [100.5, 0.0],
                            [
                                (0.0, Color::RED.with_alpha(0.1)),
                                (1.0, Color::from_srgba8(0, 255, 0, 255)),
                            ],
                        )));
                    });
            });
        view.frames(2);
        let pixels = view.read_pixels();
        let rgb = |x, y| &pixels[(y * 128 + x) * 4..(y * 128 + x) * 4 + 3];
        assert_eq!(rgb(19_usize, 2_usize), [33, 33, 24]);
        assert_eq!(rgb(20, 2), [28, 28, 22]);
        assert_eq!(rgb(40, 2), [21, 21, 19]);
        assert_eq!(rgb(60, 2), [17, 17, 17]);
        assert_eq!(rgb(50, 20), [21, 135, 8]);
        assert_eq!(rgb(127, 20), [0, 255, 0]);
    }
}
