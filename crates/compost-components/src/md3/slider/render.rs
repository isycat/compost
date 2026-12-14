use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    AxisConstraint, Color, ComputedData, Constraint, Dp, DrawModifierContent, DrawModifierContext,
    DrawModifierNode, FocusRequester, Modifier, Px, PxPosition, PxSize, compost,
    modifier::ModifierCapabilityExt as _, remember, use_context,
};

use crate::{
    md3::{surface::surface, theme::MaterialTheme},
    pipelines::shape::command::ShapeCommand,
    shape_def::{RoundedCorner, Shape},
};

use super::{
    SliderColors, SliderConfig, SliderLayout, SliderOrientation,
    indicator::{ValueIndicator, value_indicator},
    slider_layout_with_handle_width,
};

#[derive(Clone, PartialEq)]
pub(super) struct SingleSliderTrack {
    pub args: SliderConfig,
    pub colors: SliderColors,
    pub preview_handle_width: Option<Px>,
}

impl DrawModifierNode for SingleSliderTrack {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        content.draw(ctx.render_input);
        let mut metadata = ctx.render_input.metadata_mut();
        let bounds = metadata.computed_data().expect("slider track bounds");
        let axis = self.args.axis;
        let width = axis.main_length(bounds);
        let thumb = self
            .preview_handle_width
            .unwrap_or_else(|| self.args.handle_width());
        let slot_width = SliderLayout::single_thumb_slot_width(thumb);
        let layout = slider_layout_with_handle_width(&self.args, width + slot_width, thumb);
        let fraction = self.args.current_value();
        let (active_end, inactive_start) = layout.single_track_edges(fraction);
        let height = layout.track_height;
        let corner = layout.track_corner_radius.to_pixels_f32();
        let inner = layout.inner_corner_radius.to_pixels_f32();
        let length = width.to_f32();
        let fragment = metadata.fragment_mut();
        let mut segment = |start: f32, end: f32, left: f32, right: f32, color| {
            let extent = end - start;
            if extent <= corner {
                return;
            }
            let allocated = Px(extent.ceil() as i32);
            let size = ComputedData {
                width: allocated,
                height,
            };
            let size_px = axis.size(size);
            let extent_px = match axis.orientation {
                SliderOrientation::Horizontal => [extent, height.to_f32()],
                SliderOrientation::Vertical => [height.to_f32(), extent],
            };
            let index = fragment.push_draw_command(ShapeCommand::FractionalRoundRect {
                color,
                corner_radii: axis.corners([left, right, right, left]),
                extent: extent_px,
            });
            let op = &mut fragment.ops_mut()[index as usize];
            op.position_override = Some(axis.position(
                PxPosition::from_f32_xy(start - (allocated.to_f32() - extent) / 2.0, 0.0),
                size,
                width,
            ));
            op.size_override = Some(PxSize::new(size_px.width, size_px.height));
        };
        segment(
            inactive_start,
            length,
            inner,
            corner,
            self.colors.inactive_track,
        );
        segment(0.0, active_end, corner, inner, self.colors.active_track);

        let diameter = layout.stop_indicator_diameter;
        let radius = diameter.to_f32() / 2.0;
        let mut marker = |center: f32, color| {
            let index = fragment.push_draw_command(ShapeCommand::Ellipse { color });
            let op = &mut fragment.ops_mut()[index as usize];
            op.position_override = Some(axis.position(
                PxPosition::from_f32_xy(center - radius, height.to_f32() / 2.0 - radius),
                ComputedData {
                    width: diameter,
                    height: diameter,
                },
                width,
            ));
            op.size_override = Some(PxSize::new(diameter, diameter));
        };
        if self.args.show_stop_indicator && length - inactive_start > corner {
            marker(length - corner, self.colors.active_track);
        }
        if self.args.steps > 0 {
            for i in 0..=self.args.steps + 1 {
                if self.args.show_stop_indicator && i == self.args.steps + 1 {
                    continue;
                }
                let tick = i as f32 / (self.args.steps + 1) as f32;
                let center = corner + (length - corner * 2.0) * tick;
                if center < active_end || center > inactive_start {
                    marker(
                        center,
                        if tick <= fraction {
                            self.colors.active_tick
                        } else {
                            self.colors.inactive_tick
                        },
                    );
                }
            }
        }
    }
}

#[derive(Clone, PartialEq)]
struct SliderFocusRing {
    focused: bool,
    color: Color,
    orientation: SliderOrientation,
}

