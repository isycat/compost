//! Scrolling to something wherever it lies.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use compost_ui::{
    BuildModifierNode, LayoutCoordinates, Modifier, ModifierBuildContext,
    modifier::{FocusModifierExt as _, ModifierCapabilityExt as _},
    nested_scroll::NestedScrollConnection,
    with_frame_time,
};

#[derive(Default)]
struct Asked {
    lies: Cell<Option<LayoutCoordinates>>,
    within: RefCell<Option<NestedScrollConnection>>,
}

/// Asks what scrolls around a node to scroll until that node is seen.
///
/// Bind it with [`BringIntoViewModifierExt::bring_into_view_requester`].
#[derive(Clone, Default)]
pub struct BringIntoViewRequester(Rc<Asked>);

impl BringIntoViewRequester {
    /// A requester that is bound to nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Scrolls no more than it takes, once the node is laid out.
    pub async fn bring_into_view(&self) {
        while self.0.lies.get().is_none() {
            with_frame_time(|_| ()).await;
        }
        let within = self.0.within.borrow().clone();
        if let (Some(lies), Some(within)) = (self.0.lies.get(), within) {
            within.bring_into_view(lies.window_bounds());
        }
    }
}

impl PartialEq for BringIntoViewRequester {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Binds a [`BringIntoViewRequester`].
pub trait BringIntoViewModifierExt {
    /// Lets `requester` bring this node into view.
    fn bring_into_view_requester(self, requester: BringIntoViewRequester) -> Modifier;
}

impl BringIntoViewModifierExt for Modifier {
    fn bring_into_view_requester(self, requester: BringIntoViewRequester) -> Modifier {
        self.push_build(Requested(requester))
    }
}

struct Requested(BringIntoViewRequester);

impl BuildModifierNode for Requested {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let asked = self.0.0.clone();
        asked.within.replace(context.nested_scroll_parent());
        Some(
            Modifier::new()
                .on_layout_coordinates(move |lies: LayoutCoordinates| asked.lies.set(Some(lies))),
        )
    }
}

#[cfg(test)]
mod tests {
    use compost_ui::{Dp, launch, remember, testing::UiTest};

    use super::*;
    use crate::{
        boxed::boxed,
        md3::{
            modifier::ModifierExt as _,
            scrollable::{ScrollState, remember_scroll_state},
        },
        row::row,
    };
    use compost_foundation::modifier::ModifierExt as _;

    #[test]
    fn it_scrolls_only_as_far_as_the_node_asks() {
        let ui = UiTest::new();
        let wanted = ui.state(0_usize);
        let seen: Rc<Cell<Option<ScrollState>>> = Rc::default();
        let tells = seen.clone();
        let mut ui = ui.content(move || {
            let tells = tells.clone();
            boxed().children(move || {
                let scroll = remember_scroll_state();
                tells.set(Some(scroll));
                boxed()
                    .modifier(
                        Modifier::new()
                            .size(Dp(100.0), Dp(20.0))
                            .horizontal_scroll(scroll.controller()),
                    )
                    .children(move || {
                        row().children(move || {
                            for at in 0..5 {
                                let requester = remember(BringIntoViewRequester::new).get();
                                let front = wanted.get() == at;
                                let asks = requester.clone();
                                launch(front, async move {
                                    if front {
                                        asks.bring_into_view().await;
                                    }
                                });
                                boxed().modifier(
                                    Modifier::new()
                                        .size(Dp(60.0), Dp(20.0))
                                        .bring_into_view_requester(requester),
                                );
                            }
                        });
                    });
            });
        });
        let mut at = |to| {
            ui.run(|| wanted.set(to));
            ui.frames(90);
            ui.run(|| seen.get().expect("drawn").value())
        };
        assert_eq!(
            [at(0), at(2), at(1), at(4), at(0)],
            [0.0, 80.0, 60.0, 200.0, 0.0]
        );
    }
}
