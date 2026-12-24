use std::time::Duration;

use compost_components::boxed::boxed;
use compost_ui::{
    CursorEventContent, Dp, MOUSE_POINTER_ID, Modifier, PointerEventPass, PxPosition, RenderSlot,
    compost,
    popup::{PopupPositionInput, PopupPositionPolicy, popup},
    remember,
};

#[derive(Clone, Copy, PartialEq)]
struct AtCursor(PxPosition);

impl PopupPositionPolicy for AtCursor {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let margin = Dp(8.0).to_pixels_f32().round();
        let bounds = input.bounds;
        let anchor = input.anchor.window_bounds();
        let cursor_x = (anchor.x + 0.5).floor() + self.0.x.trunc();
        let cursor_y = (anchor.y + 0.5).floor() + self.0.y.trunc();
        let x_min = bounds.x + margin;
        let x_max = (bounds.x + bounds.width - margin - input.popup_size.width.to_f32()).max(x_min);
        let below = cursor_y + Dp(18.0).to_pixels_f32().round();
        let y = if below + input.popup_size.height.to_f32() <= bounds.y + bounds.height - margin {
            below
        } else {
            (cursor_y - Dp(28.0).to_pixels_f32().round() - input.popup_size.height.to_f32())
                .max(bounds.y + margin)
        };
        PxPosition::from_f32_xy(cursor_x.clamp(x_min, x_max), y)
    }
}

/// Shows a delayed desktop tooltip next to the cursor and flips above it near the bottom edge.
#[compost]
pub fn hover_tooltip(
    tooltip: RenderSlot,
    content: RenderSlot,
    delay: Option<Duration>,
    placement: Option<compost_components::md3::tooltip::TooltipPlacement>,
    modifier: Option<Modifier>,
) {
    let entered = remember(|| None::<compost_ui::time::Instant>);
    let visible = remember(|| false);
    let cursor = remember(|| PxPosition::ZERO);
    let configured_delay = delay.unwrap_or(Duration::from_millis(350));
    let start = entered.get();
    compost_ui::launch(start, async move {
        if let Some(start) = start {
            compost_ui::time::sleep_until(start + configured_delay).await;
            if entered.get() == Some(start) {
                visible.set_if_changed(true);
            }
        }
    });
    let frame = modifier
        .unwrap_or_default()
        .pointer_input_once(move |mut scope| async move {
            loop {
                let event = scope.await_pointer_event(PointerEventPass::Main).await;
                if event.is_cancelled() {
                    break;
                }
                if !event.is_pointer_inside() {
                    entered.set_if_changed(None);
                    visible.set_if_changed(false);
                    continue;
                }
                if let Some(change) = event
                    .changes
                    .iter()
                    .find(|change| change.pointer_id == MOUSE_POINTER_ID)
                {
                    if entered.get().is_none() {
                        entered.set(Some(change.timestamp));
                    }
                    if matches!(change.content, CursorEventContent::Moved(_))
                        && let Some(local) = event.cursor_position
                    {
                        cursor.set_if_changed(local);
                    }
                }
            }
        });
    boxed().modifier(frame).children(move || {
        content.render();
        if visible.get() {
            if let Some(placement) = placement {
                popup(placement)
                    .preserve_focus_on_pointer_press(true)
                    .child(tooltip.clone());
            } else {
                popup(AtCursor(cursor.get()))
                    .preserve_focus_on_pointer_press(true)
                    .child(tooltip.clone());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use compost_components::spacer::spacer;
    use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
    use compost_ui::testing::UiTest;

    use super::*;

    #[test]
    fn cursor_tooltip_follows_the_pointer_and_flips_with_the_source_margins() {
        let mut ui = UiTest::new()
            .viewport(300, 240)
            .auto_advance(false)
            .content(|| {
                hover_tooltip(
                    || {
                        spacer().modifier(Modifier::new().size(Dp(30.0), Dp(20.0)).semantics(
                            SemanticsArgs {
                                label: Some("Hover details".to_owned()),
                                ..SemanticsArgs::clear()
                            },
                        ));
                    },
                    || {},
                )
                .modifier(Modifier::new().fill_max_size());
            });
        ui.frame();
        ui.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(20.0, 20.0));
        ui.frame();
        ui.advance(Duration::from_millis(350));
        let bounds = ui.accessibility_node("Hover details").1.bounds().unwrap();
        assert_eq!((bounds.x0, bounds.y0), (20.0, 38.0));

        ui.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(295.0, 233.0));
        ui.frame();
        let bounds = ui.accessibility_node("Hover details").1.bounds().unwrap();
        assert_eq!((bounds.x0, bounds.y0), (262.0, 185.0));
    }
}
