use compost_components::{
    alignment::Alignment,
    animated_visibility::{VisibilityTransition, animated_visibility},
    column::column,
    spacer::spacer,
};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    Dp, Modifier, State, compost,
    modifier::FocusModifierExt as _,
    remember,
    testing::{TestProbe, UiTest},
};

#[derive(Clone, Default, PartialEq)]
struct Probe {
    disposed: TestProbe<usize>,
    content_y: TestProbe<f32>,
    following_y: TestProbe<f32>,
}

struct DisposeProbe(TestProbe<usize>);

impl Drop for DisposeProbe {
    fn drop(&mut self) {
        self.0.with_mut(|count| *count += 1);
    }
}

#[compost]
fn observed_child(probe: Probe) {
    remember(|| DisposeProbe(probe.disposed.clone()));
    spacer().modifier(
        Modifier::new()
            .size(Dp(80.0), Dp(100.0))
            .on_layout_coordinates(move |coords: compost_ui::LayoutCoordinates| {
                probe.content_y.set(coords.window_bounds().y)
            }),
    );
}

#[compost]
fn fixture(visible: State<bool>, probe: Probe) {
    column().children(move || {
        let content = probe.clone();
        let transition =
            VisibilityTransition::fade().resize_vertically(0.0, Alignment::BottomCenter, true);
        animated_visibility(visible.get(), move || observed_child(content.clone()))
            .enter(transition)
            .exit(transition);
        let following = probe.following_y.clone();
        spacer().modifier(
            Modifier::new()
                .size(Dp(80.0), Dp(20.0))
                .on_layout_coordinates(move |coords: compost_ui::LayoutCoordinates| {
                    following.set(coords.window_bounds().y)
                }),
        );
    });
}

#[test]
fn exit_shrinks_from_the_bottom_and_retains_content_through_reversal() {
    let probe = Probe::default();
    let session = UiTest::new().viewport(120, 160);
    let visible = session.state(true);
    let mut session = session.content(|| fixture(visible, probe.clone()));
    session.frame();
    assert_eq!(probe.content_y.get(), 0.0);
    assert_eq!(probe.following_y.get(), 100.0);

    session.run(|| visible.set(false));
    session.frames(5);
    let height = probe.following_y.get();
    assert!(height > 0.0 && height < 100.0, "exit height {height}");
    assert_eq!(probe.content_y.get(), height - 100.0);
    assert_eq!(probe.disposed.get(), 0);

    session.run(|| visible.set(true));
    session.settle();
    assert_eq!(probe.content_y.get(), 0.0);
    assert_eq!(probe.following_y.get(), 100.0);
    assert_eq!(probe.disposed.get(), 0);

    session.run(|| visible.set(false));
    session.settle();
    assert_eq!(probe.following_y.get(), 0.0);
    assert_eq!(probe.disposed.get(), 1);
}
