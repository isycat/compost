//! Clicks and scrolls that start on the same control.
//!
//! ## Usage
//!
//! Slide over a list without clicking what the finger went down on.

use compost_foundation::modifier::{ClickableArgs, ModifierExt as _};
use compost_ui::{Callback, Dp, Modifier, PxPosition, State, compost, remember, testing::UiTest};

use crate::{boxed::boxed, column::column, md3::modifier::ModifierExt as _, spacer::spacer};

use super::ScrollableController;

#[compost]
fn long_list(clicks: State<usize>, scroll: State<f32>, below: f64) {
    let controller = remember(ScrollableController::new);
    scroll.set(controller.with(|controller| controller.child_position().y));
    column()
        .modifier(
            Modifier::new()
                .size(Dp(200.0), Dp(200.0))
                .vertical_scroll(controller),
        )
        .children(move || {
            boxed().modifier(
                Modifier::new()
                    .size(Dp(200.0), Dp(150.0))
                    .clickable(ClickableArgs {
                        on_click: Callback::new(move || clicks.with_mut(|clicks| *clicks += 1)),
                        ..Default::default()
                    }),
            );
            spacer().modifier(Modifier::new().height(Dp(below)));
        });
}

#[test]
fn a_finger_that_scrolls_does_not_click_what_it_went_down_on() {
    for (below, to, clicked, why) in [
        (600.0, (100.0, 20.0), 0, "it scrolls"),
        (600.0, (100.0, 140.0), 0, "it pulls at the end of the list"),
        (
            0.0,
            (100.0, 20.0),
            0,
            "nothing lies beyond, yet it is a scroll",
        ),
        (
            600.0,
            (180.0, 80.0),
            1,
            "it goes across, where nothing scrolls",
        ),
    ] {
        let test = UiTest::new();
        let clicks = test.state(0);
        let scroll = test.state(0.0);
        let mut test = test
            .viewport(200, 200)
            .content(|| long_list(clicks, scroll, below));
        test.frames(2);
        let start = PxPosition::from_f32_xy(100.0, 80.0);
        let to = PxPosition::from_f32_xy(to.0, to.1);
        test.touch_start(3, start);
        test.frame();
        for part in [0.5, 1.0] {
            let at = PxPosition::from_f32_xy(
                start.x + (to.x - start.x) * part,
                start.y + (to.y - start.y) * part,
            );
            test.touch_move(3, at);
            test.frame();
        }
        test.touch_end(3);
        test.frames(2);
        assert_eq!(clicks.get(), clicked, "{why}");
        assert_eq!(scroll.get() < 0.0, why == "it scrolls");
    }
}
