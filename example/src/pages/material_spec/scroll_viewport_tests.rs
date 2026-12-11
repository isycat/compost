//! Stable specification viewport and real scrollbar geometry.
//!
//! ## Usage
//!
//! Reserve a visible track before long specification content is measured.

use std::{env, process::Command};

use compost_components::{
    boxed::boxed,
    md3::{scrollable::ScrollableController, theme::material_theme},
};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    Dp, LayoutCoordinates, MOUSE_POINTER_ID, Modifier, PressKeyEventType, PxPosition,
    accesskit::Role,
    compost,
    modifier::FocusModifierExt as _,
    remember,
    testing::{TestProbe, UiTest},
};

use crate::{app::app_fixture, pages::glass_components::GlassComponentsPageDestination};

use super::spec_scroll_viewport;

#[compost]
fn fixture(geometry: compost_ui::testing::TestProbe<Vec<LayoutCoordinates>>) {
    material_theme().child(move || {
        viewport_fixture(geometry.clone());
    });
}

#[compost]
fn viewport_fixture(geometry: compost_ui::testing::TestProbe<Vec<LayoutCoordinates>>) {
    let controller = remember(ScrollableController::new);
    spec_scroll_viewport(controller)
        .viewport_modifier(Modifier::new().on_layout_coordinates(move |coordinates| {
            geometry.with_mut(|values| values.push(coordinates));
        }))
        .children(|| {
            boxed().modifier(Modifier::new().fill_max_width().height(Dp(1200.0)));
        });
}

#[test]
fn gallery_track_reserves_exact_width_on_first_frame_and_after_resize() {
    let name = "pages::material_spec::scroll_viewport::tests::gallery_track_reserves_exact_width_on_first_frame_and_after_resize";
    if env::var("COMPOST_SPEC_SCROLL_TEST").as_deref() != Ok(name) {
        let output = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                name,
                "--include-ignored",
                "--test-threads=1",
                "--nocapture",
            ])
            .env("COMPOST_SPEC_SCROLL_TEST", name)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains("test result: ok. 1 passed;"));
        return;
    }
    for (density, initial_width, resized_width, thickness) in
        [(1.0, 892, 585, 15.0), (2.0, 877, 570, 30.0)]
    {
        let geometry = compost_ui::testing::TestProbe::default();
        let output = geometry.clone();
        let mut renderer = UiTest::new()
            .viewport(907, 320)
            .scale_factor(density)
            .content(move || fixture(output.clone()));
        renderer.frames(1);
        let first = geometry.with(|values| values[0]);
        assert_eq!(first.local_size.width.0, initial_width);
        renderer.frames(8);
        assert!(geometry.with(|values| {
            values
                .iter()
                .all(|value| value.local_size.width.0 == initial_width)
        }));
        let track = renderer
            .accessibility_snapshot()
            .unwrap()
            .nodes
            .into_iter()
            .find(|(_, node)| node.role() == Role::ScrollBar)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        assert_eq!(
            (track.x0, track.width(), track.height()),
            (f64::from(initial_width), thickness, 320.0)
        );
        geometry.with_mut(Vec::clear);
        renderer.resize(600, 240);
        renderer.frames(1);
        assert_eq!(
            geometry.with(|values| values[0].local_size.width.0),
            resized_width
        );
        renderer.frames(8);
        assert!(geometry.with(|values| {
            values
                .iter()
                .all(|value| value.local_size.width.0 == resized_width)
        }));
        let track = renderer
            .accessibility_snapshot()
            .unwrap()
            .nodes
            .into_iter()
            .find(|(_, node)| node.role() == Role::ScrollBar)
            .unwrap()
            .1
            .bounds()
            .unwrap();
        assert_eq!(
            (track.x0, track.width(), track.height()),
            (f64::from(resized_width), thickness, 240.0)
        );
    }
}

