use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use crate::{
    CursorEventContent, MOUSE_POINTER_ID, NodeId, PxPosition, PxSize, cursor::PointerChange,
    modifier::OrderedModifierAction, time::Instant,
};

use super::{
    ComponentNodeMetaDatas, ComponentNodeTree, NodeRole, PointerDispatchPlan, PointerNodePlan,
    blocked_by_modal, bounds_hit_path, inside_own_clips, record_frame_stage,
    resolve_node_input_context,
};

#[cfg(any(
    target_os = "android",
    target_os = "ios",
    target_os = "macos",
    target_os = "windows",
    target_os = "linux"
))]
use crate::{PxRect, render_graph::PlatformViewInputBlocker};

const CELL_SIZE: f32 = 256.0;
const MAX_CELLS: usize = 256;

struct Entry {
    plan: Rc<PointerNodePlan>,
    order: Vec<usize>,
    #[cfg(any(
        target_os = "android",
        target_os = "ios",
        target_os = "macos",
        target_os = "windows",
        target_os = "linux"
    ))]
    bounds: PxRect,
    #[cfg(any(
        target_os = "android",
        target_os = "ios",
        target_os = "macos",
        target_os = "windows",
        target_os = "linux"
    ))]
    blocks_native_input: bool,
    coverage: Coverage,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct CellRange {
    min: (i32, i32),
    max: (i32, i32),
}

impl CellRange {
    fn contains(self, (x, y): (i32, i32)) -> bool {
        x >= self.min.0 && x <= self.max.0 && y >= self.min.1 && y <= self.max.1
    }