impl DrawModifierNode for SliderFocusRing {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        content.draw(ctx.render_input);
        if !self.focused {
            return;
        }
        let mut metadata = ctx.render_input.metadata_mut();
        let bounds = metadata.computed_data().expect("slider handle bounds");
        let radius = Dp(10.0).to_pixels_f32();
        let (size, position) = match self.orientation {
            SliderOrientation::Horizontal => (
                PxSize::new(Dp(20.0).to_px(), bounds.height + Dp(20.0).to_px()),
                PxPosition::from_f32_xy(bounds.width.to_f32() / 2.0 - radius, -radius),
            ),
            SliderOrientation::Vertical => (
                PxSize::new(bounds.width + Dp(20.0).to_px(), Dp(20.0).to_px()),
                PxPosition::from_f32_xy(-radius, bounds.height.to_f32() / 2.0 - radius),
            ),
        };
        let fragment = metadata.fragment_mut();
        let index = fragment.push_draw_command(ShapeCommand::OutlinedRect {
            color: self.color,
            corner_radii: [radius; 4],
            corner_g2: [2.0; 4],
            border_width: Dp(4.0).to_pixels_f32(),
        });
        let op = &mut fragment.ops_mut()[index as usize];
        op.position_override = Some(position);
        op.size_override = Some(size);
    }
}

#[compost]
pub(super) fn slider_handle(
    layout: Option<SliderLayout>,
    width: Option<compost_ui::Px>,
    colors: Option<SliderColors>,
    indicator: Option<ValueIndicator>,
    focused: Option<bool>,
    focus_requester: Option<FocusRequester>,
) {
    let layout = layout.expect("slider_handle requires layout");
    let colors = colors.expect("slider_handle requires colors");
    let modifier = if let Some(width) = width {
        let constraint = layout.axis.constraint(Constraint::new(
            AxisConstraint::exact(width),
            AxisConstraint::exact(layout.handle_height),
        ));
        Modifier::new().constrain(Some(constraint.width), Some(constraint.height))
    } else {
        Modifier::new()
    };
    let anchor_visible = remember(|| false);
    let modifier = if indicator.is_some() {
        modifier.on_visible_window_bounds(move |bounds: Option<compost_ui::FloatRect>| {
            anchor_visible.set_if_changed(bounds.is_some());
        })
    } else {
        modifier
    };
    let scheme = use_context::<MaterialTheme>()
        .map(|theme| theme.get().color_scheme)
        .unwrap_or_else(|| MaterialTheme::default().color_scheme);
    let modifier = modifier.push_draw(SliderFocusRing {
        focused: focused.unwrap_or(false)
            || focus_requester.is_some_and(|requester| requester.is_focus_visible()),
        color: scheme.secondary,
        orientation: layout.axis.orientation,
    });
    surface()
        .modifier(modifier)
        .style(colors.thumb.into())
        .shape(Shape::CAPSULE)
        .child(move || {
            if let Some(indicator) = &indicator {
                value_indicator(
                    indicator.clone(),
                    layout.axis.orientation,
                    anchor_visible.get(),
                );
            }
        });
}

#[compost]
pub(super) fn stop_indicator(
    layout: Option<SliderLayout>,
    colors: Option<SliderColors>,
    count: Option<usize>,
) {
    let layout = layout.expect("stop_indicator requires layout");
    let colors = colors.expect("stop_indicator requires colors");
    for _ in 0..count.unwrap_or(1) {
        surface()
            .modifier(Modifier::new().constrain(
                Some(AxisConstraint::exact(layout.stop_indicator_diameter)),
                Some(AxisConstraint::exact(layout.stop_indicator_diameter)),
            ))
            .style(colors.inactive_tick.into())
            .shape(Shape::Ellipse)
            .child(|| {});
    }
}

#[compost]
pub(super) fn slider_tick(diameter: Px, color: Color) {
    surface()
        .modifier(Modifier::new().constrain(
            Some(AxisConstraint::exact(diameter)),
            Some(AxisConstraint::exact(diameter)),
        ))
        .style(color.into())
        .shape(Shape::Ellipse)
        .child(|| {});
}

#[compost]
pub(super) fn split_tracks(layout: Option<SliderLayout>, colors: Option<SliderColors>) {
    let layout = layout.expect("split_tracks requires layout");
    let colors = colors.expect("split_tracks requires colors");
    for (color, left, right) in [
        (
            colors.inactive_track,
            layout.track_corner_radius,
            layout.inner_corner_radius,
        ),
        (
            colors.active_track,
            layout.inner_corner_radius,
            layout.inner_corner_radius,
        ),
        (
            colors.inactive_track,
            layout.inner_corner_radius,
            layout.track_corner_radius,
        ),
    ] {
        surface()
            .modifier(layout.axis.track_modifier(layout.track_height))
            .style(color.into())
            .shape(layout.axis.shape(Shape::RoundedRectangle {
                top_left: RoundedCorner::manual(left, 3.0),
                bottom_left: RoundedCorner::manual(left, 3.0),
                top_right: RoundedCorner::manual(right, 3.0),
                bottom_right: RoundedCorner::manual(right, 3.0),
            }))
            .child(|| {});
    }
}