#[test]
fn glass_gallery_scrolls_from_the_gutter_and_reaches_the_end() {
    let navigation = TestProbe::default();
    let mut gallery = UiTest::new()
        .viewport(1200, 800)
        .content(|| app_fixture(navigation.clone()));
    gallery.run(|| compost_ui::EntryRegistry::new().register_package(crate::res::i18n()));
    gallery.frame();
    let handles = navigation.get().expect("gallery navigation");
    gallery.run(|| {
        handles
            .directory
            .with_mut(compost_components::md3::side_sheet::SideSheetController::close);
        handles
            .router
            .with_mut(|router| router.replace(GlassComponentsPageDestination {}));
    });
    gallery.frames(75);

    fn scrollbar(gallery: &mut UiTest) -> (compost_ui::accesskit::Rect, f64) {
        let snapshot = gallery.inspect_accessibility().expect("gallery semantics");
        snapshot
            .reading_order()
            .filter(|(_, node)| {
                !node.is_hidden()
                    && node.role() == Role::ScrollBar
                    && node.label() == Some("Vertical scrollbar")
            })
            .filter_map(|(_, node)| Some((node.bounds()?, node.numeric_value()?)))
            .max_by(|(left, _), (right, _)| left.x1.total_cmp(&right.x1))
            .expect("gallery's rightmost vertical scrollbar")
    }

    use compost_ui::winit::keyboard::NamedKey;
    gallery.press_key(NamedKey::PageDown);
    gallery.frames(12);
    let next_page = scrollbar(&mut gallery).1;
    assert!(
        next_page > 0.0 && next_page < 1.0,
        "Page Down advances one viewport"
    );
    gallery.press_key(NamedKey::PageUp);
    gallery.frames(12);
    assert_eq!(scrollbar(&mut gallery).1, 0.0);
    gallery.press_key(NamedKey::End);
    gallery.frames(12);
    assert_eq!(scrollbar(&mut gallery).1, 1.0);
    gallery.press_key(NamedKey::Home);
    gallery.frames(12);
    assert_eq!(scrollbar(&mut gallery).1, 0.0);

    let (track, initial) = scrollbar(&mut gallery);
    let gutter = PxPosition::from_f32_xy((track.x0 - 8.0) as f32, (track.y0 + 80.0) as f32);
    gallery.pointer_scroll(MOUSE_POINTER_ID, gutter, 0.0, -180.0);
    gallery.frames(12);
    let after_wheel = scrollbar(&mut gallery).1;
    assert!(after_wheel > initial, "wheel scroll must reach the gutter");

    gallery.pointer_press(MOUSE_POINTER_ID, gutter, PressKeyEventType::Middle);
    gallery.frames(1);
    gallery.pointer_release(MOUSE_POINTER_ID, gutter, PressKeyEventType::Middle);
    gallery.frames(1);
    gallery.pointer_move(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(gutter.x, gutter.y + 110.0),
    );
    gallery.frames(20);
    assert!(
        scrollbar(&mut gallery).1 > after_wheel,
        "middle-click autoscroll"
    );
    let after_inside = scrollbar(&mut gallery).1;
    gallery.pointer_move(
        MOUSE_POINTER_ID,
        PxPosition::from_f32_xy(gutter.x + 120.0, gutter.y + 110.0),
    );
    gallery.frames(6);
    assert!(
        scrollbar(&mut gallery).1 > after_inside,
        "latched scroll continues outside the viewport"
    );
    gallery.pointer_press(MOUSE_POINTER_ID, gutter, PressKeyEventType::Middle);
    gallery.frames(1);
    gallery.pointer_release(MOUSE_POINTER_ID, gutter, PressKeyEventType::Middle);
    gallery.frames(1);

    let after_toggle = scrollbar(&mut gallery).1;
    let dragged = PxPosition::from_f32_xy(gutter.x, gutter.y + 110.0);
    gallery.pointer_press(MOUSE_POINTER_ID, gutter, PressKeyEventType::Middle);
    gallery.frames(1);
    gallery.pointer_move(MOUSE_POINTER_ID, dragged);
    gallery.frames(12);
    assert!(
        scrollbar(&mut gallery).1 > after_toggle,
        "held middle button scrolls"
    );
    gallery.pointer_release(MOUSE_POINTER_ID, dragged, PressKeyEventType::Middle);
    gallery.frames(1);
    let after_release = scrollbar(&mut gallery).1;
    gallery.frames(12);
    assert_eq!(
        scrollbar(&mut gallery).1,
        after_release,
        "release ends held scrolling"
    );

    gallery.pointer_scroll(MOUSE_POINTER_ID, gutter, 0.0, -20_000.0);
    gallery.frames(90);
    assert_eq!(scrollbar(&mut gallery).1, 1.0);
    gallery.pointer_scroll(MOUSE_POINTER_ID, gutter, 0.0, -120.0);
    gallery.frames(30);
    assert_eq!(scrollbar(&mut gallery).1, 1.0);
}