    fn iter(self) -> impl Iterator<Item = (i32, i32)> {
        (self.min.0..=self.max.0).flat_map(move |x| (self.min.1..=self.max.1).map(move |y| (x, y)))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Coverage {
    Hidden,
    Grid(CellRange),
    Oversized,
}

impl Coverage {
    fn contains(self, cell: (i32, i32)) -> bool {
        matches!(self, Self::Grid(range) if range.contains(cell))
    }
}

type HitCache = HashMap<(u32, u32), Rc<[NodeId]>>;

#[derive(Default)]
pub(super) struct PointerIndex {
    eligible: HashSet<NodeId>,
    entries: HashMap<NodeId, Entry>,
    cells: HashMap<(i32, i32), HashSet<NodeId>>,
    oversized: HashSet<NodeId>,
    pending: HashSet<NodeId>,
    hovered: Rc<[NodeId]>,
    changed: HashSet<NodeId>,
    removed: HashSet<NodeId>,
    hit_cache: RefCell<HitCache>,
    modal: Option<NodeId>,
    popups: Vec<NodeId>,
    pub(super) hit_candidates: Cell<u64>,
    grid_additions: usize,
    grid_removals: usize,
}

fn cell(position: PxPosition) -> (i32, i32) {
    (
        (position.x / CELL_SIZE).floor() as i32,
        (position.y / CELL_SIZE).floor() as i32,
    )
}

impl PointerIndex {
    pub(super) fn begin_dispatch(&mut self, modal: Option<NodeId>, popups: &[NodeId]) {
        self.modal = modal;
        self.popups.clear();
        self.popups.extend_from_slice(popups);
        self.hit_cache.borrow_mut().clear();
        self.hit_candidates.set(0);
    }

    /// Whether `position` lies outside `popup` and every popup it declares.
    pub(super) fn is_outside_popup(
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        popups: &[NodeId],
        popup: NodeId,
        position: PxPosition,
    ) -> bool {
        !popups.iter().any(|&candidate| {
            candidate.ancestors(tree).any(|id| id == popup)
                && popup_contains(metadatas, candidate, position)
        })
    }
}

fn popup_contains(metadatas: &ComponentNodeMetaDatas, popup: NodeId, position: PxPosition) -> bool {
    metadatas.get(&popup).is_some_and(|metadata| {
        metadata.abs_position.is_some()
            && metadata
                .local_to_window
                .zip(metadata.computed_data)
                .is_some_and(|(transform, size)| {
                    crate::FloatRect::from_position_size(
                        PxPosition::ZERO,
                        PxSize::new(size.width, size.height),
                    )
                    .contains(transform.inverse_point(position))
                })
    })
}

/// A trigger may wrap a clickable face, e.g. when it also owns a tooltip.
/// Stop at the layer boundary so a popup never inherits its anchor's state.
fn closed_trigger(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    node_id: NodeId,
) -> Option<NodeId> {
    for id in super::layer_ancestors(tree, node_id) {
        let Some(node) = metadatas
            .get(&id)
            .and_then(|metadata| metadata.accessibility.as_ref())
            .and_then(|node| node.extended())
        else {
            continue;
        };
        if node.disabled {
            return None;
        }
        if node.has_popup == Some(accesskit::HasPopup::Menu)
            && let Some(expanded) = node.expanded
        {
            return (!expanded).then_some(id);
        }
    }
    None
}

/// Only a closed, enabled menu trigger can receive a press through a menu.
/// It must still be reachable with the menu removed, e.g. a dialog behind
/// the menu continues to block the rest of the window.
fn can_switch_menu(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    popups: &[NodeId],
    menu: NodeId,
    node_id: NodeId,
) -> bool {
    if closed_trigger(tree, metadatas, node_id).is_none() {
        return false;
    }
    let beneath = popups.iter().rev().copied().find(|&id| {
        id != menu
            && tree[id]
                .get()
                .popup
                .as_ref()
                .is_some_and(|popup| popup.modal)
            && metadatas
                .get(&id)
                .is_some_and(|metadata| metadata.abs_position.is_some())
    });
    !blocked_by_modal(tree, beneath, node_id)
}

/// Whether the topmost popup under `position` hides `node_id`.
fn covered_by_popup(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    popups: &[NodeId],
    node_id: NodeId,
    position: PxPosition,
) -> bool {
    popups
        .iter()
        .rev()
        .find(|&&popup| popup_contains(metadatas, popup, position))
        .is_some_and(|&popup| !node_id.ancestors(tree).any(|id| id == popup))
}

/// How far beside something of `size` a finger still reaches it on each side, so that its press area is 48 dp.
pub(super) fn touch_padding(size: PxSize) -> PxPosition {
    let least = crate::Dp(48.0).to_pixels_f32();
    let beside = |length: crate::Px| ((least - length.to_f32()) / 2.0).max(0.0);
    PxPosition::from_f32_xy(beside(size.width), beside(size.height))
}

/// The squared distance of `local` to something of `size` that is small enough for a finger to reach from there.
fn touch_distance(size: PxSize, local: PxPosition) -> Option<f32> {
    let most = touch_padding(size);
    let beside = |at: f32, length: crate::Px| (-at).max(at - length.to_f32()).max(0.0);
    let (x, y) = (beside(local.x, size.width), beside(local.y, size.height));
    let extends = most.x > 0.0 || most.y > 0.0;
    (extends && x <= most.x && y <= most.y).then_some(x * x + y * y)
}

/// Whether a finger reaches `node_id` past the edge of a clip (`Some(true)`) or within all of them. Only what is small
/// itself can be reached past the edge of its clip.
pub(super) fn touch_passes_clips(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    node_id: NodeId,
    position: PxPosition,
) -> Option<bool> {
    let mut past = false;
    for metadata in super::layer_ancestors(tree, node_id).filter_map(|id| metadatas.get(&id)) {
        if inside_own_clips(metadata, position) {
            continue;
        }
        let local = metadata.local_to_window?.inverse_point(position);
        touch_distance(metadata.computed_data?.into(), local)?;
        past = true;
    }
    Some(past)
}

impl PointerIndex {
    pub(super) fn invalidate(
        &mut self,
        tree: &ComponentNodeTree,
        changed: &HashSet<NodeId>,
        removed: &HashSet<NodeId>,
    ) {
        self.changed.extend(
            changed
                .iter()
                .copied()
                .filter(|id| self.eligible.contains(id) || has_pointer_input(tree, *id)),
        );
        self.removed.extend(removed);
    }

    pub(super) fn update(
        &mut self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
    ) -> usize {
        self.grid_additions = 0;
        self.grid_removals = 0;
        let mut stage_timer =
            tracing::enabled!(target: "compost_ui::frame_cost", tracing::Level::DEBUG)
                .then(Instant::now);
        let removed = std::mem::take(&mut self.removed);
        let structural = std::mem::take(&mut self.changed);
        let geometry = &metadatas.geometry_changed;
        // Retire removals before registering current structural nodes.
        // A tree reset can reuse identities present in both journals.
        for &id in &removed {
            self.eligible.remove(&id);
            self.remove(id);
            self.pending.remove(&id);
        }
        if !removed.is_empty() && self.hovered.iter().any(|id| removed.contains(id)) {
            self.hovered = self
                .hovered
                .iter()
                .copied()
                .filter(|id| !removed.contains(id))
                .collect();
        }
        let mut updates = HashSet::default();
        for &id in &structural {
            if has_pointer_input(tree, id) {
                self.eligible.insert(id);
                updates.insert(id);
            } else if self.eligible.remove(&id) {
                self.remove(id);
            }
        }
        if self.eligible.len() < geometry.len() {
            updates.extend(
                self.eligible
                    .iter()
                    .filter(|id| geometry.contains(id))
                    .copied(),
            );
        } else {
            updates.extend(
                geometry
                    .iter()
                    .filter(|id| self.eligible.contains(id))
                    .copied(),
            );
        }
        if tracing::enabled!(target: "compost_ui::frame_cost", tracing::Level::TRACE) {
            let mut structural_nodes = HashMap::default();
            let mut stale = 0_usize;
            for &id in &structural {
                if let Some(node) = tree.get(id).filter(|node| !node.is_removed()) {
                    *structural_nodes
                        .entry(node.get().fn_name)
                        .or_insert(0_usize) += 1;
                } else {
                    stale += 1;
                }
            }
            tracing::trace!(
                target: "compost_ui::frame_cost",
                geometry = geometry.len(),
                structural = structural.len(),
                removed = removed.len(),
                stale,
                ?structural_nodes,
                "pointer_index_invalidations"
            );
        }
        record_frame_stage(&mut stage_timer, "pointer_invalidations");
        for &id in &updates {
            let Some(node) = tree.get(id).filter(|node| !node.is_removed()) else {
                self.remove(id);
                continue;
            };
            let node = node.get();
            if node.role != NodeRole::Layout {
                if self.entries.contains_key(&id) {
                    self.remove(id);
                }
                continue;
            }
            let raw_input = node.interaction().has_pointer_handlers();
            #[cfg(any(
                target_os = "android",
                target_os = "ios",
                target_os = "macos",
                target_os = "windows",
                target_os = "linux"
            ))]
            let blocks_native_input = raw_input || node.modifier.has_pointer_input();
            let Some(metadata) = metadatas.get(&id) else {
                self.remove(id);
                continue;
            };
            if !raw_input && metadata.input_transforms.is_none() {
                if self.entries.contains_key(&id) {
                    self.remove(id);
                }
                continue;
            }
            if metadata.abs_position.is_none() {
                self.remove(id);
                continue;
            }
            let previous = self.entries.remove(&id);
            let previous_coverage = previous
                .as_ref()
                .map_or(Coverage::Hidden, |entry| entry.coverage);
            let was_exposed = previous_coverage != Coverage::Hidden;
            let retained = previous.filter(|_| !structural.contains(&id));
            let (retained_plan, retained_order) = match retained {
                Some(entry) => (Some(entry.plan), Some(entry.order)),
                None => (None, None),
            };
            let Some(context) = resolve_node_input_context(tree, metadatas, id) else {
                self.update_coverage(id, previous_coverage, Coverage::Hidden);
                continue;
            };
            let plan = if let Some(mut plan) = retained_plan {
                Rc::make_mut(&mut plan).context = context;
                plan
            } else {
                Rc::new(PointerNodePlan {
                    context,
                    modifier: node.modifier.clone(),
                })
            };
            let context = &plan.context;
            let size = PxSize::new(
                context.node_computed_data.width,
                context.node_computed_data.height,
            );
            let mut bounds = raw_input.then(|| {
                context
                    .local_to_window
                    .map_rect(crate::FloatRect::from_position_size(PxPosition::ZERO, size))
                    .outward()
            });
            let mut position = context.base_abs_pos;
            let mut layouts = 0;
            for (index, action) in plan.modifier.ordered_actions().into_iter().enumerate() {
                if let Some(transform) = context
                    .input_transforms
                    .as_ref()
                    .and_then(|transforms| transforms.get(index))
                {
                    position = transform.translation();
                }
                match action {
                    OrderedModifierAction::Placement(placement) => {
                        if context.input_transforms.is_none() {
                            crate::work::record(
                                context.instance_logic_id,
                                crate::work::WorkPhase::Transform,
                                placement.node().diagnostic_name(),
                            );
                            position = placement.node().transform_position(position);
                        }
                    }
                    OrderedModifierAction::Cursor(_)
                    | OrderedModifierAction::FileDrop(_)
                    | OrderedModifierAction::PointerPreviewInput(_)
                    | OrderedModifierAction::PointerInput(_)
                    | OrderedModifierAction::PointerFinalInput(_) => {
                        let (at, size) = super::overflowing_reach(metadata, layouts)
                            .map_or((PxPosition::ZERO, size), |bounds| {
                                (bounds.position, bounds.size.into())
                            });
                        let rect = context
                            .local_to_window
                            .at(position)
                            .map_rect(crate::FloatRect::from_position_size(at, size))
                            .outward();
                        bounds = Some(bounds.map_or(rect, |bounds| bounds.union(&rect)));
                    }
                    OrderedModifierAction::Layout
                    | OrderedModifierAction::PointerCoordinatesLayout => layouts += 1,
                    _ => {}
                }
            }
            let Some(mut bounds) = bounds else {
                self.update_coverage(id, previous_coverage, Coverage::Hidden);
                continue;
            };
            let mut exposed = bounds.width.0 > 0 && bounds.height.0 > 0;
            if let Some(clip) = context.event_clip_rect {
                if let Some(clipped) = bounds.intersection(&clip) {
                    bounds = clipped;
                } else {
                    exposed = false;
                }
            }
            let min = cell(PxPosition::new(bounds.x, bounds.y));
            let max = cell(PxPosition::from_f32_xy(
                bounds.x.0 as f32 + bounds.width.0 as f32,
                bounds.y.0 as f32 + bounds.height.0 as f32,
            ));
            let width = (i64::from(max.0) - i64::from(min.0) + 1).max(0);
            let height = (i64::from(max.1) - i64::from(min.1) + 1).max(0);
            let coverage = if !exposed {
                Coverage::Hidden
            } else if width.saturating_mul(height) > MAX_CELLS as i64 {
                Coverage::Oversized
            } else {
                Coverage::Grid(CellRange { min, max })
            };
            self.update_coverage(id, previous_coverage, coverage);
            let path = retained_order.unwrap_or_else(|| super::layer_order_path(tree, id));
            self.entries.insert(
                id,
                Entry {
                    plan,
                    order: path,
                    #[cfg(any(
                        target_os = "android",
                        target_os = "ios",
                        target_os = "macos",
                        target_os = "windows",
                        target_os = "linux"
                    ))]
                    bounds,
                    #[cfg(any(
                        target_os = "android",
                        target_os = "ios",
                        target_os = "macos",
                        target_os = "windows",
                        target_os = "linux"
                    ))]
                    blocks_native_input,
                    coverage,
                },
            );
            if exposed || was_exposed || structural.contains(&id) {
                self.pending.insert(id);
            }
        }
        record_frame_stage(&mut stage_timer, "pointer_index");
        tracing::debug!(target: "compost_ui::frame_cost", additions = self.grid_additions, removals = self.grid_removals, "pointer_grid_changes");
        updates.len()
    }

    fn remove(&mut self, id: NodeId) -> Option<Entry> {
        let entry = self.entries.remove(&id);
        if let Some(entry) = &entry {
            self.update_coverage(id, entry.coverage, Coverage::Hidden);
        }
        self.oversized.remove(&id);
        entry
    }

    fn update_coverage(&mut self, id: NodeId, previous: Coverage, next: Coverage) {
        if previous == next {
            return;
        }
        if let Coverage::Grid(range) = previous {
            for cell in range.iter().filter(|&cell| !next.contains(cell)) {
                if let Some(nodes) = self.cells.get_mut(&cell) {
                    if nodes.remove(&id) {
                        self.grid_removals += 1;
                    }
                    if nodes.is_empty() {
                        self.cells.remove(&cell);
                    }
                }
            }
        }
        if let Coverage::Grid(range) = next {
            for cell in range.iter().filter(|&cell| !previous.contains(cell)) {
                if self.cells.entry(cell).or_default().insert(id) {
                    self.grid_additions += 1;
                }
            }
        }
        if previous == Coverage::Oversized {
            self.oversized.remove(&id);
        }
        if next == Coverage::Oversized {
            self.oversized.insert(id);
        }
    }

    fn hits(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        position: Option<PxPosition>,
    ) -> Rc<[NodeId]> {
        let Some(position) = position else {
            return Rc::from([]);
        };
        let key = (position.x.to_bits(), position.y.to_bits());
        if let Some(hits) = self.hit_cache.borrow().get(&key) {
            return Rc::clone(hits);
        }
        let menu = self.modal.filter(|&modal| {
            tree[modal]
                .get()
                .popup
                .as_ref()
                .is_some_and(|popup| popup.menu)
        });
        let mut beneath: Option<NodeId> = None;
        // Grid cells and `oversized` are disjoint sets of unique node IDs.
        let mut hits: Rc<[NodeId]> = self
            .cells
            .get(&cell(position))
            .into_iter()
            .flatten()
            .chain(&self.oversized)
            .copied()
            .filter(|&id| {
                self.hit_candidates.set(self.hit_candidates.get() + 1);
                if bounds_hit_path(id, tree, metadatas, position).is_none() {
                    return false;
                }
                if blocked_by_modal(tree, self.modal, id) {
                    // Pick the frontmost surface before checking for a trigger.
                    // Otherwise filtering away a scrim would expose the controls behind it.
                    if menu.is_some()
                        && beneath
                            .is_none_or(|old| self.entries[&old].order < self.entries[&id].order)
                    {
                        beneath = Some(id);
                    }
                    return false;
                }
                !covered_by_popup(tree, metadatas, &self.popups, id, position)
            })
            .collect();
        if hits.is_empty()
            && let (Some(menu), Some(id)) = (menu, beneath)
            && !covered_by_popup(tree, metadatas, &self.popups, id, position)
            && can_switch_menu(tree, metadatas, &self.popups, menu, id)
        {
            hits = self
                .path_to(tree, metadatas, id)
                .into_iter()
                .filter(|id| self.entries.contains_key(id))
                .collect();
        }
        self.hit_cache.borrow_mut().insert(key, Rc::clone(&hits));
        hits
    }

    /// Hover and extended touch areas must respect the same visible trigger as a press.
    pub(super) fn occluded(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        id: NodeId,
        position: PxPosition,
    ) -> bool {
        if blocked_by_modal(tree, self.modal, id) {
            return !self.hits(tree, metadatas, Some(position)).contains(&id);
        }
        covered_by_popup(tree, metadatas, &self.popups, id, position)
    }

    pub(super) fn sample_targets(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        position: Option<PxPosition>,
    ) -> Rc<[NodeId]> {
        self.hits(tree, metadatas, position)
    }

    pub(super) fn hit_path(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        position: Option<PxPosition>,
    ) -> Vec<NodeId> {
        self.topmost_hit(tree, metadatas, position)
            .map_or_else(Vec::new, |leaf| self.path_to(tree, metadatas, leaf))
    }

    fn topmost_hit(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        position: Option<PxPosition>,
    ) -> Option<NodeId> {
        self.hits(tree, metadatas, position)
            .iter()
            .copied()
            .max_by(|a, b| self.entries[a].order.cmp(&self.entries[b].order))
    }

    /// The path that `change` takes. A finger that goes down beside something small presses that, where nothing but
    /// what is around it lies under the finger.
    pub(super) fn press_path(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        position: Option<PxPosition>,
        change: &PointerChange,
    ) -> Vec<NodeId> {
        let mut leaf = self.topmost_hit(tree, metadatas, position);
        if let Some(position) = position
            && change.pointer_id != MOUSE_POINTER_ID
            && matches!(change.content, CursorEventContent::Pressed(_))
        {
            let mut near: Vec<_> = self
                .entries
                .iter()
                .filter_map(|(&id, entry)| {
                    let (past_clip, distance) = self.touches(tree, metadatas, id, position)?;
                    Some((id, past_clip, distance, &entry.order))
                })
                .collect();
            near.sort_unstable_by(|a, b| {
                (a.1.cmp(&b.1))
                    .then(a.2.total_cmp(&b.2))
                    .then_with(|| b.3.cmp(a.3))
            });
            // The nearest, then the nearest of what lies in that.
            while let Some(&(id, ..)) = near.iter().find(|(id, ..)| {
                leaf.is_none_or(|leaf| {
                    *id != leaf && super::layer_ancestors(tree, *id).any(|around| around == leaf)
                })
            }) {
                leaf = Some(id);
            }
        }
        leaf.map_or_else(Vec::new, |leaf| self.path_to(tree, metadatas, leaf))
    }

    /// Whether a finger at `position` reaches the node past a clip, and its squared distance from there.
    fn touches(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        id: NodeId,
        position: PxPosition,
    ) -> Option<(bool, f32)> {
        let metadata = metadatas.get(&id)?;
        let size: PxSize = metadata.computed_data?.into();
        if size.width.0 <= 0 || size.height.0 <= 0 {
            return None;
        }
        let node = tree.get(id)?.get();
        let transform = metadata.local_to_window?;
        let mut nearest = (node.interaction().has_pointer_handlers())
            .then(|| touch_distance(size, transform.inverse_point(position)))
            .flatten();
        super::node_handles_pointer_at_position(
            node,
            metadata.base_abs_position?,
            position,
            transform,
            metadata,
            |local, size| {
                let distance = touch_distance(size, local);
                nearest = match (nearest, distance) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                false
            },
        );
        let distance = nearest?;
        let in_popup = super::layer_ancestors(tree, id)
            .find(|&id| super::is_popup(tree, id))
            .is_none_or(|popup| popup_contains(metadatas, popup, position));
        if !in_popup || self.occluded(tree, metadatas, id, position) {
            return None;
        }
        Some((touch_passes_clips(tree, metadatas, id, position)?, distance))
    }

    fn path_to(
        &self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        leaf: NodeId,
    ) -> Vec<NodeId> {
        // A menu admits the other trigger itself, never a containing row
        // or scrollable surface that would otherwise receive the event.
        let trigger = blocked_by_modal(tree, self.modal, leaf)
            .then(|| closed_trigger(tree, metadatas, leaf))
            .flatten();
        let mut path: Vec<_> = super::layer_ancestors(tree, leaf)
            .filter(|id| {
                tree.get(*id)
                    .is_some_and(|node| node.get().role == NodeRole::Layout)
                    && metadatas
                        .get(id)
                        .is_some_and(|metadata| metadata.abs_position.is_some())
            })
            .collect();
        if let Some(trigger) = trigger
            && let Some(end) = path.iter().position(|&id| id == trigger)
        {
            path.truncate(end + 1);
        }
        path.reverse();
        path
    }

    #[cfg(any(
        target_os = "android",
        target_os = "ios",
        target_os = "macos",
        target_os = "windows",
        target_os = "linux"
    ))]
    pub(super) fn platform_view_input_blockers(
        &self,
        views: &[(u64, Vec<usize>)],
    ) -> Vec<PlatformViewInputBlocker> {
        views
            .iter()
            .flat_map(|(id, view_order)| {
                self.entries
                    .values()
                    .filter(move |entry| {
                        entry.blocks_native_input
                            && entry.coverage != Coverage::Hidden
                            && entry.order.as_slice() >= view_order.as_slice()
                    })
                    .map(move |entry| PlatformViewInputBlocker {
                        id: *id,
                        bounds: entry.bounds,
                    })
            })
            .collect()
    }

    pub(super) fn has_pending_dispatch(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(super) fn plan(
        &mut self,
        tree: &ComponentNodeTree,
        metadatas: &ComponentNodeMetaDatas,
        position: Option<PxPosition>,
        paths: impl Iterator<Item = NodeId>,
    ) -> PointerDispatchPlan {
        let hovered = self.hits(tree, metadatas, position);
        let mut selected = std::mem::take(&mut self.pending);
        let previous_hovered = std::mem::replace(&mut self.hovered, Rc::clone(&hovered));
        selected.extend(previous_hovered.iter().copied());
        selected.extend(hovered.iter().copied());
        selected.extend(paths);
        let mut preorder: Vec<_> = selected
            .into_iter()
            .filter(|id| self.entries.contains_key(id))
            .collect();
        preorder.sort_unstable_by(|a, b| self.entries[a].order.cmp(&self.entries[b].order));
        PointerDispatchPlan {
            postorder: preorder.iter().rev().copied().collect(),
            nodes: preorder
                .iter()
                .map(|id| (*id, self.entries[id].plan.clone()))
                .collect(),
            preorder,
        }
    }
}

