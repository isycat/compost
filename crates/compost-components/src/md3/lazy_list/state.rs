//! What a component reads and moves of a lazy list.

use compost_ui::{Dp, State, remember_saveable};

use crate::md3::scrollable::{ScrollState, ScrollableController};

use super::LazyListController;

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

/// Keeps a [`LazyListState`] that starts at the first item, or where it was left in a page
/// that shows again (see [`SaveableStateHolder`](compost_ui::SaveableStateHolder)).
pub fn remember_lazy_list_state() -> LazyListState {
    LazyListState {
        list: remember_saveable(LazyListController::new),
        viewport: remember_saveable(ScrollableController::new),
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

    /// The items of which some shows, in order. One that has not been laid out yet is not among them.
    pub fn visible_items(self) -> Vec<VisibleItem> {
        let mut items = self.items_in_sight();
        self.list
            .with(|list| items.retain(|item| list.is_measured(item.index)));
        items
    }

    /// Those that lie in the room as far as is known, some with an estimated size.
    fn items_in_sight(self) -> Vec<VisibleItem> {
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

    /// Where the room for items ends, in the pixels of [`VisibleItem::offset`]. A few items may end before it.
    pub fn viewport_end_offset(self) -> f32 {
        ScrollState::from(self).offered_size()
    }

    /// The first item of which some shows, or 0 where there is none.
    pub fn first_visible_item_index(self) -> usize {
        self.items_in_sight().first().map_or(0, |item| item.index)
    }

    /// How much of the first item that shows is scrolled away, in pixels.
    pub fn first_visible_item_scroll_offset(self) -> f32 {
        self.items_in_sight()
            .first()
            .map_or(0.0, |item| -item.offset)
    }

    /// How far apart the items lie, in pixels.
    pub fn item_spacing(self) -> f32 {
        self.list.with(|list| list.spacing().to_f32())
    }

    /// How many items there are.
    pub fn total_items_count(self) -> usize {
        self.list.with(|list| list.item_count())
    }

    /// Scrolls so that what lies `offset` pixels into item `index` is the first that
    /// shows, at once.
    pub fn scroll_to_item_offset(self, index: usize, offset: f32) {
        self.list
            .with_mut(|list| list.scroll_to_item(index, Dp::from_pixels_f32(-offset)));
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
