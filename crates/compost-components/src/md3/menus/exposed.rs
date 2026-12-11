use std::time::Duration;

use compost_ui::{
    AxisConstraint, ComputedData, Constraint, Dp, DrawModifierContent, DrawModifierContext,
    DrawModifierNode, FloatRect, LayoutCoordinates, LayoutPolicy, LayoutResult, LocalToWindow,
    MeasurementError, PlacementModifierNode, Px, PxPosition, PxRect, PxSize, State,
    layout::MeasureScope, render::AlphaMask, with_frame_time,
};

use crate::animation::{
    material_motion::{Scalar, Spec, TweenEasing},
    run_frames,
};

const VERTICAL_MARGIN: Dp = Dp(48.0);
const CLOSED_SCALE: f64 = 0.8;

pub(super) struct MenuMotion {
    opacity: Scalar,
    scale: Scalar,
}

impl MenuMotion {
    pub(super) fn closed() -> Self {
        Self {
            opacity: Scalar::new(0.0),
            scale: Scalar::new(CLOSED_SCALE),
        }
    }

    fn is_animating(&self) -> bool {
        self.opacity.is_animating() || self.scale.is_animating()
    }
}

pub(super) async fn animate_menu(motion: State<MenuMotion>, open: bool) {
    let alpha = if open { 1.0 } else { 0.0 };
    let scale = if open { 1.0 } else { CLOSED_SCALE };
    if motion.with(|motion| {
        motion.opacity.value == alpha && motion.scale.value == scale && !motion.is_animating()
    }) {
        return;
    }
    let now = with_frame_time(|now| now).await;
    motion.with_mut(|motion| {
        motion.opacity.retarget(
            alpha,
            Spec::Tween {
                delay: Duration::ZERO,
                duration: Duration::from_millis(if open { 30 } else { 75 }),
                easing: TweenEasing::FastOutSlowIn,
            },
            now,
        );
        motion.scale.retarget(
            scale,
            Spec::Tween {
                delay: Duration::from_millis(if open { 0 } else { 74 }),
                duration: Duration::from_millis(if open { 120 } else { 1 }),
                easing: if open {
                    TweenEasing::LinearOutSlowIn
                } else {
                    TweenEasing::FastOutSlowIn
                },
            },
            now,
        );
    });
    run_frames(motion, |motion, time| {
        motion.opacity.advance(time);
        motion.scale.advance(time);
        motion.is_animating()
    })
    .await;
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct MenuScale {
    pub motion: State<MenuMotion>,
    pub anchor_bounds: PxRect,
}

impl PlacementModifierNode for MenuScale {
    fn transform_position(&self, position: PxPosition) -> PxPosition {
        position
    }

    fn transform_layer(&self, size: PxSize, origin: PxPosition) -> LocalToWindow {
        let scale = self.motion.with(|motion| motion.scale.value as f32);
        let menu = FloatRect::from_position_size(origin, size).rounded();
        let pivot = transform_origin(self.anchor_bounds, menu);
        LocalToWindow::scale_around(scale, pivot).expect("positive menu scale")
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct MenuOpacity(pub State<MenuMotion>);

impl DrawModifierNode for MenuOpacity {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let opacity = self
            .0
            .with(|motion| motion.opacity.value as f32)
            .clamp(0.0, 1.0);
        if opacity == 1.0 {
            content.draw(ctx.render_input);
        } else {
            ctx.render_input
                .draw_layer(AlphaMask::Uniform(opacity), content);
        }
    }
}

fn transform_origin(anchor: PxRect, menu: PxRect) -> PxPosition {
    fn offset(anchor_start: Px, anchor_size: Px, menu_start: Px, menu_size: Px) -> f32 {
        let anchor_end = anchor_start + anchor_size;
        let menu_end = menu_start + menu_size;
        if menu_start >= anchor_end || menu_size == Px::ZERO {
            0.0
        } else if menu_end <= anchor_start {
            menu_size.to_f32()
        } else {
            let shared_low = anchor_start.max(menu_start);
            let shared_high = anchor_end.min(menu_end);
            let center = (i64::from(shared_low.0) + i64::from(shared_high.0)) / 2;
            (center - i64::from(menu_start.0)) as f32
        }
    }
    PxPosition::from_f32_xy(
        offset(anchor.x, anchor.width, menu.x, menu.width),
        offset(anchor.y, anchor.height, menu.y, menu.height),
    )
}
#[derive(Clone, Copy, PartialEq)]
pub(super) struct MenuLayout {
    pub anchor: Option<State<LayoutCoordinates>>,
}

impl LayoutPolicy for MenuLayout {
    fn measure(&self, scope: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let parent = *scope.parent_constraint().as_ref();
        let child = scope.children()[0];
        let anchor = self.anchor.map(|anchor| anchor.get());
        let width = if let Some(anchor) = anchor {
            parent.width.clamp(anchor.local_size.width)
        } else {
            let natural = child.probe_intrinsic(
                scope,
                &Constraint::new(AxisConstraint::new(Px::ZERO, None), parent.height),
            )?;
            let width = super::default_menu_width();
            parent.width.clamp(width.clamp(natural.width))
        };
        let height = parent.height.resolve_max().zip(anchor).map_or(
            parent.height,
            |(window_height, anchor)| {
                let frame = FloatRect::from_position_size(
                    PxPosition::ZERO,
                    PxSize::new(Px::ZERO, window_height),
                );
                AxisConstraint::new(
                    parent.height.min,
                    Some(available_height(
                        anchor.window_bounds(),
                        frame,
                        Px::from(VERTICAL_MARGIN),
                    )),
                )
            },
        );
        let size = child.measure(
            scope,
            &Constraint::new(AxisConstraint::exact(width), height),
        )?;
        let mut result = LayoutResult::new(ComputedData {
            width: size.width,
            height: size.height,
        });
        result.place_child(child, PxPosition::ZERO);
        Ok(result)
    }
}

fn available_height(anchor: FloatRect, frame: FloatRect, margin: Px) -> Px {
    let bottom = frame.y + frame.height;
    let margin = margin.to_f32();
    let available = if anchor.y > bottom || anchor.y + anchor.height < frame.y {
        frame.height - 2.0 * margin
    } else {
        let above = anchor.y - frame.y - margin;
        let below = bottom - margin - anchor.y - anchor.height;
        above.max(below)
    };
    Px(available.round().max(0.0) as i32)
}

pub(super) fn position(anchor: FloatRect, frame: FloatRect, size: PxSize) -> PxPosition {
    let width = size.width.to_f32();
    let height = size.height.to_f32();
    let frame_right = frame.x + frame.width;
    let frame_bottom = frame.y + frame.height;
    let margin = Px::from(VERTICAL_MARGIN).to_f32();
    let x = [anchor.x, anchor.x + anchor.width - width]
        .into_iter()
        .find(|x| *x >= frame.x && *x + width <= frame_right)
        .unwrap_or_else(|| {
            if anchor.x + anchor.width / 2.0 < frame.x + frame.width / 2.0 {
                frame.x
            } else {
                frame_right - width
            }
        });
    let y = [anchor.y + anchor.height, anchor.y - height]
        .into_iter()
        .find(|y| *y >= frame.y && *y + height <= frame_bottom)
        .unwrap_or_else(|| {
            if anchor.y + anchor.height / 2.0 < frame.y + frame.height / 2.0 {
                frame.y + margin
            } else {
                frame_bottom - height - margin
            }
        });
    PxPosition::from_f32_xy(x, y)
}

pub(super) fn dropdown_position(
    anchor: FloatRect,
    frame: FloatRect,
    size: PxSize,
    offset: [Dp; 2],
) -> PxPosition {
    let anchor = anchor.rounded();
    let frame = frame.rounded();
    let right = frame.x + frame.width;
    let bottom = frame.y + frame.height;
    let [dx, dy] = offset.map(Px::from);
    let margin = Px::from(VERTICAL_MARGIN);
    let center_half = |value: Px| Px(value.0 / 2 + (value.0 % 2).max(0));

    let x = [anchor.x + dx, anchor.x + anchor.width - size.width + dx]
        .into_iter()
        .find(|x| *x >= frame.x && *x + size.width <= right)
        .unwrap_or_else(|| {
            if size.width >= frame.width {
                frame.x + center_half(frame.width - size.width)
            } else if anchor.x + Px(anchor.width.0 / 2) < frame.x + Px(frame.width.0 / 2) {
                frame.x
            } else {
                right - size.width
            }
        });
    let y = [
        anchor.y + anchor.height + dy,
        anchor.y - size.height + dy,
        anchor.y - center_half(size.height) + dy,
    ]
    .into_iter()
    .find(|y| *y >= frame.y + margin && *y + size.height <= bottom - margin)
    .unwrap_or_else(|| {
        if size.height >= frame.height - margin - margin {
            frame.y + center_half(frame.height - size.height)
        } else if anchor.y + Px(anchor.height.0 / 2) < frame.y + Px(frame.height.0 / 2) {
            frame.y + margin
        } else {
            bottom - size.height - margin
        }
    });
    PxPosition::from_f32_xy(x.to_f32(), y.to_f32())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_height_uses_the_larger_side_of_the_anchor_inside_window_margins() {
        let window = FloatRect {
            x: 0.0,
            y: 0.0,
            width: 420.0,
            height: 600.0,
        };
        let trigger = FloatRect {
            x: 20.0,
            y: 420.0,
            width: 180.0,
            height: 56.0,
        };
        assert_eq!(available_height(trigger, window, Px(48)), Px(372));
        let offscreen = FloatRect {
            y: 604.0,
            ..trigger
        };
        assert_eq!(available_height(offscreen, window, Px(48)), Px(504));
    }

    #[test]
    fn menu_places_above_the_anchor_when_it_cannot_fit_below() {
        let window = FloatRect {
            x: 0.0,
            y: 0.0,
            width: 420.0,
            height: 600.0,
        };
        let trigger = FloatRect {
            x: 20.0,
            y: 420.0,
            width: 180.0,
            height: 56.0,
        };
        assert_eq!(
            position(trigger, window, PxSize::new(Px(180), Px(216))),
            PxPosition::new(Px(20), Px(204)),
        );
    }

    #[test]
    fn menu_pivot_uses_facing_edge_or_anchor_overlap_center() {
        let anchor = PxRect::new(Px(20), Px(80), Px(140), Px(40));
        let menu = PxRect::new(Px(40), Px(120), Px(160), Px(90));
        assert_eq!(
            transform_origin(anchor, menu),
            PxPosition::new(Px(60), Px::ZERO)
        );
        assert_eq!(
            transform_origin(anchor, PxRect { y: Px(-10), ..menu }),
            PxPosition::new(Px(60), Px(90)),
        );
        assert_eq!(
            transform_origin(anchor, PxRect { y: Px(90), ..menu }),
            PxPosition::new(Px(60), Px(15)),
        );
    }
}
