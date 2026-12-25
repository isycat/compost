//! What a component reads and moves of a lazy grid.

use compost_ui::{Px, State, remember_saveable};

use crate::md3::{
    lazy_list::VisibleItem,
    scrollable::{ScrollState, ScrollableController},
};

use super::LazyGridController;

/// Where a lazy grid is scrolled to, and which items show.
///
/// Reading it follows it. It is a handle: every copy moves the same grid.
#[derive(Clone, Copy, PartialEq)]
pub struct LazyGridState {
    pub(super) grid: State<LazyGridController>,
    pub(super) viewport: State<ScrollableController>,
}

/// Keeps a [`LazyGridState`] that starts at the first item, or where it was left in a page
/// that shows again (see [`SaveableStateHolder`](compost_ui::SaveableStateHolder)).
pub fn remember_lazy_grid_state() -> LazyGridState {
    LazyGridState {
        grid: remember_saveable(LazyGridController::new),
        viewport: remember_saveable(ScrollableController::new),
    }
}

impl From<LazyGridState> for ScrollState {
    fn from(state: LazyGridState) -> Self {
        Self::new(state.viewport)
    }
}

impl LazyGridState {
    /// The items of which some shows, in order, with where the line of each lies and how
    /// long that line is.
    pub fn visible_items(self) -> Vec<VisibleItem> {
        let scroll = ScrollState::from(self);
        let (top, room) = (scroll.value(), scroll.viewport_size());
        self.grid.with(|grid| {
            let cache = &grid.cache;
            let mut items = Vec::new();
            for line in 0..cache.line_count() {
                let offset = grid.line_offset(line).to_f32() - top;
                let Some(size) = cache.measured_line_main[line].map(|size| size.pixels().to_f32())
                else {
                    continue;
                };
                if offset + size <= 0.0 {
                    continue;
                }
                if offset >= room {
                    break;
                }
                let first = line * cache.slots_per_line;
                let last = (first + cache.slots_per_line).min(cache.total_items);
                items.extend((first..last).map(|index| VisibleItem {
                    index,
                    offset,
                    size,
                }));
            }
            items
        })
    }

    /// Where the room for items ends, in the pixels of [`VisibleItem::offset`]. A few items may end before it.
    pub fn viewport_end_offset(self) -> f32 {
        ScrollState::from(self).offered_size()
    }

    /// How far apart the lines lie, in pixels.
    pub fn line_spacing(self) -> f32 {
        self.grid.with(|grid| grid.spacing.to_f32())
    }

    /// How many items there are.
    pub fn total_items_count(self) -> usize {
        self.grid.with(|grid| grid.cache.total_items)
    }

    /// How many items lie side by side on a line.
    pub fn items_per_line(self) -> usize {
        self.grid.with(|grid| grid.cache.slots_per_line.max(1))
    }

    /// Scrolls so that what lies `offset` pixels into the line of item `index` is the first that shows, at once.
    pub fn scroll_to_item_offset(self, index: usize, offset: f32) {
        self.grid
            .with_mut(|grid| grid.pending = Some((index, Px::from_f32(offset))));
    }

    /// Scrolls so that the line of item `index` is the first that shows, at once.
    pub fn scroll_to_item(self, index: usize) {
        self.grid
            .with_mut(|grid| grid.pending = Some((index, Px::ZERO)));
    }

    /// Glides until the line of item `index` is the first that shows.
    pub fn animate_scroll_to_item(self, index: usize) {
        let to = self.grid.with(|grid| {
            (index < grid.cache.total_items)
                .then(|| grid.line_offset(index / grid.cache.slots_per_line.max(1)))
        });
        if let Some(to) = to {
            ScrollState::from(self).animate_scroll_to(to.max(Px::ZERO).to_f32());
        }
    }
}