fn has_pointer_input(tree: &ComponentNodeTree, id: NodeId) -> bool {
    tree.get(id)
        .filter(|node| !node.is_removed())
        .is_some_and(|node| {
            let node = node.get();
            node.role == NodeRole::Layout
                && (node.interaction().has_pointer_handlers() || node.modifier.has_pointer_input())
        })
}

#[cfg(test)]
mod tests {

    use crate::{
        ComputedData, Constraint, CursorEventContent, LayoutResult, Modifier, Px, PxPosition,
        State, compost,
        layout::{MeasureScope, layout},
        modifier::{LayoutPolicy, PlacementModifierNode, PointerInputModifierNode},
        remember,
        runtime::CompostRuntime,
        testing::UiTest,
    };

    #[derive(Clone, PartialEq)]
    struct InnerPointerSpace(State<PxPosition>);

    impl crate::LayoutModifier for InnerPointerSpace {
        fn measure(
            &self,
            input: &crate::LayoutModifierInput<'_>,
            child: &mut dyn crate::LayoutModifierChild,
        ) -> Result<LayoutResult, crate::MeasurementError> {
            child.measure(&Constraint::NONE)?;
            child.place(input.placement(|| self.0.get()));
            Ok(LayoutResult::new(ComputedData {
                width: Px(80),
                height: Px(80),
            }))
        }

