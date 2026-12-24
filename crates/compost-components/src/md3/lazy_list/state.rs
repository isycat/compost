//! What a component reads and moves of a lazy list.

use compost_ui::{Dp, State, remember};

use super::LazyListController;
use crate::md3::scrollable::{ScrollState, ScrollableController};

/// An item of a lazy list of which some shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisibleItem {
    /// Which it is, from 0.
    pub index: usize,
    /// How far after the start of what shows it lies, in pixels: below 0 where its start
    /// is scrolled away.
    pub offset: f32,
    /// How long it is, in pixels.
    pub size: f32,
}

/// Where a lazy list is scrolled to, and which items show.
///
/// Reading it follows it. It is a handle: every copy moves the same list.
#[derive(Clone, Copy, PartialEq)]
pub struct LazyListState {
    pub(super) list: State<LazyListController>,
    pub(super) viewport: State<ScrollableController>,
}

/// Keeps a [`LazyListState`] that starts at the first item.
pub fn remember_lazy_list_state() -> LazyListState {
    LazyListState {
        list: remember(LazyListController::new),
        viewport: remember(ScrollableController::new),
    }
}

impl From<LazyListState> for ScrollState {
    fn from(state: LazyListState) -> Self {
        Self::new(state.viewport)
    }
}

impl LazyListState {
    /// What drives the list.
    pub fn controller(self) -> State<LazyListController> {
        self.list
    }

    /// The items of which some shows, in order.
    pub fn visible_items(self) -> Vec<VisibleItem> {
        let scroll = ScrollState::from(self);
        let (top, room) = (scroll.value(), scroll.viewport_size());
        self.list.with(|list| {
            let item = |index| {
                let (start, size) = list.item_bounds(index)?;
                let (offset, size) = (start.to_f32() - top, size.to_f32());
                Some(VisibleItem {
                    index,
                    offset,
                    size,
                })
            };
            let (mut low, mut high) = (0, list.item_count());
            while low < high {
                let middle = usize::midpoint(low, high);
                if item(middle).is_some_and(|item| item.offset + item.size <= 0.0) {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            (low..list.item_count())
                .map_while(item)
                .take_while(|item| item.offset < room)
                .collect()
        })
    }

    /// Where what shows ends, in the pixels of [`VisibleItem::offset`].
    pub fn viewport_end_offset(self) -> f32 {
        ScrollState::from(self).viewport_size()
    }

    /// Scrolls so that item `index` is the first that shows, at once.
    pub fn scroll_to_item(self, index: usize) {
        self.list
            .with_mut(|list| list.scroll_to_item(index, Dp::ZERO));
    }

    /// Glides until item `index` is the first that shows.
    pub fn animate_scroll_to_item(self, index: usize) {
        self.list
            .with_mut(|list| list.animate_scroll_to_item(index, Dp::ZERO));
    }
}