        fn pointer_coordinates_in_child(&self) -> bool {
            true
        }
    }

    type PointerSamples = crate::testing::TestProbe<Vec<(bool, PxPosition)>>;

    struct RecordPointerMove(bool, PointerSamples);

    impl PointerInputModifierNode for RecordPointerMove {
        fn on_pointer_input(&self, input: crate::PointerInput<'_>) {
            if let Some(position) = input.cursor_position_rel
                && input
                    .pointer_changes
                    .iter()
                    .any(|change| matches!(change.content, CursorEventContent::Moved(_)))
            {
                self.1.with_mut(|samples| samples.push((self.0, position)));
            }
        }
    }

    #[derive(Clone, PartialEq)]
    struct PointerBox;

    impl LayoutPolicy for PointerBox {
        fn measure(
            &self,
            _: &mut MeasureScope<'_>,
        ) -> Result<LayoutResult, crate::MeasurementError> {
            Ok(LayoutResult::new(ComputedData {
                width: Px(80),
                height: Px(160),
            }))
        }
    }

    #[compost]
    fn pointer_coordinate_fixture(
        changes: PointerSamples,
        offset: crate::testing::TestProbe<Option<State<PxPosition>>>,
    ) {
        let position = remember(|| PxPosition::ZERO);
        offset.set(Some(position));
        layout(PointerBox).modifier(
            Modifier::new()
                .push_pointer_input(RecordPointerMove(false, changes.clone()))
                .push_layout(InnerPointerSpace(position))
                .push_pointer_input(RecordPointerMove(true, changes)),
        );
    }

    #[test]
    fn stationary_pointer_refreshes_when_an_inner_modifier_moves() {
        let changes = PointerSamples::default();
        let offset = crate::testing::TestProbe::default();
        let mut ui = UiTest::new()
            .viewport(80, 80)
            .content(|| pointer_coordinate_fixture(changes.clone(), offset.clone()));
        ui.frame();

        let cursor = PxPosition::new(Px(40), Px(30));
        ui.pointer_move(crate::MOUSE_POINTER_ID, cursor);
        ui.frame();
        let mut initial = changes.get();
        initial.sort_by_key(|sample| sample.0);
        assert_eq!(initial, [(false, cursor), (true, cursor)]);

        changes.set(Vec::new());
        ui.frames(2);
        assert_eq!(ui.diagnostics().pointer_nodes_dispatched, 0);
        assert!(changes.get().is_empty());
        ui.run(|| offset.get().unwrap().set(PxPosition::new(Px(0), Px(-20))));
        ui.frames(3);
        let mut moving = changes.get();
        moving.sort_by_key(|sample| sample.0);
        assert_eq!(
            moving,
            [(false, cursor), (true, PxPosition::new(Px(40), Px(50)))]
        );
    }

    #[compost]
    fn hover_target(overlay: bool, changes: PointerSamples) {
        layout(PointerBox)
            .modifier(Modifier::new().push_pointer_input(RecordPointerMove(overlay, changes)));
    }

    #[compost]
    fn hover_replacement_fixture(
        changes: PointerSamples,
        toggle: crate::testing::TestProbe<Option<State<bool>>>,
    ) {
        let overlay = remember(|| true);
        toggle.set(Some(overlay));
        layout(crate::layout::Stack).child(move || {
            hover_target(false, changes.clone());
            if overlay.get() {
                hover_target(true, changes.clone());
            }
        });
    }

    #[test]
    fn stationary_pointer_refreshes_the_new_hover_target_after_removal() {
        let changes = PointerSamples::default();
        let toggle = crate::testing::TestProbe::default();
        let mut ui = UiTest::new()
            .viewport(80, 160)
            .content(|| hover_replacement_fixture(changes.clone(), toggle.clone()));
        ui.frame();

        let position = PxPosition::new(Px(40), Px(30));
        ui.pointer_move(crate::MOUSE_POINTER_ID, position);
        ui.frame();
        assert_eq!(changes.get(), [(true, position)]);

        changes.set(Vec::new());
        ui.run(|| toggle.get().unwrap().set(false));
        ui.frames(3);
        assert_eq!(changes.get(), [(false, position)]);
    }

    type PointerPasses = crate::testing::TestProbe<Vec<(bool, crate::PointerEventPass)>>;

    fn log_pointer_passes(modifier: Modifier, inner: bool, passes: PointerPasses) -> Modifier {
        modifier.pointer_input(inner, move |mut scope| {
            let passes = passes.clone();
            async move {
                loop {
                    for pass in [
                        crate::PointerEventPass::Initial,
                        crate::PointerEventPass::Main,
                        crate::PointerEventPass::Final,
                    ] {
                        let event = scope.await_pointer_event(pass).await;
                        if event.is_cancelled() {
                            return;
                        }
                        if event
                            .changes
                            .iter()
                            .any(|change| matches!(change.content, CursorEventContent::Pressed(_)))
                        {
                            passes.with_mut(|entries| entries.push((inner, pass)));
                        }
                    }
                }
            }
        })
    }

    #[compost]
    fn adjacent_pointer_fixture(passes: PointerPasses) {
        let outer = log_pointer_passes(Modifier::new(), false, passes.clone());
        layout(PointerBox).modifier(log_pointer_passes(outer, true, passes));
    }

    #[test]
    fn adjacent_pointer_modifiers_receive_main_in_reverse_order() {
        use crate::PointerEventPass::{Final, Initial, Main};

        let passes = PointerPasses::default();
        let mut ui = UiTest::new()
            .viewport(80, 80)
            .content(|| adjacent_pointer_fixture(passes.clone()));
        ui.frame();
        ui.pointer_press(
            crate::MOUSE_POINTER_ID,
            PxPosition::new(Px(40), Px(30)),
            crate::PressKeyEventType::Left,
        );
        ui.frame();
        assert_eq!(
            passes.get(),
            [
                (false, Initial),
                (true, Initial),
                (true, Main),
                (false, Main),
                (false, Final),
                (true, Final),
            ]
        );
    }

    #[derive(Clone, Default, PartialEq)]
    struct PointerProbe {
        position: crate::testing::TestProbe<Option<State<PxPosition>>>,
        size: crate::testing::TestProbe<Option<State<ComputedData>>>,
        placed: crate::testing::TestProbe<Option<State<bool>>>,
        rebuild: crate::testing::TestProbe<Option<State<bool>>>,
        observed_handler: crate::testing::TestProbe<bool>,
    }

    #[derive(Clone, PartialEq)]
    struct Canvas(State<bool>);

    impl LayoutPolicy for Canvas {
        fn measure(
            &self,
            scope: &mut MeasureScope<'_>,
        ) -> Result<LayoutResult, crate::MeasurementError> {
            let child = scope.children()[0].measure(scope, &Constraint::NONE)?;
            let mut result = LayoutResult::new(ComputedData {
                width: Px(8000),
                height: Px(8000),
            });
            if self.0.get() {
                result.place_child(child, PxPosition::ZERO);
            }
            Ok(result)
        }
    }

    #[derive(Clone, PartialEq)]
    struct ControlSize(State<ComputedData>);

    impl LayoutPolicy for ControlSize {
        fn measure(
            &self,
            _: &mut MeasureScope<'_>,
        ) -> Result<LayoutResult, crate::MeasurementError> {
            Ok(LayoutResult::new(self.0.get()))
        }
    }

    #[derive(PartialEq)]
    struct Position(State<PxPosition>);

    impl PlacementModifierNode for Position {
        fn transform_position(&self, position: PxPosition) -> PxPosition {
            position + self.0.get()
        }
    }

    struct Input(bool, crate::testing::TestProbe<bool>);

    impl PointerInputModifierNode for Input {
        fn on_pointer_input(&self, input: crate::PointerInput<'_>) {
            if input.pass == crate::PointerEventPass::Main {
                self.1.set(self.0);
            }
        }
    }

    #[compost]
    fn moving_control(probe: PointerProbe) {
        let position = remember(|| PxPosition::new(Px(10), Px(10)));
        let size = remember(|| ComputedData {
            width: Px(20),
            height: Px(20),
        });
        let placed = remember(|| true);
        let rebuild = remember(|| false);
        probe.position.set(Some(position));
        probe.size.set(Some(size));
        probe.placed.set(Some(placed));
        probe.rebuild.set(Some(rebuild));
        let generation = rebuild.get();
        crate::layout::layout(Canvas(placed)).child(move || {
            crate::layout::layout(ControlSize(size)).modifier(
                Modifier::new()
                    .push_placement(Position(position))
                    .push_pointer_input(Input(generation, probe.observed_handler.clone())),
            );
        });
    }

    #[derive(Clone, Default, PartialEq)]
    struct AsyncPointerProbe {
        detector_starts: crate::testing::TestProbe<usize>,
        pressed: crate::testing::TestProbe<bool>,
        consumed: crate::testing::TestProbe<bool>,
        parent_pressed: crate::testing::TestProbe<bool>,
        released: crate::testing::TestProbe<Vec<CursorEventContent>>,
        navigation: crate::testing::TestProbe<Vec<CursorEventContent>>,
    }

    #[compost]
    fn async_pointer_control(probe: AsyncPointerProbe) {
        let size = crate::remember(|| ComputedData {
            width: Px(80),
            height: Px(80),
        });
        let navigation = probe.navigation.clone();
        let parent_pressed = probe.parent_pressed.clone();
        let parent = Modifier::new().pointer_input_once(move |mut scope| {
            let parent_pressed = parent_pressed.clone();
            async move {
                if scope
                    .await_first_down(
                        crate::PointerEventPass::Main,
                        Some(crate::PressKeyEventType::Left),
                        crate::DownRequirement::Unconsumed,
                    )
                    .await
                    .is_some()
                {
                    parent_pressed.set(true);
                }
            }
        });
        layout(ControlSize(size)).modifier(
            parent
                .pointer_input_once(move |mut scope| {
                    let probe = probe.clone();
                    async move {
                        probe.detector_starts.with_mut(|count| *count += 1);
                        loop {
                            let Some(mut down) = scope
                                .await_first_down(
                                    crate::PointerEventPass::Main,
                                    Some(crate::PressKeyEventType::Left),
                                    crate::DownRequirement::Unconsumed,
                                )
                                .await
                            else {
                                return;
                            };
                            probe.pressed.set(true);
                            let consumed = down.change.is_consumed();
                            down.change.consume();
                            probe.consumed.set(!consumed && down.change.is_consumed());
                            match scope
                                .wait_for_up_or_cancellation(
                                    crate::PointerEventPass::Main,
                                    down.change.pointer_id,
                                )
                                .await
                            {
                                crate::GestureEnd::Released(up) => {
                                    probe
                                        .released
                                        .with_mut(|releases| releases.push(up.content));
                                }
                                crate::GestureEnd::Cancelled => return,
                            }
                        }
                    }
                })
                .pointer_input_once(move |mut scope| {
                    let navigation = navigation.clone();
                    async move {
                        loop {
                            let event = scope
                                .await_pointer_event(crate::PointerEventPass::Initial)
                                .await;
                            if event.is_cancelled() {
                                return;
                            }
                            for change in event.changes {
                                if change.content.is_navigation_button() {
                                    navigation.with_mut(|events| events.push(change.content));
                                }
                            }
                        }
                    }
                }),
        );
    }

    #[test]
    fn asynchronous_pointer_detector_runs_in_the_current_pass_and_consumes_live_input() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let probe = AsyncPointerProbe::default();
        let mut session = UiTest::new()
            .content(|| async_pointer_control(probe.clone()))
            .viewport(80, 80);
        session.frame();
        session.pointer_press(
            crate::MOUSE_POINTER_ID,
            PxPosition::new(Px(20), Px(20)),
            crate::PressKeyEventType::Left,
        );
        session.frame();
        assert!(probe.pressed.get());
        assert!(probe.consumed.get());
        assert!(!probe.parent_pressed.get());
    }

    #[test]
    fn mouse_navigation_dispatch_preserves_a_held_primary_gesture() {
        use crate::{
            PressKeyEventType::{Back, Forward, Left},
            winit::event::{ElementState, MouseButton},
        };

        let probe = AsyncPointerProbe::default();
        let mut session = UiTest::new()
            .content(|| async_pointer_control(probe.clone()))
            .viewport(120, 80);
        let inside = PxPosition::new(Px(20), Px(20));
        let outside = PxPosition::new(Px(100), Px(20));
        let pointer = crate::MOUSE_POINTER_ID;
        session.frame();
        session.pointer_press(pointer, inside, Left);
        for (physical, button) in [(MouseButton::Back, Back), (MouseButton::Forward, Forward)] {
            assert_eq!(
                CursorEventContent::from_press_event(ElementState::Pressed, physical),
                Some(CursorEventContent::Pressed(button)),
            );
            assert_eq!(
                CursorEventContent::from_press_event(ElementState::Released, physical),
                Some(CursorEventContent::Released(button)),
            );
            session.pointer_press(pointer, inside, button);
            session.pointer_release(pointer, inside, button);
        }
        session.frame();
        assert_eq!(
            probe.navigation.get(),
            vec![
                CursorEventContent::Pressed(Back),
                CursorEventContent::Released(Back),
                CursorEventContent::Pressed(Forward),
                CursorEventContent::Released(Forward),
            ],
        );
        assert!(probe.released.get().is_empty());

        session.pointer_release(pointer, outside, Left);
        session.frame();
        assert_eq!(
            probe.released.get(),
            vec![CursorEventContent::Released(Left)]
        );
    }

    #[test]
    fn density_recomposition_keeps_pointer_targets_and_detectors_live() {
        let probe = AsyncPointerProbe::default();
        let mut session = UiTest::new()
            .content(|| async_pointer_control(probe.clone()))
            .viewport(160, 160)
            .scale_factor(2.625);
        let position = PxPosition::new(Px(20), Px(20));
        session.frame();
        session.click_at(position);
        assert!(probe.pressed.get());

        for density in [2.375, 2.625] {
            session.run(|| crate::dp::set_scale_factor(density));
            session.frame();
            probe.pressed.set(false);
            probe.consumed.set(false);
            session.click_at(position);
            assert!(probe.pressed.get(), "no press at density {density}");
            assert!(probe.consumed.get(), "press was not consumed at {density}");
            assert!(!probe.parent_pressed.get());
            assert_eq!(probe.detector_starts.get(), 1);
        }
    }

    #[compost]
    fn removable_pointer_detector(
        attachment: crate::testing::TestProbe<Option<State<bool>>>,
        cancelled: crate::testing::TestProbe<bool>,
    ) {
        struct ObserveCancellation(crate::testing::TestProbe<bool>);

        impl Drop for ObserveCancellation {
            fn drop(&mut self) {
                self.0.set(true);
            }
        }

        let attached = remember(|| true);
        attachment.set(Some(attached));
        let size = remember(|| ComputedData {
            width: Px(80),
            height: Px(80),
        });
        let modifier = if attached.get() {
            Modifier::new().pointer_input_once(move |_| {
                let cancellation = ObserveCancellation(cancelled.clone());
                async move {
                    let _cancellation = cancellation;
                    std::future::pending::<()>().await;
                }
            })
        } else {
            Modifier::new()
        };
        layout(ControlSize(size)).modifier(modifier);
    }

    #[test]
    fn removing_pointer_modifier_cancels_its_detector_without_unmounting_layout() {
        let attachment = crate::testing::TestProbe::default();
        let cancelled = crate::testing::TestProbe::default();
        let mut session = UiTest::new()
            .viewport(80, 80)
            .content(|| removable_pointer_detector(attachment.clone(), cancelled.clone()));
        session.frames(2);
        assert!(!cancelled.get());
        attachment.get().unwrap().set(false);
        session.frames(1);
        assert!(cancelled.get());
    }

    #[test]
    fn a_finger_reaches_past_the_clip_of_what_is_small_only() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let probe = PointerProbe::default();
        let mut session = UiTest::new()
            .content(|| moving_control(probe.clone()))
            .viewport(8100, 8000);
        session.frame();
        let position = probe.position.get().expect("the control was built");
        position.set(PxPosition::new(Px(7975), Px(10)));
        session.frame();
        let (target, canvas) = CompostRuntime::with(|runtime| {
            let tree = &runtime.component_tree;
            let target = *(tree.pointer_index.eligible.iter().next()).expect("the control");
            let canvas = super::super::geometry_parent(tree.tree(), target).expect("its parent");
            (target, canvas)
        });
        for (clip, reached) in [(target, true), (canvas, false)] {
            CompostRuntime::with_mut(|runtime| {
                let metadatas = &mut runtime.component_tree.metadatas;
                metadatas.entry_or_default(clip).clips_children = true;
                metadatas.mark_geometry_dirty(clip);
            });
            session.frame();
            let touched = CompostRuntime::with(|runtime| {
                let tree = &runtime.component_tree;
                let at = PxPosition::new(Px(8005), Px(20));
                (tree.pointer_index).touches(tree.tree(), tree.metadatas(), target, at)
            });
            assert_eq!(touched, reached.then_some((true, 100.0)));
        }
    }

    #[test]
    fn pointer_grid_reuses_overlapping_cells_and_updates_hits_across_visibility_and_size_changes() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let probe = PointerProbe::default();
        let mut session = UiTest::new()
            .content(|| moving_control(probe.clone()))
            .viewport(8000, 8000);
        session.frame();
        let target = CompostRuntime::with(|runtime| {
            let index = &runtime.component_tree.pointer_index;
            assert_eq!(index.eligible.len(), 1);
            *index
                .eligible
                .iter()
                .next()
                .expect("test fixture value is present")
        });
        let check = |additions, removals, hit: PxPosition, expected| {
            CompostRuntime::with(|runtime| {
                let tree = &runtime.component_tree;
                let index = &tree.pointer_index;
                assert_eq!(
                    (index.grid_additions, index.grid_removals),
                    (additions, removals)
                );
                assert_eq!(
                    index
                        .sample_targets(tree.tree(), tree.metadatas(), Some(hit))
                        .contains(&target),
                    expected
                );
            });
        };
        check(1, 0, PxPosition::new(Px(15), Px(15)), true);
        let position = probe.position.get().expect("test fixture entry exists");
        position.set(PxPosition::new(Px(40), Px(10)));
        session.frames(1);
        check(0, 0, PxPosition::new(Px(15), Px(15)), false);
        check(0, 0, PxPosition::new(Px(45), Px(15)), true);
        position.set(PxPosition::new(Px(250), Px(10)));
        session.frames(1);
        check(1, 0, PxPosition::new(Px(265), Px(15)), true);
        position.set(PxPosition::new(Px(270), Px(10)));
        session.frames(1);
        check(0, 1, PxPosition::new(Px(265), Px(15)), false);
        check(0, 1, PxPosition::new(Px(275), Px(15)), true);

        let placed = probe.placed.get().expect("test fixture entry exists");
        placed.set(false);
        session.frames(1);
        check(0, 1, PxPosition::new(Px(275), Px(15)), false);
        placed.set(true);
        session.frames(1);
        check(1, 0, PxPosition::new(Px(275), Px(15)), true);

        let size = probe.size.get().expect("test fixture entry exists");
        size.set(ComputedData {
            width: Px(5000),
            height: Px(5000),
        });
        session.frames(1);
        check(0, 1, PxPosition::new(Px(500), Px(500)), true);
        size.set(ComputedData {
            width: Px(20),
            height: Px(20),
        });
        session.frames(1);
        check(1, 0, PxPosition::new(Px(500), Px(500)), false);
        check(1, 0, PxPosition::new(Px(275), Px(15)), true);

        CompostRuntime::with_mut(|runtime| {
            let tree = &mut runtime.component_tree;
            let canvas = super::super::geometry_parent(tree.tree(), target)
                .expect("test fixture value is present");
            tree.metadatas.entry_or_default(canvas).clips_children = true;
            tree.metadatas.mark_geometry_dirty(canvas);
        });
        position.set(PxPosition::new(Px(8100), Px(10)));
        session.frames(1);
        check(0, 1, PxPosition::new(Px(8105), Px(15)), false);
        CompostRuntime::with(|runtime| {
            assert!(
                runtime
                    .component_tree
                    .pointer_index
                    .entries
                    .contains_key(&target)
            );
        });
        position.set(PxPosition::new(Px(270), Px(10)));
        session.frames(1);
        check(1, 0, PxPosition::new(Px(275), Px(15)), true);
        session.frames(1);
        check(0, 0, PxPosition::new(Px(275), Px(15)), true);

        probe.observed_handler.set(false);
        probe
            .rebuild
            .get()
            .expect("test fixture entry exists")
            .set(true);
        session.frames(1);
        assert!(
            probe.observed_handler.get(),
            "replay must replace the cached input handler"
        );
        CompostRuntime::with(|runtime| {
            let tree = &runtime.component_tree;
            let current = *tree
                .pointer_index
                .eligible
                .iter()
                .next()
                .expect("test fixture value is present");
            assert!(
                tree.pointer_index
                    .sample_targets(
                        tree.tree(),
                        tree.metadatas(),
                        Some(PxPosition::new(Px(275), Px(15)))
                    )
                    .contains(&current)
            );
        });
    }
}
