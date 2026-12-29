mod calls;
mod constraint;
mod node;
mod node_map;
mod pointer;
mod replay;
mod scene;

use std::{
    cell::{Cell, RefCell},
    collections::{BinaryHeap, VecDeque},
    num::NonZero,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use smallvec::SmallVec;
use tracing::{debug, warn};

use crate::{
    NodeId, Px, PxRect,
    clipboard::{self, ClipboardInput, ClipboardResponse, QueuedClipboardAction},
    cursor::{CursorEventContent, MOUSE_POINTER_ID, PointerChange},
    focus::{
        FocusDirection, FocusHandleId, FocusOwner, FocusState, PendingFocusCallbackInvocation,
        bind_focus_owner,
    },
    keyboard_state::QueuedInput,
    layout::{LayoutPolicyHandle, LayoutResult, RenderInput},
    modifier::{
        DrawModifierContent, DrawModifierContext, Modifier, ModifierChanges, OrderedModifierAction,
        PointerInputModifierNode,
    },
    px::{PxPosition, PxSize},
    render_graph::RenderGraph,
    runtime::{
        CompostRuntime, LayoutDirtyNodes, RuntimePhase, StructureReconcileResult,
        push_current_component_instance_key, push_current_node_with_instance_logic_id, push_phase,
    },
    time::Instant,
};

pub use constraint::{AxisConstraint, Constraint, ParentConstraint};
pub use node::{
    ComputedData, GloballyPositionedHandler, ImeInput, ImeRequest, ImeSession, KeyboardInput,
    MeasurementError, PointerEventPass, PointerInput, PointerInputHandlerFn,
};

pub(crate) use calls::{CallId, EmittedNode, SnapshotUpdate};
pub(crate) use node::{
    ComponentNode, ComponentNodeMetaData, ComponentNodeMetaDatas, ComponentNodeTree, NodeRole,
    PositionObserver, WindowDragRequest, WindowRequests, direct_layout_children, measure_node,
    sibling_index,
};
pub(crate) use scene::SceneRope;

#[cfg(feature = "profiling")]
use crate::profiler::{NodeMeta, Phase as ProfilerPhase, ScopeGuard as ProfilerScopeGuard};

#[derive(Clone)]
pub(crate) struct LayoutSnapshotEntry {
    pub constraint_key: Constraint,
    pub consumed_insets: crate::Insets,
    children: node::CachedLayoutChildren,
    pub layout_result: LayoutResult,
    pub base_placements: Option<Arc<[(u64, PxPosition)]>>,
    pub base_text_baselines: crate::layout::TextBaselines,
    pub intrinsic_dependencies: bool,
    pub draw_layout: NodeDrawLayout,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DrawLayoutBounds {
    pub position: PxPosition,
    pub size: ComputedData,
}

#[derive(Clone, PartialEq)]
pub(crate) struct NodeDrawLayout {
    // Cached frames share immutable layer bounds instead of allocating a copy
    // for every restored node.
    pub layers: Option<Arc<[Option<DrawLayoutBounds>]>>,
    pub base_constraint: Constraint,
    pub base_size: ComputedData,
    pub baseline_origin: Option<Px>,
}

impl Default for NodeDrawLayout {
    fn default() -> Self {
        Self {
            layers: None,
            base_constraint: Constraint::NONE,
            base_size: ComputedData::ZERO,
            baseline_origin: Some(Px::ZERO),
        }
    }
}

impl NodeDrawLayout {
    /// What lies inside the first `count` layout modifiers, where they place it.
    fn bounds_inside(&self, count: usize) -> Option<DrawLayoutBounds> {
        let inner = count.checked_sub(1)?;
        self.layers.as_deref()?.get(inner).copied().flatten()
    }

    fn content_bounds(&self) -> Option<DrawLayoutBounds> {
        self.layers
            .as_deref()
            .and_then(|layers| layers.last())
            .copied()
            .unwrap_or(Some(DrawLayoutBounds {
                position: PxPosition::ZERO,
                size: self.base_size,
            }))
    }
}

#[derive(Default)]
pub(crate) struct LayoutSnapshotMap {
    entries: HashMap<u64, Arc<LayoutSnapshotEntry>>,
    deferred: HashMap<u64, DeferredLayoutInvalidation>,
}

#[derive(Clone, Default)]
pub(crate) struct DeferredLayoutInvalidation {
    pub measure: bool,
    pub placement: bool,
    pub children: HashSet<u64>,
}

impl LayoutSnapshotMap {
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.deferred.clear();
    }

    pub(crate) fn remove(&mut self, instance_key: &u64) -> Option<Arc<LayoutSnapshotEntry>> {
        self.deferred.remove(instance_key);
        self.entries.remove(instance_key)
    }

    pub(crate) fn insert(
        &mut self,
        instance_key: u64,
        entry: LayoutSnapshotEntry,
    ) -> Option<Arc<LayoutSnapshotEntry>> {
        self.deferred.remove(&instance_key);
        self.entries.insert(instance_key, Arc::new(entry))
    }

    pub(crate) fn get_cloned(&self, instance_key: &u64) -> Option<Arc<LayoutSnapshotEntry>> {
        self.entries.get(instance_key).cloned()
    }
}

pub(crate) fn nearest_replay_boundary_instance_key(
    node_id: NodeId,
    tree: &ComponentNodeTree,
) -> u64 {
    tree.get(node_id).map_or(0, |node| node.get().instance_key)
}

pub(crate) fn clear_layout_snapshots() {
    CompostRuntime::with_mut(|runtime| {
        runtime.component_tree.clear_layout_snapshots();
    });
}

pub(crate) fn flush_pending_globally_positioned_callbacks() {
    if CompostRuntime::with(|runtime| runtime.component_tree.constraint_input.is_some()) {
        return;
    }
    let invocations = CompostRuntime::with_mut(|runtime| {
        runtime
            .component_tree
            .take_pending_globally_positioned_invocations()
    });
    for (handler, rect) in invocations {
        handler.call(rect);
    }
    CompostRuntime::with_mut(|runtime| runtime.component_tree.focus_owner_mut().finish_layout());
}

/// What a parent asks of its content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChildQuery {
    /// A measurement whose result can be placed.
    Measure,
    /// The natural size, with nothing particular asked of either axis.
    Natural,
    /// The least height the content needs at a width.
    MinHeight,
    /// The least width the content needs, its text broken wherever it may be.
    MinWidth,
    /// The width the content takes where nothing limits it.
    MaxWidth,
}

#[derive(Clone, Copy)]
pub(crate) struct LayoutContext<'a> {
    pub consumed_insets: &'a Cell<crate::Insets>,
    pub state_reader_instance_key: Option<u64>,
    snapshots: *mut LayoutSnapshotMap,
    dirty_paths: Option<&'a HashMap<NodeId, DirtyLayoutPath>>,
    diagnostics: *mut LayoutDiagnosticsCollector,
    pub query: ChildQuery,
    constraint_slots: Option<&'a RefCell<ConstraintSlots>>,
}

type ConstraintSlots = HashMap<crate::State<Option<Constraint>>, (u64, Constraint)>;

struct DirtyLayoutPath {
    measure: bool,
    placement: bool,
    children: SmallVec<[NodeId; 1]>,
}

#[cfg_attr(not(feature = "profiling"), allow(dead_code))]
#[derive(Clone, Copy, Debug, Default)]
/// Work counts collected while laying out a frame in a headless UI test.
pub struct LayoutFrameDiagnostics {
    /// Nodes whose window geometry changed.
    pub geometry_nodes_updated: u64,
    /// Nodes visited while resolving window geometry.
    pub geometry_nodes_visited: u64,
    /// Child measurements checked for invalidation.
    pub measure_dirty_children_checked: u64,
    /// Nodes whose pointer state was updated.
    pub pointer_nodes_updated: u64,
    /// Nodes receiving pointer dispatch.
    pub pointer_nodes_dispatched: u64,
    /// Nodes considered during pointer hit testing.
    pub pointer_hit_test_candidates: u64,
    /// Nodes whose paint commands were recorded.
    pub paint_nodes_recorded: u64,
    /// Nodes whose retained scene drawing changed.
    pub scene_nodes_updated: u64,
    /// Accessibility nodes whose published data changed.
    pub accessibility_nodes_updated: u64,
    /// Nodes changed by component parameters.
    pub dirty_nodes_param: u64,
    /// Nodes changed by tree structure.
    pub dirty_nodes_structural: u64,
    /// Dirty nodes together with their affected ancestors.
    pub dirty_nodes_with_ancestors: u64,
    /// Time spent finding affected layout ancestors, in nanoseconds.
    pub dirty_expand_ns: u64,
    /// Calls made to the layout measurement entry point.
    pub measure_node_calls: u64,
    /// Measurements skipped because the subtree was unchanged.
    pub cache_hits_direct: u64,
    /// Measurements reused after checking descendant changes.
    pub cache_hits_boundary: u64,
    /// Measurements without a reusable prior result.
    pub cache_miss_no_entry: u64,
    /// Measurements invalidated by changed constraints.
    pub cache_miss_constraint: u64,
    /// Measurements invalidated by changed node inputs.
    pub cache_miss_dirty_self: u64,
    /// Measurements invalidated by child size dependencies.
    pub cache_miss_child_size: u64,
    /// Measured or repositioned results stored for reuse.
    pub cache_store_count: u64,
    /// Results discarded because their commands cannot be reused.
    pub cache_drop_non_cacheable_count: u64,
}

impl LayoutFrameDiagnostics {
    pub(crate) fn accumulate_pass(&mut self, pass: Self) {
        self.geometry_nodes_updated += pass.geometry_nodes_updated;
        self.geometry_nodes_visited += pass.geometry_nodes_visited;
        self.measure_dirty_children_checked += pass.measure_dirty_children_checked;
        self.pointer_nodes_updated += pass.pointer_nodes_updated;
        // Pointer selection is already deduplicated across the frame.
        self.pointer_nodes_dispatched = pass.pointer_nodes_dispatched;
        self.pointer_hit_test_candidates += pass.pointer_hit_test_candidates;
        self.paint_nodes_recorded += pass.paint_nodes_recorded;
        self.scene_nodes_updated += pass.scene_nodes_updated;
        self.accessibility_nodes_updated += pass.accessibility_nodes_updated;
        self.dirty_nodes_param += pass.dirty_nodes_param;
        self.dirty_nodes_structural += pass.dirty_nodes_structural;
        self.dirty_nodes_with_ancestors += pass.dirty_nodes_with_ancestors;
        self.dirty_expand_ns += pass.dirty_expand_ns;
        self.measure_node_calls += pass.measure_node_calls;
        self.cache_hits_direct += pass.cache_hits_direct;
        self.cache_hits_boundary += pass.cache_hits_boundary;
        self.cache_miss_no_entry += pass.cache_miss_no_entry;
        self.cache_miss_constraint += pass.cache_miss_constraint;
        self.cache_miss_dirty_self += pass.cache_miss_dirty_self;
        self.cache_miss_child_size += pass.cache_miss_child_size;
        self.cache_store_count += pass.cache_store_count;
        self.cache_drop_non_cacheable_count += pass.cache_drop_non_cacheable_count;
    }
}

#[derive(Default)]
pub(crate) struct LayoutDiagnosticsCollector {
    measure_dirty_children_checked: u64,
    measure_node_calls: u64,
    cache_hits_direct: u64,
    cache_hits_boundary: u64,
    cache_miss_no_entry: u64,
    cache_miss_constraint: u64,
    cache_miss_dirty_self: u64,
    cache_miss_child_size: u64,
    cache_store_count: u64,
    cache_drop_non_cacheable_count: u64,
}

impl LayoutDiagnosticsCollector {
    fn snapshot(
        &self,
        dirty_nodes_param: u64,
        dirty_nodes_structural: u64,
        dirty_nodes_with_ancestors: u64,
        dirty_expand_ns: u64,
    ) -> LayoutFrameDiagnostics {
        let cache_hits_direct = self.cache_hits_direct;
        let cache_hits_boundary = self.cache_hits_boundary;
        LayoutFrameDiagnostics {
            geometry_nodes_updated: 0,
            geometry_nodes_visited: 0,
            measure_dirty_children_checked: self.measure_dirty_children_checked,
            pointer_nodes_updated: 0,
            pointer_nodes_dispatched: 0,
            pointer_hit_test_candidates: 0,
            paint_nodes_recorded: 0,
            scene_nodes_updated: 0,
            accessibility_nodes_updated: 0,
            dirty_nodes_param,
            dirty_nodes_structural,
            dirty_nodes_with_ancestors,
            dirty_expand_ns,
            measure_node_calls: self.measure_node_calls,
            cache_hits_direct,
            cache_hits_boundary,
            cache_miss_no_entry: self.cache_miss_no_entry,
            cache_miss_constraint: self.cache_miss_constraint,
            cache_miss_dirty_self: self.cache_miss_dirty_self,
            cache_miss_child_size: self.cache_miss_child_size,
            cache_store_count: self.cache_store_count,
            cache_drop_non_cacheable_count: self.cache_drop_non_cacheable_count,
        }
    }
}

impl LayoutContext<'_> {
    pub(crate) fn resolve_constraint_slot(
        &self,
        slot: crate::State<Option<Constraint>>,
        constraint: Constraint,
    ) {
        if let Some(slots) = self.constraint_slots
            && let Some(instance) = crate::runtime::current_measured_node_instance_key()
        {
            slots.borrow_mut().insert(slot, (instance, constraint));
        }
    }

    pub(crate) fn with_consumed_insets<R>(
        &self,
        insets: crate::Insets,
        measure: impl FnOnce() -> R,
    ) -> R {
        struct Restore<'a>(&'a Cell<crate::Insets>, crate::Insets);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.0.set(self.1);
            }
        }
        let _restore = Restore(self.consumed_insets, self.consumed_insets.replace(insets));
        measure()
    }

    fn new<'a>(
        consumed_insets: &'a Cell<crate::Insets>,
        snapshots: &'a mut LayoutSnapshotMap,
        dirty_paths: &'a HashMap<NodeId, DirtyLayoutPath>,
        diagnostics: &'a mut LayoutDiagnosticsCollector,
        constraint_slots: &'a RefCell<ConstraintSlots>,
    ) -> LayoutContext<'a> {
        LayoutContext {
            consumed_insets,
            state_reader_instance_key: None,
            snapshots,
            dirty_paths: Some(dirty_paths),
            diagnostics,
            query: ChildQuery::Measure,
            constraint_slots: Some(constraint_slots),
        }
    }

    pub(crate) fn intrinsic_probe<'a>(
        consumed_insets: &'a Cell<crate::Insets>,
        snapshots: &'a mut LayoutSnapshotMap,
        diagnostics: &'a mut LayoutDiagnosticsCollector,
        parent: Option<&'a LayoutContext<'_>>,
        query: ChildQuery,
    ) -> LayoutContext<'a> {
        LayoutContext {
            consumed_insets,
            state_reader_instance_key: crate::runtime::current_measured_node_instance_key(),
            snapshots,
            dirty_paths: None,
            diagnostics: parent.map_or(diagnostics, |parent| parent.diagnostics),
            query,
            constraint_slots: None,
        }
    }

    #[inline]
    pub(crate) fn snapshot(&self, instance_key: u64) -> Option<Arc<LayoutSnapshotEntry>> {
        // SAFETY: Layout snapshots are owned by the single-threaded compute
        // pass. The pointer is created from a unique mutable borrow for the
        // duration of the pass and only accessed on the same thread.
        unsafe { (*self.snapshots).get_cloned(&instance_key) }
    }

    #[inline]
    pub(crate) fn deferred_invalidation(
        &self,
        instance_key: u64,
    ) -> Option<DeferredLayoutInvalidation> {
        // SAFETY: See `snapshot`.
        unsafe { (*self.snapshots).deferred.get(&instance_key).cloned() }
    }

    #[inline]
    pub(crate) fn acknowledge_deferred_invalidation(&self, instance_key: u64) {
        // SAFETY: See `snapshot`.
        unsafe {
            (*self.snapshots).deferred.remove(&instance_key);
        }
    }

    #[inline]
    pub(crate) fn insert_snapshot(&self, instance_key: u64, entry: LayoutSnapshotEntry) {
        // SAFETY: See `snapshot`.
        unsafe {
            (*self.snapshots).insert(instance_key, entry);
        }
    }

    #[inline]
    pub(crate) fn remove_snapshot(&self, instance_key: u64) {
        // SAFETY: See `snapshot`.
        unsafe {
            (*self.snapshots).remove(&instance_key);
        }
    }

    #[inline]
    pub(crate) fn inc_measure_node_calls(&self) {
        // SAFETY: Layout diagnostics are owned by the single-threaded compute
        // pass. The pointer is created from a unique mutable borrow for
        // the duration of that pass and is only accessed on the same
        // thread during recursive layout measurement.
        unsafe {
            (*self.diagnostics).measure_node_calls += 1;
        }
    }

    pub(crate) fn inc_dirty_child_checked(&self) {
        // SAFETY: See `inc_measure_node_calls`.
        unsafe {
            (*self.diagnostics).measure_dirty_children_checked += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_hit_direct(&self) {
        unsafe {
            (*self.diagnostics).cache_hits_direct += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_hit_boundary(&self) {
        unsafe {
            (*self.diagnostics).cache_hits_boundary += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_miss_no_entry(&self) {
        unsafe {
            (*self.diagnostics).cache_miss_no_entry += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_miss_constraint(&self) {
        unsafe {
            (*self.diagnostics).cache_miss_constraint += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_miss_dirty_self(&self) {
        unsafe {
            (*self.diagnostics).cache_miss_dirty_self += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_miss_child_size(&self) {
        unsafe {
            (*self.diagnostics).cache_miss_child_size += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_store_count(&self) {
        unsafe {
            (*self.diagnostics).cache_store_count += 1;
        }
    }

    #[inline]
    pub(crate) fn inc_cache_drop_non_cacheable_count(&self) {
        unsafe {
            (*self.diagnostics).cache_drop_non_cacheable_count += 1;
        }
    }
}

pub(crate) struct ComputeParams {
    pub screen_size: PxSize,
    pub cursor_position: Option<PxPosition>,
    pub pointer_changes: Vec<PointerChange>,
    pub keyboard_events: Vec<QueuedInput>,
    pub ime_events: Vec<QueuedInput<crate::ime_state::ImeEvent>>,
    pub retry_focus_move: Option<FocusDirection>,
    pub retry_focus_reveal: bool,
    pub modifiers: winit::keyboard::ModifiersState,
    pub layout_dirty_nodes: LayoutDirtyNodes,
}

#[derive(Default)]
pub(crate) struct ComputeTimings {
    pub(crate) record: Duration,
    pub(crate) scene: Duration,
    pub(crate) input: Duration,
}

#[derive(Debug)]
pub(crate) enum ComputeMode {
    Full,
    #[cfg(any(test, feature = "testing"))]
    LayoutOnly,
}

struct GlobalPositionSnapshot {
    observations: SmallVec<[(PositionObserver, node::GeometryObservation); 1]>,
}

enum QueuedFocusedInput {
    Keyboard(QueuedInput),
    Clipboard(QueuedClipboardAction),
    Ime(QueuedInput<crate::ime_state::ImeEvent>),
}

impl QueuedFocusedInput {
    fn sequence(&self) -> u64 {
        match self {
            Self::Keyboard(event) => event.sequence,
            Self::Clipboard(event) => event.sequence,
            Self::Ime(event) => event.sequence,
        }
    }
}

pub struct ComponentTree {
    tree: indextree::Arena<ComponentNode>,
    metadatas: ComponentNodeMetaDatas,
    layout_snapshots: LayoutSnapshotMap,
    frame_scene: scene::FrameScene,
    pointer_index: pointer::PointerIndex,
    accessibility_index: crate::accessibility::AccessibilityIndex,
    #[cfg(feature = "profiling")]
    profiler_nodes_cache: HashMap<NodeId, NodeMeta>,
    #[cfg(feature = "profiling")]
    profiler_dirty_nodes: HashSet<NodeId>,
    scale_factor_bits: u64,
    node_queue: Vec<indextree::NodeId>,
    replay_range: Option<ReplayRange>,
    replay_insertions: ReplayInsertions,
    recycled_replace_result: ReplayReplaceResult,
    previous_replay_retained_count: usize,
    replay_ancestry: replay::ReplayAncestry,
    replay_changed_parents: HashSet<NodeId>,
    calls: calls::CallTable,
    node_ids_by_instance_key: HashMap<u64, indextree::NodeId>,
    changed_frame_nodes: HashSet<NodeId>,
    removed_frame_nodes: HashSet<NodeId>,
    previous_structure_change_counts: [usize; 2],
    removed_focus_owners: HashSet<u64>,
    active_pointer_paths: HashMap<u64, Vec<u64>>,
    active_pointer_positions: HashMap<u64, Option<PxPosition>>,
    stationary_pointer: Option<StationaryPointer>,
    deferred_popup_positions: HashSet<NodeId>,
    pointer_work: (u64, HashSet<u64>),
    focus_owner: FocusOwner,
    pending_focused_input: VecDeque<QueuedFocusedInput>,
    constraint_input: Option<ConstraintInput>,
    last_global_rects: HashMap<u64, GlobalPositionSnapshot>,
    /// What the nodes that only watch focus were last told, by instance key.
    watched_focus: HashMap<u64, FocusState>,
    observer_viewport: Option<PxSize>,
    position_observer_nodes: HashSet<NodeId>,
    window_observer_nodes: HashSet<NodeId>,
    pending_position_observers: HashSet<NodeId>,
    observer_spaces: HashMap<NodeId, u64>,
    space_observers: HashMap<u64, HashSet<NodeId>>,
    pending_globally_positioned_invocations:
        Vec<(GloballyPositionedHandler, node::GeometryObservation)>,
    /// Nodes configured as popup roots; stale entries are pruned per frame.
    popups: HashSet<NodeId>,
    popup_sequence: u64,
    popup_layers: PopupLayers,
}

#[derive(PartialEq)]
struct StationaryPointerTarget {
    instance: u64,
    transform: Option<crate::LocalToWindow>,
    modifier_transforms: Option<node::InputTransforms>,
    layout: Option<Arc<[Option<DrawLayoutBounds>]>>,
}

#[derive(PartialEq)]
struct StationaryPointer {
    position: PxPosition,
    modifiers: winit::keyboard::ModifiersState,
    targets: SmallVec<[StationaryPointerTarget; 4]>,
}

struct ConstraintInput {
    pointer: Vec<PointerChange>,
    keyboard: Vec<QueuedInput>,
    ime: Vec<QueuedInput<crate::ime_state::ImeEvent>>,
    focus_move: Option<FocusDirection>,
    focus_reveal: bool,
}

/// Popup roots of the current frame in stacking order.
#[derive(Default)]
struct PopupLayers {
    ordered: Vec<NodeId>,
    /// The topmost placed modal popup; content outside it is blocked.
    modal: Option<NodeId>,
    back: HashMap<NodeId, crate::system_back::DismissRegistration>,
    /// Open modal popups, outermost first, with the focus target to restore
    /// when each closes.
    modal_focus: Vec<(NodeId, Option<crate::focus::FocusHandleId>)>,
}

#[derive(Default)]
pub(crate) struct ReplayReplaceResult {
    pub removed_instance_keys: HashSet<u64>,
    pub removed_instance_logic_ids: HashSet<u64>,
    executed_calls: Vec<(u64, u64)>,
    insertions: ReplayInsertions,
}

impl ReplayReplaceResult {
    fn clear(&mut self) {
        self.clear_with_retained_limit(MAX_REPLAY_SCRATCH_CAPACITY);
    }

    fn clear_with_retained_limit(&mut self, retained_limit: usize) {
        clear_replay_set(&mut self.removed_instance_keys);
        clear_replay_set(&mut self.removed_instance_logic_ids);
        self.executed_calls.clear();
        self.insertions.clear_with_retained_limit(retained_limit);
    }

    pub(crate) fn executed_keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.executed_calls.iter().map(|&(key, _)| key)
    }

    pub(crate) fn recomposed_logic_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.executed_calls.iter().map(|&(_, logic_id)| logic_id)
    }

    pub(crate) fn retained_count(&self) -> usize {
        self.insertions.retained.keys.len()
    }

    pub(crate) fn inserted_count(&self) -> usize {
        self.insertions.rebuilt.len() + self.retained_count()
    }
}

// A large replacement should not keep large scratch buffers for later small replays.
const MAX_REPLAY_SCRATCH_CAPACITY: usize = 256;
const INLINE_REPLAY_INSERTIONS: usize = 8;

fn clear_replay_set(set: &mut HashSet<u64>) {
    clear_replay_set_with_limit(set, MAX_REPLAY_SCRATCH_CAPACITY);
}

fn clear_replay_set_with_limit(set: &mut HashSet<u64>, limit: usize) {
    if set.capacity() > limit {
        *set = HashSet::default();
    } else {
        set.clear();
    }
}

#[derive(Default)]
struct ReplayIdentities {
    keys: HashSet<u64>,
    logic_ids: HashSet<u64>,
}

impl ReplayIdentities {
    fn insert(&mut self, key: u64, logic_id: u64) {
        self.keys.insert(key);
        self.logic_ids.insert(logic_id);
    }
}

#[derive(Default)]
struct ReplayInsertions {
    rebuilt: SmallVec<[(u64, u64); INLINE_REPLAY_INSERTIONS]>,
    retained: ReplayIdentities,
}

impl ReplayInsertions {
    fn clear(&mut self) {
        self.clear_with_retained_limit(MAX_REPLAY_SCRATCH_CAPACITY);
    }

    fn clear_with_retained_limit(&mut self, retained_limit: usize) {
        if self.rebuilt.capacity() > MAX_REPLAY_SCRATCH_CAPACITY {
            self.rebuilt = SmallVec::new();
        } else {
            self.rebuilt.clear();
        }
        clear_replay_set_with_limit(&mut self.retained.keys, retained_limit);
        clear_replay_set_with_limit(&mut self.retained.logic_ids, retained_limit);
    }
}

struct ReplayRange {
    parent: NodeId,
    next_sibling: Option<NodeId>,
}

pub(crate) struct ReplayReplaceContext {
    parent_id: indextree::NodeId,
    previous_queue: Option<Vec<indextree::NodeId>>,
}

pub(crate) struct PreviousBuildNode {
    pub(crate) modifier: Modifier,
    pub(crate) policy: LayoutPolicyHandle,
    pub(crate) draw: crate::layout::DrawModifierHandle,
    fn_name: &'static str,
    children_scale: f32,
    same_parent: bool,
    defer_consumer_change: bool,
    popup_sequence: Option<u64>,
}

pub(crate) struct NodeInput<'a, P = crate::layout::Stack> {
    pub(crate) fn_name: &'static str,
    pub(crate) role: NodeRole,
    pub(crate) instance_logic_id: u64,
    pub(crate) instance_key: u64,
    pub(crate) policy: &'a P,
}

impl<P> NodeInput<'_, P>
where
    P: crate::modifier::LayoutPolicy + Clone + PartialEq,
{
    fn into_node(self) -> ComponentNode {
        let policy = LayoutPolicyHandle::from((*self.policy).clone());
        let layout_node = policy
            .as_policy()
            .isolate_measurement_state()
            .then(|| policy.as_policy().clone_box());
        ComponentNode {
            instance_logic_id: self.instance_logic_id,
            instance_key: self.instance_key,
            layout_policy_input: policy,
            layout_node,
            ..ComponentNode::new(self.fn_name, self.role)
        }
    }
}

fn has_frame_consumers(node: &ComponentNode) -> bool {
    node.role == NodeRole::Layout
        || node.interaction.is_some()
        || !node.modifier.is_empty()
        || node.layout_coordinate_space
        || node.children_scale != 1.0
}

impl Default for ComponentTree {
    fn default() -> Self {
        Self::new()
    }
}

impl ComponentTree {
    pub fn new() -> Self {
        let tree = indextree::Arena::new();
        let node_queue = Vec::new();
        let metadatas = ComponentNodeMetaDatas::new();
        Self {
            tree,
            node_queue,
            metadatas,
            layout_snapshots: LayoutSnapshotMap::default(),
            frame_scene: scene::FrameScene::default(),
            pointer_index: pointer::PointerIndex::default(),
            accessibility_index: crate::accessibility::AccessibilityIndex::default(),
            #[cfg(feature = "profiling")]
            profiler_nodes_cache: HashMap::default(),
            #[cfg(feature = "profiling")]
            profiler_dirty_nodes: HashSet::default(),
            scale_factor_bits: crate::dp::scale_factor().to_bits(),
            replay_range: None,
            replay_insertions: ReplayInsertions::default(),
            recycled_replace_result: ReplayReplaceResult::default(),
            previous_replay_retained_count: 0,
            replay_ancestry: replay::ReplayAncestry::default(),
            replay_changed_parents: HashSet::default(),
            calls: calls::CallTable::default(),
            node_ids_by_instance_key: HashMap::default(),
            changed_frame_nodes: HashSet::default(),
            removed_frame_nodes: HashSet::default(),
            previous_structure_change_counts: [0; 2],
            removed_focus_owners: HashSet::default(),
            active_pointer_paths: HashMap::default(),
            active_pointer_positions: HashMap::default(),
            stationary_pointer: None,
            deferred_popup_positions: HashSet::default(),
            pointer_work: (0, HashSet::default()),
            focus_owner: FocusOwner::new(),
            pending_focused_input: VecDeque::new(),
            constraint_input: None,
            last_global_rects: HashMap::default(),
            watched_focus: HashMap::default(),
            observer_viewport: None,
            position_observer_nodes: HashSet::default(),
            window_observer_nodes: HashSet::default(),
            pending_position_observers: HashSet::default(),
            observer_spaces: HashMap::default(),
            space_observers: HashMap::default(),
            pending_globally_positioned_invocations: Vec::new(),
            popups: HashSet::default(),
            popup_sequence: 0,
            popup_layers: PopupLayers::default(),
        }
    }

    pub fn clear(&mut self) {
        crate::runtime::remove_layout_structure(
            &self.node_ids_by_instance_key.keys().copied().collect(),
        );
        self.removed_focus_owners
            .extend(self.node_ids_by_instance_key.keys().copied());
        self.removed_frame_nodes
            .extend(self.node_ids_by_instance_key.values().copied());
        self.changed_frame_nodes.clear();
        self.previous_structure_change_counts = [0; 2];
        #[cfg(feature = "profiling")]
        {
            self.profiler_nodes_cache.clear();
            self.profiler_dirty_nodes.clear();
        }
        self.tree.clear();
        self.metadatas.clear();
        self.layout_snapshots.clear();
        self.frame_scene = scene::FrameScene::default();
        self.pointer_index = pointer::PointerIndex::default();
        self.stationary_pointer = None;
        self.deferred_popup_positions.clear();
        self.stop_accessibility_updates();
        self.node_queue.clear();
        self.replay_range = None;
        self.replay_insertions.clear();
        self.recycled_replace_result = ReplayReplaceResult::default();
        self.previous_replay_retained_count = 0;
        self.replay_ancestry = replay::ReplayAncestry::default();
        self.replay_changed_parents.clear();
        self.calls.clear();
        self.node_ids_by_instance_key.clear();
        self.last_global_rects.clear();
        self.watched_focus.clear();
        self.observer_viewport = None;
        self.position_observer_nodes.clear();
        self.window_observer_nodes.clear();
        self.pending_position_observers.clear();
        self.observer_spaces.clear();
        self.space_observers.clear();
        self.pending_globally_positioned_invocations.clear();
        self.popups.clear();
        self.popup_layers = PopupLayers::default();
    }

    pub fn reset(&mut self) {
        self.clear();
        self.active_pointer_paths.clear();
        self.active_pointer_positions.clear();
        self.pointer_work.1.clear();
        self.focus_owner.reset();
        self.pending_focused_input.clear();
        clipboard::clear_requests();
    }

    pub(crate) fn begin_frame_diagnostics(&mut self) {
        self.pointer_work.1.clear();
    }

    pub(crate) fn refresh_scale_factor(&mut self) -> bool {
        let current = crate::dp::scale_factor().to_bits();
        let changed = self.scale_factor_bits != current;
        self.scale_factor_bits = current;
        changed
    }

    pub(crate) fn get(&self, node_id: indextree::NodeId) -> Option<&ComponentNode> {
        self.tree
            .get(node_id)
            .filter(|node| !node.is_removed())
            .map(|node| node.get())
    }

    pub(crate) fn get_mut(&mut self, node_id: indextree::NodeId) -> Option<&mut ComponentNode> {
        self.tree
            .get_mut(node_id)
            .filter(|node| !node.is_removed())
            .map(|node| node.get_mut())
    }

    pub(crate) fn find_node_id_by_instance_key(
        &self,
        instance_key: u64,
    ) -> Option<indextree::NodeId> {
        self.node_ids_by_instance_key.get(&instance_key).copied()
    }

    fn sync_accessibility(&mut self, root: NodeId, immediate: bool) -> usize {
        self.accessibility_index
            .invalidate_geometry(&self.metadatas.geometry_changed);
        self.accessibility_index
            .invalidate_placement_order(&self.metadatas.placement_order_changed);
        self.accessibility_index
            .invalidate(&self.metadatas.paint_changed, &HashSet::default());
        if immediate {
            self.accessibility_index
                .update(&self.tree, &self.metadatas, root)
        } else {
            0
        }
    }

    pub(crate) fn accessibility_update(
        &mut self,
        label: Option<&str>,
        full: bool,
    ) -> Option<accesskit::TreeUpdate> {
        let root = self.tree.get_node_id_at(NonZero::new(1)?)?;
        self.accessibility_index.set_label(label, root);
        self.accessibility_index
            .update(&self.tree, &self.metadatas, root);
        self.accessibility_index.tree_update(
            &self.tree,
            self.focus_owner.active_component_node_id(),
            full,
        )
    }

    pub(crate) fn stop_accessibility_updates(&mut self) {
        self.accessibility_index = crate::accessibility::AccessibilityIndex::default();
    }

    pub(crate) fn take_removed_focus_owners(&mut self) -> HashSet<u64> {
        std::mem::take(&mut self.removed_focus_owners)
    }

    pub(crate) fn take_replay_replace_result(&mut self) -> ReplayReplaceResult {
        let mut result = std::mem::take(&mut self.recycled_replace_result);
        if self.replay_insertions.retained.keys.capacity()
            < result.insertions.retained.keys.capacity()
        {
            std::mem::swap(&mut self.replay_insertions, &mut result.insertions);
        }
        result
    }

    pub(crate) fn recycle_replay_replace_result(&mut self, mut result: ReplayReplaceResult) {
        let retained_count = result.insertions.retained.keys.len();
        let live_nodes = self.node_ids_by_instance_key.len();
        // Retain large replay sets only when similar-sized replays recur.
        let recent_count = retained_count.min(std::mem::replace(
            &mut self.previous_replay_retained_count,
            retained_count,
        ));
        let retained_limit = recent_count
            .min(live_nodes)
            .max(MAX_REPLAY_SCRATCH_CAPACITY / 2)
            .saturating_mul(2);
        result.clear_with_retained_limit(retained_limit);
        self.recycled_replace_result = result;
    }

    pub(crate) fn finish_replace_subtree(
        &mut self,
        context: ReplayReplaceContext,
        result: &mut ReplayReplaceResult,
    ) {
        result.clear();
        let ReplayReplaceContext {
            parent_id,
            previous_queue,
        } = context;
        if let Some(previous_queue) = previous_queue {
            self.restore_build_queue(previous_queue);
        } else {
            self.node_queue.clear();
        }

        self.detach_replay_suffix(parent_id);
        self.replay_range = None;
        self.finish_replay_root();

        std::mem::swap(&mut self.replay_insertions, &mut result.insertions);
        let ReplayReplaceResult {
            removed_instance_keys,
            removed_instance_logic_ids,
            executed_calls,
            insertions,
        } = result;
        removed_instance_keys.extend(self.calls.removed_keys.drain());
        removed_instance_logic_ids.extend(self.calls.removed_logic_ids.drain());
        executed_calls.append(&mut self.calls.executed);
        let rebuilt = &insertions.rebuilt;
        let retained = &insertions.retained;
        let rebuilt_index = (!self.replay_ancestry.detached_roots.is_empty()
            && rebuilt.len() > INLINE_REPLAY_INSERTIONS)
            .then(|| {
                let mut identities = ReplayIdentities::default();
                for &(key, logic_id) in rebuilt {
                    identities.insert(key, logic_id);
                }
                identities
            });

        let mut detached_node_ids = SmallVec::<[_; 8]>::new();
        for &root in self.replay_ancestry.detached_roots.keys() {
            detached_node_ids.extend(root.descendants(&self.tree));
        }
        for &old_id in &detached_node_ids {
            let old = &self.tree[old_id];
            let instance_key = old.get().instance_key;
            let instance_logic_id = old.get().instance_logic_id;
            let previous = self.metadatas.remove(&old_id);
            // A live call that now emits no node keeps its identity and state.
            let call_survives = self.calls.live_logic_id(instance_key) == Some(instance_logic_id);
            let logic_id_survives = call_survives
                || retained.logic_ids.contains(&instance_logic_id)
                || rebuilt_index.as_ref().map_or_else(
                    || rebuilt.iter().any(|&(_, id)| id == instance_logic_id),
                    |index| index.logic_ids.contains(&instance_logic_id),
                );
            let key_survives = call_survives
                || retained.keys.contains(&instance_key)
                || rebuilt_index.as_ref().map_or_else(
                    || rebuilt.iter().any(|&(key, _)| key == instance_key),
                    |index| index.keys.contains(&instance_key),
                );
            if !logic_id_survives {
                removed_instance_logic_ids.insert(instance_logic_id);
            }
            if !key_survives {
                removed_instance_keys.insert(instance_key);
            } else if self.node_ids_by_instance_key.get(&instance_key) == Some(&old_id) {
                self.node_ids_by_instance_key.remove(&instance_key);
            } else if instance_key != 0
                && let Some(previous) = previous
                && let Some(&new_id) = self.node_ids_by_instance_key.get(&instance_key)
            {
                let new = &self.tree[new_id];
                let input_geometry_changed =
                    !old.get().modifier.input_geometry_eq(&new.get().modifier);
                let old_parent = old
                    .parent()
                    .or_else(|| self.replay_ancestry.detached_roots.get(&old_id).copied());
                let parent_key = |id: NodeId| self.tree[id].get().instance_key;
                let same_parent = old_parent.map(parent_key) == new.parent().map(parent_key);
                let metadata = self.metadatas.entry_or_default(new_id);
                metadata.computed_data = previous.computed_data;
                metadata.allocation = previous.allocation;
                metadata.draw_layout = previous.draw_layout;
                metadata.rel_position = previous.rel_position;
                metadata.placement_order = previous.placement_order;
                metadata.base_abs_position = previous.base_abs_position;
                metadata.local_to_window = previous.local_to_window;
                metadata.input_transforms = previous.input_transforms;
                metadata.event_clip_bounds = previous.event_clip_bounds;
                metadata.abs_position = previous.abs_position;
                metadata.prepared_layout = previous.prepared_layout;
                metadata.clip_regions = previous.clip_regions;
                metadata.geometry_initialized =
                    previous.geometry_initialized && !input_geometry_changed;
                metadata.clips_children = previous.clips_children;
                metadata.opacity = previous.opacity;
                metadata.has_shape_clipping = previous.has_shape_clipping;
                if same_parent && metadata.geometry_initialized {
                    self.metadatas.geometry_dirty.remove(&new_id);
                }
            }
            self.remove_position_observer(old_id);
            self.removed_frame_nodes.insert(old_id);
            self.changed_frame_nodes.remove(&old_id);
        }
        for key in removed_instance_keys.iter() {
            self.last_global_rects.remove(key);
            self.watched_focus.remove(key);
            self.node_ids_by_instance_key.remove(key);
        }
        self.removed_focus_owners
            .extend(removed_instance_keys.iter().copied());
        crate::runtime::remove_layout_structure(removed_instance_keys);
        for &root in self.replay_ancestry.detached_roots.keys() {
            root.remove_subtree(&mut self.tree);
        }
        self.replay_ancestry.clear_detached();

        self.replay_changed_parents.insert(parent_id);
    }

    pub(crate) fn finish_replay_round(&mut self) {
        let mut scheduled = std::mem::take(&mut self.replay_changed_parents);
        // Flattened layout children must be current before refreshing their parent.
        let mut pending: BinaryHeap<_> = scheduled
            .iter()
            .map(|&id| (id.ancestors(&self.tree).count(), id))
            .collect();
        while let Some((depth, id)) = pending.pop() {
            #[cfg(feature = "profiling")]
            let previous_len = self.tree[id].get().subtree_len;
            let changed = self.refresh_changed_layout_children(id);
            let node = &self.tree[id];
            let propagate = changed && node.get().role == NodeRole::Group;
            #[cfg(feature = "profiling")]
            let propagate = propagate || previous_len != node.get().subtree_len;
            if propagate
                && let Some(parent) = node.parent()
                && scheduled.insert(parent)
            {
                pending.push((depth - 1, parent));
            }
        }
        scheduled.clear();
        self.replay_changed_parents = scheduled;
        self.finish_replay_ancestry();
    }

    pub(crate) fn replace_build_parent(&mut self, parent: Option<NodeId>) -> Option<Vec<NodeId>> {
        if self.node_queue.last().copied() == parent {
            None
        } else {
            Some(std::mem::replace(
                &mut self.node_queue,
                parent.into_iter().collect(),
            ))
        }
    }

    pub(crate) fn restore_build_queue(&mut self, queue: Vec<NodeId>) {
        self.node_queue = queue;
    }

    pub(crate) fn current_build_node_id(&self) -> Option<NodeId> {
        self.node_queue.last().copied()
    }

    pub(crate) fn current_node(&self) -> Option<&ComponentNode> {
        self.node_queue
            .last()
            .and_then(|node_id| self.get(*node_id))
    }

    pub(crate) fn current_node_mut(&mut self) -> Option<&mut ComponentNode> {
        let node_id = self.node_queue.last()?;
        self.get_mut(*node_id)
    }

    pub(crate) fn add_node(&mut self, node_component: ComponentNode) -> indextree::NodeId {
        let instance_key = node_component.instance_key;
        let needs_geometry = node_component.role == NodeRole::Layout || self.node_queue.is_empty();
        let new_node_id = self.tree.new_node(node_component);
        if instance_key != 0 || self.node_queue.is_empty() {
            self.node_ids_by_instance_key
                .insert(instance_key, new_node_id);
        }
        if needs_geometry {
            self.metadatas.entry_or_default(new_node_id);
        }
        self.attach_build_node(new_node_id, false);
        new_node_id
    }

    pub(crate) fn rebuild_node<P>(
        &mut self,
        input: NodeInput<'_, P>,
    ) -> (NodeId, Option<PreviousBuildNode>)
    where
        P: crate::modifier::LayoutPolicy + Clone + PartialEq,
    {
        let reusable = self.claim_replay_candidate(input.instance_key, |old| {
            old.role == input.role && old.instance_logic_id == input.instance_logic_id
        });
        let Some(candidate) = reusable else {
            return (self.add_node(input.into_node()), None);
        };
        let id = candidate.id;

        self.preserve_replay_children(id);
        let same_parent = candidate.keeps_link || {
            let previous_parent = self.tree[id]
                .parent()
                .or_else(|| self.replay_ancestry.detached_roots.get(&id).copied());
            let new_parent = self.current_build_node_id();
            let parent_key = |id: NodeId| self.tree[id].get().instance_key;
            previous_parent.map(parent_key) == new_parent.map(parent_key)
        };
        self.remove_position_observer(id);
        let had_consumers = has_frame_consumers(self.tree[id].get());
        let old = self.tree[id].get_mut();
        let role = old.role;
        // Attachment repopulates the remaining node-local state.
        let interaction = old.interaction.take();
        old.layout_coordinate_space = false;
        let previous_draw = std::mem::take(&mut old.draw_node);
        let popup_sequence = old.popup.take().map(|popup| popup.sequence);
        let previous_policy = old.layout_policy_input.clone();
        if old.layout_policy_input.update_if_changed(input.policy) {
            old.layout_node = old
                .layout_policy_input
                .as_policy()
                .isolate_measurement_state()
                .then(|| old.layout_policy_input.as_policy().clone_box());
        }
        let mut previous = PreviousBuildNode {
            modifier: std::mem::take(&mut old.modifier),
            policy: previous_policy,
            draw: previous_draw,
            fn_name: std::mem::replace(&mut old.fn_name, input.fn_name),
            children_scale: std::mem::replace(&mut old.children_scale, 1.0),
            same_parent,
            defer_consumer_change: false,
            popup_sequence,
        };
        if popup_sequence.is_some()
            && let Some(parent) = self.tree[id].parent()
        {
            self.tree[parent].get_mut().layout_children_dirty = true;
        }
        let metadata = self.metadatas.get_mut(&id);
        previous.defer_consumer_change =
            candidate.keeps_link && metadata.is_none() && !had_consumers;
        if let Some(metadata) = metadata {
            metadata.begin_accessibility_rebuild();
        }
        if previous.defer_consumer_change {
            self.enter_build_node(id, false, false);
        } else {
            self.attach_replayed_node(candidate, false);
        }
        if role == NodeRole::Layout {
            self.metadatas.mark_paint_dirty(id);
        } else {
            // A rebuilt group can leave retained drawing behind rebuilt
            // overlays. Even an empty fragment may become drawable.
            for descendant in id.descendants(&self.tree) {
                if self.tree[descendant].get().records_drawing() {
                    self.metadatas.mark_paint_dirty(descendant);
                }
            }
        }
        drop(interaction);
        (id, Some(previous))
    }

    pub(crate) fn reconcile_build_node(
        &mut self,
        id: NodeId,
        previous: &PreviousBuildNode,
        changes: ModifierChanges,
    ) {
        debug_assert!(
            !changes.draw
                || self.tree[id].get().role != NodeRole::Layout
                || self.metadatas.paint_dirty_nodes.contains(&id),
            "changed draw modifiers must invalidate paint"
        );
        let input_changed = changes.input_geometry;
        let metadata = self.metadatas.get_mut(&id);
        let node = self.tree[id].get();
        if previous.defer_consumer_change
            && (metadata.is_some() || has_frame_consumers(node) || previous.fn_name != node.fn_name)
        {
            self.changed_frame_nodes.insert(id);
        }
        let Some(metadata) = metadata else {
            return;
        };
        metadata.finish_accessibility_rebuild();
        metadata.geometry_initialized &= !input_changed;
        if input_changed || !previous.same_parent || previous.children_scale != node.children_scale
        {
            self.metadatas.mark_geometry_dirty(id);
        }
    }
    fn attach_replayed_node(&mut self, candidate: replay::ReplayCandidate, retained: bool) {
        let replay::ReplayCandidate { id, keeps_link } = candidate;
        if keeps_link {
            self.enter_build_node(id, retained, true);
            return;
        }
        self.replay_ancestry.detached_roots.remove(&id);
        if let Some(parent) = self.tree[id].parent() {
            self.tree[parent].get_mut().layout_children_dirty = true;
        }
        id.detach(&mut self.tree);
        self.attach_build_node(id, retained);
    }

    fn attach_build_node(&mut self, id: NodeId, retained: bool) {
        if let Some(&parent) = self.node_queue.last() {
            self.tree[parent].get_mut().layout_children_dirty = true;
            let next = self.next_replay_child(parent).or_else(|| {
                self.replay_range
                    .as_ref()
                    .filter(|range| parent == range.parent)
                    .and_then(|range| range.next_sibling)
            });
            if let Some(sibling) = next {
                sibling.insert_before(id, &mut self.tree);
            } else {
                parent.append(id, &mut self.tree);
            }
        }
        self.enter_build_node(id, retained, true);
    }

    fn enter_build_node(&mut self, id: NodeId, retained: bool, consumer_changed: bool) {
        if self.replay_range.is_some() {
            let node = self.tree[id].get();
            if retained {
                self.replay_insertions
                    .retained
                    .insert(node.instance_key, node.instance_logic_id);
            } else {
                self.replay_insertions
                    .rebuilt
                    .push((node.instance_key, node.instance_logic_id));
            }
        }
        if consumer_changed {
            self.changed_frame_nodes.insert(id);
        }
        self.node_queue.push(id);
    }

    pub(crate) fn pop_node(&mut self) {
        if let Some(node_id) = self.node_queue.pop() {
            self.detach_replay_suffix(node_id);
            self.refresh_changed_layout_children(node_id);
            let node = self.tree[node_id].get();
            let interaction = node.interaction();
            let position_observers = &interaction.globally_positioned_handlers;
            let observes_window = position_observers.iter().any(|observer| {
                observer.inside_layouts > 0
                    || !matches!(observer.handler, GloballyPositionedHandler::Size(_))
            });
            if let Some(metadata) = self.metadatas.get_mut(&node_id) {
                metadata.observes_size = position_observers
                    .iter()
                    .any(|observer| matches!(observer.handler, GloballyPositionedHandler::Size(_)));
                metadata.observes_inner_layout = position_observers.iter().any(|observer| {
                    observer.inside_layouts > 0
                        || matches!(
                            observer.handler,
                            GloballyPositionedHandler::ContentCoordinates(_)
                        )
                });
                metadata.observes_geometry = interaction.observes_input_geometry()
                    || observes_window
                    || node.layout_coordinate_space
                    || node.modifier.has_input_geometry();
            }
            if !position_observers.is_empty() {
                self.position_observer_nodes.insert(node_id);
                self.pending_position_observers.insert(node_id);
                if observes_window {
                    self.window_observer_nodes.insert(node_id);
                }
            }
        }
    }

    fn refresh_changed_layout_children(&mut self, node_id: NodeId) -> bool {
        if !self.tree[node_id].get().layout_children_dirty {
            return false;
        }
        self.refresh_layout_children(node_id)
    }

    /// Draws and hit-tests `node_id` at its current place among its siblings.
    fn refresh_stacking(&mut self, node_id: NodeId) {
        if let Some(parent) = geometry_parent(&self.tree, node_id) {
            self.frame_scene.invalidate_structure(parent);
        }
        let within = node_id.descendants(&self.tree).collect();
        self.pointer_index
            .invalidate(&self.tree, &within, &HashSet::default());
    }

    fn refresh_layout_children(&mut self, node_id: indextree::NodeId) -> bool {
        #[cfg(feature = "profiling")]
        let previous_subtree_len = self.tree[node_id].get().subtree_len;
        let mut children = SmallVec::<[NodeId; 4]>::new();
        let mut shared_children = None;
        #[cfg(feature = "profiling")]
        let mut subtree_len = 1_usize;
        let first_child = node_id.first_child(&self.tree);
        let mut next_child = first_child;
        let mut index = NonZero::<usize>::MIN;
        while let Some(child_id) = next_child {
            next_child = child_id.next_sibling(&self.tree);
            if self.tree[child_id]
                .get_mut()
                .sibling_index
                .replace(index)
                .is_some_and(|previous| previous != index)
            {
                self.metadatas.placement_order_dirty.insert(child_id);
                self.metadatas.mark_geometry_dirty(child_id);
            }
            index = index.saturating_add(1);
            let child = self.tree[child_id].get();
            #[cfg(feature = "profiling")]
            {
                subtree_len = subtree_len.saturating_add(child.subtree_len);
            }
            if child.popup.is_some() {
                continue;
            } else if child.role == NodeRole::Layout {
                children.push(child_id);
            } else {
                let descendants = direct_layout_children(child_id, &self.tree);
                if first_child == Some(child_id) && next_child.is_none() {
                    shared_children = Some(descendants);
                } else {
                    children.extend_from_slice(&descendants);
                }
            }
        }
        let child_ids = shared_children.as_deref().unwrap_or(children.as_slice());
        let node_ref = &self.tree[node_id];
        let node = node_ref.get();
        let changed = node.layout_children.as_deref() != Some(child_ids);
        if changed && (node.role == NodeRole::Layout || node_ref.parent().is_none()) {
            self.frame_scene.invalidate_structure(node_id);
            crate::runtime::record_layout_structure(
                node.instance_key,
                child_ids.iter().map(|id| self.tree[*id].get().instance_key),
            );
        }
        let node = self.tree[node_id].get_mut();
        node.layout_children_dirty = false;
        #[cfg(feature = "profiling")]
        {
            node.subtree_len = subtree_len;
        }
        if changed {
            node.layout_children =
                Some(shared_children.unwrap_or_else(|| node::LayoutChildren::new(&children)));
        }
        let propagate = changed && node.role == NodeRole::Group;
        #[cfg(feature = "profiling")]
        let propagate = propagate || previous_subtree_len != node.subtree_len;
        if propagate && let Some(parent) = self.tree[node_id].parent() {
            self.tree[parent].get_mut().layout_children_dirty = true;
        }
        changed
    }

    pub(crate) fn tree(&self) -> &indextree::Arena<ComponentNode> {
        &self.tree
    }

    #[cfg(any(
        test,
        feature = "testing",
        all(feature = "headless", not(target_family = "wasm")),
        feature = "debug-dirty-overlay"
    ))]
    pub(crate) fn metadatas(&self) -> &ComponentNodeMetaDatas {
        &self.metadatas
    }

    pub(crate) fn metadatas_mut(&mut self) -> &mut ComponentNodeMetaDatas {
        &mut self.metadatas
    }

    pub(crate) fn clear_layout_snapshots(&mut self) {
        self.layout_snapshots.clear();
    }

    fn remove_layout_snapshots(&mut self, keys: &HashSet<u64>) {
        if keys.is_empty() {
            return;
        }
        for key in keys {
            self.layout_snapshots.remove(key);
        }
    }

    /// Whether geometry gave the node a place in the window.
    fn is_placed_on_screen(&self, id: NodeId) -> bool {
        (self.metadatas.get(&id)).is_some_and(|metadata| metadata.abs_position.is_some())
    }

    /// Whether measurement placed the node and all it lies in, before geometry follows it.
    fn is_placed_by_measurement(&self, id: NodeId, root: NodeId) -> bool {
        id.ancestors(&self.tree).all(|ancestor| {
            self.tree[ancestor].get().role != NodeRole::Layout
                || ancestor == root
                || self.popups.contains(&ancestor)
                || (self.metadatas.get(&ancestor))
                    .is_some_and(|metadata| metadata.rel_position.is_some())
        })
    }

    /// Remembers what changed in nodes that are not placed, for when they are.
    fn defer_unplaced_layout(
        &mut self,
        measure: &HashSet<u64>,
        placement: &HashSet<u64>,
        transform: &HashSet<u64>,
        placed: impl Fn(&Self, NodeId) -> bool,
    ) {
        self.defer_unplaced_layout_paths(measure.iter().copied(), false, &placed);
        self.defer_unplaced_layout_paths(placement.iter().copied(), true, &placed);
        for key in transform {
            if let Some(&id) = self.node_ids_by_instance_key.get(key)
                && !placed(self, id)
                && let Some(metadata) = self.metadatas.get_mut(&id)
            {
                metadata.geometry_initialized = false;
            }
        }
    }

    fn defer_unplaced_layout_paths(
        &mut self,
        keys: impl Iterator<Item = u64>,
        placement_only: bool,
        placed: &impl Fn(&Self, NodeId) -> bool,
    ) {
        if self.layout_snapshots.entries.is_empty() {
            return;
        }
        let mut visited = HashSet::default();
        for key in keys {
            let Some(&node_id) = self.node_ids_by_instance_key.get(&key) else {
                continue;
            };
            let mut child = None;
            for id in node_id.ancestors(&self.tree) {
                let node = &self.tree[id];
                if node.get().role != NodeRole::Layout && node.parent().is_some() {
                    continue;
                }
                if placed(self, id) {
                    break;
                }
                let node = self.tree[id].get();
                let (key, popup) = (node.instance_key, node.popup.is_some());
                if self.layout_snapshots.entries.contains_key(&key) {
                    let invalidation = self.layout_snapshots.deferred.entry(key).or_default();
                    if let Some(child) = child {
                        if !invalidation.measure {
                            invalidation.children.insert(child);
                        }
                    } else if placement_only {
                        invalidation.placement = true;
                    } else {
                        invalidation.measure = true;
                        invalidation.children.clear();
                    }
                }
                if !visited.insert(id) || popup {
                    break;
                }
                child = Some(key);
            }
        }
    }

    pub(crate) fn focus_owner(&self) -> &FocusOwner {
        &self.focus_owner
    }

    pub(crate) fn focus_owner_mut(&mut self) -> &mut FocusOwner {
        &mut self.focus_owner
    }

    pub(crate) fn has_pending_focus_reveal(&self) -> bool {
        self.focus_owner.has_pending_reveal()
    }

    pub(crate) fn accessibility_dispatch_context(
        &mut self,
    ) -> (&ComponentNodeTree, &ComponentNodeMetaDatas, &mut FocusOwner) {
        (&self.tree, &self.metadatas, &mut self.focus_owner)
    }

    fn remove_position_observer(&mut self, node_id: NodeId) {
        self.position_observer_nodes.remove(&node_id);
        self.window_observer_nodes.remove(&node_id);
        self.pending_position_observers.remove(&node_id);
        self.forget_observer_space(node_id);
    }

    fn forget_observer_space(&mut self, node_id: NodeId) {
        if let Some(space) = self.observer_spaces.remove(&node_id)
            && let Some(observers) = self.space_observers.get_mut(&space)
        {
            observers.remove(&node_id);
            if observers.is_empty() {
                self.space_observers.remove(&space);
            }
        }
    }

    fn sync_observer_space(&mut self, node_id: NodeId) {
        let space = self.tree.get(node_id).and_then(|node| {
            node.get()
                .interaction()
                .globally_positioned_handlers
                .iter()
                .any(|observer| matches!(observer.handler, GloballyPositionedHandler::InSpace(_)))
                .then(|| {
                    node_id.ancestors(&self.tree).find_map(|id| {
                        let node = self.tree[id].get();
                        (node.role == NodeRole::Layout && node.layout_coordinate_space)
                            .then_some(node.instance_key)
                    })
                })
                .flatten()
        });
        if self.observer_spaces.get(&node_id).copied() == space {
            return;
        }
        self.forget_observer_space(node_id);
        if let Some(space) = space {
            self.observer_spaces.insert(node_id, space);
            self.space_observers
                .entry(space)
                .or_default()
                .insert(node_id);
        }
    }

    fn collect_globally_positioned_invocations(&mut self, viewport: PxSize) {
        let mut candidates = std::mem::take(&mut self.pending_position_observers);
        for &node_id in &candidates {
            self.sync_observer_space(node_id);
        }
        if self.observer_viewport != Some(viewport) {
            candidates.extend(
                self.window_observer_nodes
                    .iter()
                    .filter(|id| {
                        self.tree.get(**id).is_some_and(|node| {
                            node.get()
                                .interaction()
                                .globally_positioned_handlers
                                .iter()
                                .any(|observer| {
                                    matches!(
                                        observer.handler,
                                        GloballyPositionedHandler::Visible(_)
                                    )
                                })
                        })
                    })
                    .copied(),
            );
            self.observer_viewport = Some(viewport);
        }
        let changed = &self.metadatas.geometry_changed;
        // Counter-translated descendants can retain window geometry while
        // changing their position within a moving coordinate space.
        if self.space_observers.len() < changed.len() {
            for (space, observers) in &self.space_observers {
                if self
                    .node_ids_by_instance_key
                    .get(space)
                    .is_some_and(|id| changed.contains(id))
                {
                    candidates.extend(observers.iter().copied());
                }
            }
        } else {
            for &node_id in changed {
                if let Some(observers) = self
                    .tree
                    .get(node_id)
                    .and_then(|node| self.space_observers.get(&node.get().instance_key))
                {
                    candidates.extend(observers.iter().copied());
                }
            }
        }
        if self.window_observer_nodes.len() < changed.len() {
            candidates.extend(
                self.window_observer_nodes
                    .iter()
                    .filter(|id| changed.contains(id))
                    .copied(),
            );
        } else {
            candidates.extend(
                changed
                    .iter()
                    .filter(|id| self.window_observer_nodes.contains(id))
                    .copied(),
            );
        }
        candidates.extend(self.metadatas.size_changed.iter().copied());
        let observer_candidates = candidates.len();
        let mut invocations = Vec::new();
        for node_id in candidates {
            let Some(node_ref) = self.tree.get(node_id) else {
                continue;
            };
            let node = node_ref.get();
            if node.interaction().globally_positioned_handlers.is_empty() {
                continue;
            }
            let Some(metadata) = self.metadatas.get(&node_id) else {
                continue;
            };
            let Some(position) = metadata.abs_position else {
                if let Some(previous) = self.last_global_rects.remove(&node.instance_key) {
                    for observer in &node.interaction().globally_positioned_handlers {
                        let seen = previous.observations.iter().find(|(before, geometry)| {
                            geometry.visible.is_some()
                                && before.inside_layouts == observer.inside_layouts
                        });
                        if let GloballyPositionedHandler::Visible(_) = observer.handler
                            && let Some((_, geometry)) = seen
                        {
                            let mut geometry = *geometry;
                            geometry.visible = None;
                            invocations.push((observer.handler, geometry));
                        }
                    }
                }
                continue;
            };
            let node_size = metadata.computed_data.unwrap_or(ComputedData::ZERO);
            let node_transform = metadata.local_to_window.unwrap_or_else(|| {
                crate::LocalToWindow::new(1.0, position).expect("unit scale is a valid transform")
            });
            let parent = geometry_parent(&self.tree, node_id).and_then(|parent| {
                let parent = self.metadatas.get(&parent)?;
                let bounds = parent.draw_layout.content_bounds()?;
                let transform = parent
                    .local_to_window
                    .or_else(|| crate::LocalToWindow::new(1.0, parent.abs_position?))?;
                Some(crate::ParentCoordinates {
                    local_size: bounds.size.into(),
                    local_to_window: transform.with_local_origin(bounds.position),
                    clip: metadata.event_clip_bounds,
                })
            });
            let observe = |observer: PositionObserver| {
                let inner = metadata.draw_layout.bounds_inside(observer.inside_layouts);
                let origin = inner.map_or(PxPosition::ZERO, |bounds| bounds.position);
                let size = inner.map_or(node_size, |bounds| bounds.size);
                let transform = node_transform.with_local_origin(origin);
                let precise = transform.map_rect(crate::FloatRect::from_position_size(
                    PxPosition::ZERO,
                    PxSize::new(size.width, size.height),
                ));
                node::GeometryObservation {
                    rounded: if transform.scale() == 1.0 {
                        let position = if inner.is_some() {
                            transform.translation()
                        } else {
                            position
                        };
                        PxRect {
                            x: position.x_px(),
                            y: position.y_px(),
                            width: size.width,
                            height: size.height,
                        }
                    } else {
                        precise.outward()
                    },
                    precise,
                    visible: precise
                        .intersection(metadata.event_clip_bounds.unwrap_or(precise))
                        .and_then(|bounds| {
                            bounds.intersection(crate::FloatRect::from_position_size(
                                PxPosition::ZERO,
                                viewport,
                            ))
                        }),
                    transform,
                    coordinates: crate::LayoutCoordinates {
                        local_size: PxSize::new(size.width, size.height),
                        local_to_window: transform,
                        clip: metadata.event_clip_bounds,
                        parent,
                    },
                    content_coordinates: match observer.handler {
                        GloballyPositionedHandler::ContentCoordinates(_) => metadata
                            .draw_layout
                            .content_bounds()
                            .map(|bounds| crate::LayoutCoordinates {
                                local_size: bounds.size.into(),
                                local_to_window: node_transform.with_local_origin(bounds.position),
                                clip: metadata.event_clip_bounds,
                                parent: None,
                            }),
                        _ => None,
                    },
                    in_space: match observer.handler {
                        GloballyPositionedHandler::InSpace(_) => {
                            let local = crate::FloatRect::from_position_size(
                                origin,
                                PxSize::new(size.width, size.height),
                            );
                            layout_rect_in_space(&self.tree, &self.metadatas, node_id, local)
                                .unwrap_or(precise)
                        }
                        _ => precise,
                    },
                }
            };
            let previous = self.last_global_rects.get(&node.instance_key);
            let handlers = &node.interaction().globally_positioned_handlers;
            let mut observations = SmallVec::with_capacity(handlers.len());
            for &observer in handlers {
                let geometry = observe(observer);
                let before = previous.and_then(|previous| {
                    let mut before = previous.observations.iter();
                    before.find(|(before, _)| *before == observer)
                });
                if before.is_none_or(|(_, before)| observer.handler.changed(*before, geometry)) {
                    invocations.push((observer.handler, geometry));
                }
                observations.push((observer, geometry));
            }
            self.last_global_rects
                .insert(node.instance_key, GlobalPositionSnapshot { observations });
        }
        tracing::debug!(
            target: "compost_ui::frame_cost",
            callbacks = invocations.len(),
            candidates = observer_candidates,
            size_changes = self.metadatas.size_changed.len(),
            "position_observer_work"
        );
        self.pending_globally_positioned_invocations
            .extend(invocations);
    }

    pub(crate) fn take_pending_globally_positioned_invocations(
        &mut self,
    ) -> Vec<(GloballyPositionedHandler, node::GeometryObservation)> {
        std::mem::take(&mut self.pending_globally_positioned_invocations)
    }

    pub(crate) fn take_pending_focus_callback_invocations(
        &mut self,
    ) -> Vec<PendingFocusCallbackInvocation> {
        let notifications = self.focus_owner.take_pending_notifications();
        let Some(direction) = notifications.last().map(|last| last.direction) else {
            return Vec::new();
        };
        let mut invocations = Vec::new();

        for notification in notifications {
            let Some(node_id) = self
                .focus_owner
                .component_node_id_of(notification.handle_id)
            else {
                continue;
            };
            let Some(node_ref) = self.tree.get(node_id) else {
                continue;
            };
            let node = node_ref.get();

            let interaction = node.interaction();
            // Such a node only watches the focus below it, and is told as one that does.
            if interaction.focus_registration.is_some_and(|it| it.implied) {
                continue;
            }
            let changed = notification
                .changed
                .then_some(&interaction.focus_changed_handlers);
            for handler in changed
                .into_iter()
                .flatten()
                .chain(&interaction.focus_event_handlers)
            {
                invocations.push(PendingFocusCallbackInvocation::new(
                    *handler,
                    notification.state,
                    notification.direction,
                ));
            }
        }
        self.tell_focus_watchers(direction, &mut invocations);

        invocations
    }

    /// Tells the nodes with a focus callback but no focus registration, which have the state of the focus node nearest
    /// below them.
    fn tell_focus_watchers(
        &mut self,
        direction: Option<FocusDirection>,
        invocations: &mut Vec<PendingFocusCallbackInvocation>,
    ) {
        let mut watched = Vec::new();
        let mut state = FocusState::Inactive;
        let mut next = self.focus_owner.active_component_node_id();
        while let Some(node_ref) = next.and_then(|id| self.tree.get(id)) {
            let node = node_ref.get();
            let interaction = node.interaction();
            if let Some(registration) = interaction.focus_registration.filter(|it| !it.implied) {
                state = self.focus_owner.state_of(registration.id);
            } else if !interaction.focus_changed_handlers.is_empty()
                || !interaction.focus_event_handlers.is_empty()
            {
                watched.push((node.instance_key, state));
            }
            // What a popup shows is not part of what opened it.
            next = node_ref.parent().filter(|_| node.popup.is_none());
        }

        let previous =
            std::mem::replace(&mut self.watched_focus, watched.iter().copied().collect());
        let left = (previous.keys())
            .filter(|key| !self.watched_focus.contains_key(key))
            .map(|&key| (key, FocusState::Inactive));
        for (key, state) in left.chain(watched) {
            let Some(node_ref) =
                (self.node_ids_by_instance_key.get(&key)).and_then(|&id| self.tree.get(id))
            else {
                continue;
            };
            let interaction = node_ref.get().interaction();
            let changed =
                (previous.get(&key) != Some(&state)).then_some(&interaction.focus_changed_handlers);
            let handlers = changed.into_iter().flatten();
            invocations.extend(
                handlers
                    .chain(&interaction.focus_event_handlers)
                    .map(|&handler| PendingFocusCallbackInvocation::new(handler, state, direction)),
            );
        }
    }

    #[cfg(feature = "profiling")]
    pub fn profiler_nodes(&mut self) -> Vec<NodeMeta> {
        self.profiler_dirty_nodes
            .extend(std::mem::take(&mut self.metadatas.profiling_dirty));
        self.profiler_dirty_nodes
            .extend(self.metadatas.geometry_changed.iter().copied());
        for node_id in std::mem::take(&mut self.profiler_dirty_nodes) {
            let Some(node) = self.tree.get(node_id).filter(|node| !node.is_removed()) else {
                self.profiler_nodes_cache.remove(&node_id);
                continue;
            };
            let metadata = self.metadatas.get(&node_id);
            self.profiler_nodes_cache.insert(
                node_id,
                NodeMeta {
                    node_id: node_id.to_string(),
                    instance_key: node.get().instance_key,
                    parent: node.parent().map(|id| id.to_string()),
                    fn_name: Some(node.get().fn_name.to_owned()),
                    source: self.call_profile_source(node.get().instance_key),
                    callsite: self.call_profile_callsite(node.get().instance_key),
                    abs_pos: metadata
                        .and_then(|metadata| metadata.abs_position)
                        .map(|position| (position.x_px().0, position.y_px().0)),
                    size: metadata
                        .and_then(|metadata| metadata.computed_data)
                        .map(|size| (size.width.0, size.height.0)),
                    layout_cache_hit: metadata.map(|metadata| metadata.layout_cache_hit),
                },
            );
        }
        self.profiler_nodes_cache.values().cloned().collect()
    }

    /// Tells the targets of [`crate::file_drag`] what became of the files over the window since the last frame.
    fn dispatch_file_drag(&mut self) {
        use crate::file_drag::{FileDragFrame, FileDragStep};

        let host = crate::file_drag::window_file_drag();
        let Some(frame) = host.begin() else { return };
        let FileDragFrame {
            mut session,
            position,
            dropped,
            ends,
        } = frame;
        let targets: Vec<_> = (self.node_ids_by_instance_key.iter())
            .filter(|(_, id)| {
                self.tree.get(**id).is_some_and(|node| {
                    let mut actions = node.get().modifier.ordered_actions();
                    node.get().role == NodeRole::Layout
                        && actions
                            .any(|action| matches!(action, OrderedModifierAction::FileDrop(_)))
                })
            })
            .map(|(key, id)| (*key, *id))
            .collect();
        let files = session.files.clone();
        for &(key, id) in &targets {
            if session.knowing.insert(key) {
                self.tell_file_target(id, FileDragStep::Started, &files);
            }
        }
        let find = |key: Option<u64>| {
            let key = key?;
            targets.iter().find(|target| target.0 == key).copied()
        };
        let under = self
            .pointer_index
            .hit_path(&self.tree, &self.metadatas, position)
            .into_iter()
            .rev()
            .find_map(|id| targets.iter().find(|target| target.1 == id).copied());
        if session.over != under.map(|target| target.0) {
            if let Some((_, id)) = find(session.over) {
                self.tell_file_target(id, FileDragStep::Exited, &files);
            }
            if let Some((_, id)) = under {
                self.tell_file_target(id, FileDragStep::Entered, &files);
            }
            session.over = under.map(|target| target.0);
            session.last = None;
        }
        if let (Some((_, id)), Some(position)) = (under, position) {
            let local = resolve_node_input_context(&self.tree, &self.metadatas, id)
                .map_or(position, |context| {
                    context.local_to_window.inverse_point(position)
                });
            if session.last != Some(position) {
                session.last = Some(position);
                self.tell_file_target(id, FileDragStep::Moved(local), &files);
            }
            if let Some(dropped) = &dropped {
                self.tell_file_target(id, FileDragStep::Dropped(local), dropped);
            }
        }
        if !ends {
            host.keep(session);
            return;
        }
        for (key, id) in targets {
            if session.knowing.contains(&key) {
                self.tell_file_target(id, FileDragStep::Ended, &files);
            }
        }
    }

    fn tell_file_target(
        &mut self,
        node_id: NodeId,
        step: crate::file_drag::FileDragStep,
        files: &std::rc::Rc<[crate::file_drag::DraggedFile]>,
    ) {
        let Some(context) = resolve_node_input_context(&self.tree, &self.metadatas, node_id) else {
            return;
        };
        let node = self.tree.get(node_id).expect("file target").get();
        let boundary = nearest_replay_boundary_instance_key(node_id, &self.tree);
        let _node = push_current_node_with_instance_logic_id(
            node_id,
            context.instance_logic_id,
            context.fn_name,
        );
        let _instance = push_current_component_instance_key(boundary);
        let _phase = push_phase(RuntimePhase::Input);
        let _focus = bind_focus_owner(&mut self.focus_owner);
        for action in node.modifier.ordered_actions() {
            if let OrderedModifierAction::FileDrop(target) = action {
                target.on_file_drag(crate::file_drag::FileDrag {
                    step,
                    files: files.clone(),
                });
            }
        }
    }

    fn dispatch_pointer_input(
        &mut self,
        root_node: indextree::NodeId,
        pointer_changes: &mut [PointerChange],
        cursor_position: &mut Option<PxPosition>,
        modifiers: winit::keyboard::ModifiersState,
    ) -> WindowRequests {
        let mut window_requests = WindowRequests::default();
        self.pointer_index.invalidate(
            &self.tree,
            &self.changed_frame_nodes,
            &self.removed_frame_nodes,
        );
        self.pointer_work.0 = self.pointer_index.update(&self.tree, &self.metadatas) as u64;
        self.pointer_index
            .begin_dispatch(self.popup_layers.modal, &self.popup_layers.ordered);
        self.active_pointer_paths.retain(|_, path| {
            path.last().is_none_or(|key| {
                self.node_ids_by_instance_key.get(key).is_some_and(|id| {
                    self.metadatas
                        .get(id)
                        .is_some_and(|metadata| metadata.abs_position.is_some())
                })
            })
        });
        self.active_pointer_positions
            .retain(|pointer, _| self.active_pointer_paths.contains_key(pointer));
        let dirty = crate::runtime::take_pointer_dirty_nodes();
        let mut selected: HashSet<_> = dirty
            .into_iter()
            .filter_map(|key| self.node_ids_by_instance_key.get(&key).copied())
            .collect();
        if let Some(capture) = crate::pointer_input::mouse_capture() {
            selected.insert(capture.node);
        }
        for path in self.active_pointer_paths.values() {
            selected.extend(
                path.iter()
                    .filter_map(|key| self.node_ids_by_instance_key.get(key).copied()),
            );
        }
        for change in pointer_changes.iter() {
            selected.extend(
                self.pointer_index
                    .sample_targets(
                        &self.tree,
                        &self.metadatas,
                        change.resolved_position(*cursor_position),
                    )
                    .iter()
                    .copied(),
            );
            selected.extend(self.pointer_index.press_path(
                &self.tree,
                &self.metadatas,
                change.resolved_position(*cursor_position),
                change,
            ));
        }
        let final_position = *cursor_position;
        window_requests.keyboard_scroll_pointer = final_position;
        let path = self
            .pointer_index
            .hit_path(&self.tree, &self.metadatas, final_position);
        let next_pointer = final_position.map(|position| StationaryPointer {
            position,
            modifiers,
            targets: path
                .iter()
                .copied()
                .chain(
                    self.active_pointer_paths
                        .get(&MOUSE_POINTER_ID)
                        .into_iter()
                        .flatten()
                        .filter_map(|key| self.node_ids_by_instance_key.get(key).copied())
                        .filter(|id| !path.contains(id)),
                )
                .filter_map(|id| {
                    let metadata = self.metadatas.get(&id)?;
                    Some(StationaryPointerTarget {
                        instance: self.tree.get(id)?.get().instance_key,
                        transform: metadata.local_to_window,
                        modifier_transforms: metadata.input_transforms.as_deref().cloned(),
                        layout: metadata.draw_layout.layers.clone(),
                    })
                })
                .collect(),
        });
        let refresh_position = self
            .stationary_pointer
            .as_ref()
            .zip(next_pointer.as_ref())
            .filter(|(previous, next)| {
                previous.position == next.position && previous.targets != next.targets
            })
            .map(|(_, next)| next.position);
        let skip_stable_dispatch = pointer_changes.is_empty()
            && selected.is_empty()
            && !self.pointer_index.has_pending_dispatch()
            && self.stationary_pointer == next_pointer;
        self.stationary_pointer = next_pointer;
        let mut icon = None;
        for id in path {
            let hovered = self.tree.get(id).and_then(|node| {
                let metadata = self.metadatas.get(&id)?;
                resolve_node_hover_cursor_icon(
                    node.get(),
                    metadata.base_abs_position?,
                    metadata.computed_data?,
                    final_position?,
                    metadata.local_to_window.unwrap_or_default(),
                    metadata,
                )
            });
            if let Some((own, overrides)) = hovered {
                icon = Some(own);
                if overrides {
                    break;
                }
            }
        }
        window_requests.cursor_icon = icon.unwrap_or_default();
        if skip_stable_dispatch {
            return window_requests;
        }
        let plan = self.pointer_index.plan(
            &self.tree,
            &self.metadatas,
            final_position,
            selected.into_iter(),
        );
        self.pointer_work
            .1
            .extend(plan.nodes.values().map(|node| node.context.instance_key));
        for node in plan.nodes.values() {
            crate::runtime::clear_phase_state_reads(
                node.context.instance_key,
                crate::runtime::ReadPhase::Pointer,
            );
        }
        if let Some(position) = refresh_position
            && !pointer_changes
                .first()
                .is_some_and(|change| matches!(change.content, CursorEventContent::Moved(_)))
        {
            let mut change = PointerChange::new(
                crate::runtime::frame_time(),
                MOUSE_POINTER_ID,
                CursorEventContent::Moved(position),
                crate::cursor::GestureState::TapCandidate,
            );
            self.dispatch_pointer_sample(
                root_node,
                std::slice::from_mut(&mut change),
                cursor_position,
                modifiers,
                &plan,
                &mut window_requests,
            );
            if pointer_changes.is_empty() {
                return window_requests;
            }
        }
        let mut last_position = None;
        for change in pointer_changes {
            if matches!(&change.content, CursorEventContent::Pressed(_))
                && !change.content.is_navigation_button()
            {
                self.focus_owner.observe_pointer_press(change.timestamp);
                if let Some(position) = change.resolved_position(final_position) {
                    self.dismiss_popups_outside(position);
                }
            }
            if matches!(change.content, CursorEventContent::Scroll(_))
                && change.scroll_discrete.is_none()
            {
                change.scroll_discrete = Some(change.is_discrete_scroll());
            }
            if matches!(
                &change.content,
                CursorEventContent::Scroll(scroll)
                    if scroll.delta_x.is_finite()
                        && scroll.delta_y.is_finite()
                        && (scroll.delta_x != 0.0 || scroll.delta_y != 0.0)
            ) {
                self.focus_owner.cancel_pending_reveal_for_scroll();
            }
            let mut position = change.resolved_position(final_position);
            last_position = Some(position);
            self.dispatch_pointer_sample(
                root_node,
                std::slice::from_mut(change),
                &mut position,
                modifiers,
                &plan,
                &mut window_requests,
            );
        }
        if last_position != Some(final_position) {
            self.dispatch_pointer_sample(
                root_node,
                &mut [],
                cursor_position,
                modifiers,
                &plan,
                &mut window_requests,
            );
        }
        window_requests
    }

    /// A dismissing press belongs to the menu until release. If the press
    /// switches menus, its new trigger requested focus while the first menu
    /// still held it. Return focus to that trigger when the first menu closes.
    fn menu_press(&mut self, change: &PointerChange, path: &[u64]) {
        let Some((modal, restore)) = self.popup_layers.modal_focus.last_mut() else {
            return;
        };
        if !self.tree[*modal]
            .get()
            .popup
            .as_ref()
            .is_some_and(|popup| popup.menu)
        {
            return;
        }
        if path.is_empty() {
            // Do not hit-test the release against the newly exposed content.
            self.active_pointer_paths
                .insert(change.pointer_id, Vec::new());
        } else if matches!(
            change.content,
            CursorEventContent::Pressed(crate::cursor::PressKeyEventType::Left)
        ) && let Some(target) = path.iter().rev().find_map(|key| {
            let id = *self.node_ids_by_instance_key.get(key)?;
            let registration = self.tree[id].get().interaction().focus_registration?;
            (registration.kind == crate::focus::FocusRegistrationKind::Target
                && blocked_by_modal(&self.tree, Some(*modal), id))
            .then_some(registration.id)
        }) {
            *restore = Some(target);
        }
    }

    fn dispatch_pointer_sample(
        &mut self,
        _root_node: indextree::NodeId,
        pointer_changes: &mut [PointerChange],
        cursor_position: &mut Option<PxPosition>,
        modifiers: winit::keyboard::ModifiersState,
        plan: &PointerDispatchPlan,
        window_requests: &mut WindowRequests,
    ) {
        let node_ids_preorder = &plan.preorder;
        let node_ids_postorder = &plan.postorder;
        let live_consumption = Rc::new(RefCell::new(crate::cursor::PointerConsumption::default()));
        for change in pointer_changes.iter_mut() {
            change.live_consumption = Some(live_consumption.clone());
        }
        let mut pointer_change_paths = build_pointer_change_paths(
            &self.pointer_index,
            &self.tree,
            &self.metadatas,
            pointer_changes,
            *cursor_position,
            &mut self.active_pointer_paths,
        );
        if let Some(key) = crate::pointer_input::mouse_capture()
            .and_then(|capture| self.tree.get(capture.node))
            .map(|node| node.get().instance_key)
        {
            for (change, path) in pointer_changes.iter().zip(&mut pointer_change_paths) {
                if change.pointer_id == MOUSE_POINTER_ID
                    && !change.content.is_navigation_button()
                    && !path.contains(&key)
                {
                    path.push(key);
                }
            }
        }
        for (change, path) in pointer_changes.iter().zip(&pointer_change_paths) {
            if matches!(change.content, CursorEventContent::Pressed(_))
                && !change.content.is_navigation_button()
            {
                self.menu_press(change, path);
            }
            if matches!(
                change.content,
                CursorEventContent::Pressed(crate::cursor::PressKeyEventType::Left)
            ) && let Some(id) = self.focus_owner.clear_on_pointer_outside()
                && let Some(node) = self
                    .focus_owner
                    .component_node_id_of(id)
                    .and_then(|node| self.tree.get(node))
                && !path.contains(&node.get().instance_key)
                && !path
                    .first()
                    .and_then(|key| self.node_ids_by_instance_key.get(key))
                    .and_then(|&id| self.tree.get(id))
                    .and_then(|node| node.get().popup.as_deref())
                    .is_some_and(|popup| !popup.modal && popup.preserve_focus_on_pointer_press)
            {
                self.focus_owner.clear_focus(id);
            }
            if change.content.is_navigation_button() {
                continue;
            }
            if self.active_pointer_paths.contains_key(&change.pointer_id) {
                self.active_pointer_positions.insert(
                    change.pointer_id,
                    change.resolved_position(*cursor_position),
                );
            } else {
                self.active_pointer_positions.remove(&change.pointer_id);
            }
        }

        for node_id in node_ids_preorder.iter().copied() {
            let Some(node) = self.tree.get(node_id).map(|n| n.get()) else {
                continue;
            };
            let mut dispatch_ctx = PointerInputDispatchContext {
                tree: &self.tree,
                metadatas: &self.metadatas,
                cursor_position: &mut *cursor_position,
                pointer_changes: &mut *pointer_changes,
                pointer_change_paths: &pointer_change_paths,
                nodes: &plan.nodes,
                active_pointer_paths: &self.active_pointer_paths,
                active_pointer_positions: &self.active_pointer_positions,
                modifiers,
                pointer_index: &self.pointer_index,
                window_requests: &mut *window_requests,
                focus_owner: &mut self.focus_owner,
            };
            dispatch_pointer_modifiers_for_node_pass(
                &mut dispatch_ctx,
                node_id,
                PointerEventPass::Initial,
            );
            let handlers = &node.interaction().pointer_preview_handlers;
            for handler in handlers {
                let mut dispatch_ctx = PointerInputDispatchContext {
                    tree: &self.tree,
                    metadatas: &self.metadatas,
                    cursor_position: &mut *cursor_position,
                    pointer_changes: &mut *pointer_changes,
                    pointer_change_paths: &pointer_change_paths,
                    nodes: &plan.nodes,
                    active_pointer_paths: &self.active_pointer_paths,
                    active_pointer_positions: &self.active_pointer_positions,
                    modifiers,
                    pointer_index: &self.pointer_index,
                    window_requests: &mut *window_requests,
                    focus_owner: &mut self.focus_owner,
                };
                run_pointer_handler_for_node(
                    &mut dispatch_ctx,
                    node_id,
                    PointerEventPass::Initial,
                    handler.as_ref(),
                );
            }
        }

        for node_id in node_ids_postorder.iter().copied() {
            let Some(node) = self.tree.get(node_id).map(|n| n.get()) else {
                continue;
            };
            let mut dispatch_ctx = PointerInputDispatchContext {
                tree: &self.tree,
                metadatas: &self.metadatas,
                cursor_position: &mut *cursor_position,
                pointer_changes: &mut *pointer_changes,
                pointer_change_paths: &pointer_change_paths,
                nodes: &plan.nodes,
                active_pointer_paths: &self.active_pointer_paths,
                active_pointer_positions: &self.active_pointer_positions,
                modifiers,
                pointer_index: &self.pointer_index,
                window_requests: &mut *window_requests,
                focus_owner: &mut self.focus_owner,
            };
            dispatch_pointer_modifiers_for_node_pass(
                &mut dispatch_ctx,
                node_id,
                PointerEventPass::Main,
            );
            let handlers = &node.interaction().pointer_handlers;
            for handler in handlers {
                let mut dispatch_ctx = PointerInputDispatchContext {
                    tree: &self.tree,
                    metadatas: &self.metadatas,
                    cursor_position: &mut *cursor_position,
                    pointer_changes: &mut *pointer_changes,
                    pointer_change_paths: &pointer_change_paths,
                    nodes: &plan.nodes,
                    active_pointer_paths: &self.active_pointer_paths,
                    active_pointer_positions: &self.active_pointer_positions,
                    modifiers,
                    pointer_index: &self.pointer_index,
                    window_requests: &mut *window_requests,
                    focus_owner: &mut self.focus_owner,
                };
                run_pointer_handler_for_node(
                    &mut dispatch_ctx,
                    node_id,
                    PointerEventPass::Main,
                    handler.as_ref(),
                );
            }
        }

        for node_id in node_ids_preorder.iter().copied() {
            let Some(node) = self.tree.get(node_id).map(|n| n.get()) else {
                continue;
            };
            let mut dispatch_ctx = PointerInputDispatchContext {
                tree: &self.tree,
                metadatas: &self.metadatas,
                cursor_position: &mut *cursor_position,
                pointer_changes: &mut *pointer_changes,
                pointer_change_paths: &pointer_change_paths,
                nodes: &plan.nodes,
                active_pointer_paths: &self.active_pointer_paths,
                active_pointer_positions: &self.active_pointer_positions,
                modifiers,
                pointer_index: &self.pointer_index,
                window_requests: &mut *window_requests,
                focus_owner: &mut self.focus_owner,
            };
            dispatch_pointer_modifiers_for_node_pass(
                &mut dispatch_ctx,
                node_id,
                PointerEventPass::Final,
            );
            let handlers = &node.interaction().pointer_final_handlers;
            for handler in handlers {
                let mut dispatch_ctx = PointerInputDispatchContext {
                    tree: &self.tree,
                    metadatas: &self.metadatas,
                    cursor_position: &mut *cursor_position,
                    pointer_changes: &mut *pointer_changes,
                    pointer_change_paths: &pointer_change_paths,
                    nodes: &plan.nodes,
                    active_pointer_paths: &self.active_pointer_paths,
                    active_pointer_positions: &self.active_pointer_positions,
                    modifiers,
                    pointer_index: &self.pointer_index,
                    window_requests: &mut *window_requests,
                    focus_owner: &mut self.focus_owner,
                };
                run_pointer_handler_for_node(
                    &mut dispatch_ctx,
                    node_id,
                    PointerEventPass::Final,
                    handler.as_ref(),
                );
            }
        }
    }

    fn dispatch_keyboard_event(
        &mut self,
        root_node: NodeId,
        queued: QueuedInput,
        window_requests: &mut WindowRequests,
    ) -> Option<FocusDirection> {
        let route = self.keyboard_input_route(root_node);
        let local_path = &route.path[route.local_start..];
        let mut events = vec![queued.event];
        let mut context = KeyboardInputDispatchContext {
            tree: &self.tree,
            metadatas: &self.metadatas,
            keyboard_events: &mut events,
            modifiers: queued.modifiers,
            timestamp: queued.timestamp,
            ime_client: self.focus_owner.active_handle_id(),
            window_requests,
            focus_owner: &mut self.focus_owner,
        };
        for (index, node_id) in route.path.iter().copied().enumerate() {
            let Some(node) = context.tree.get(node_id).map(|node| node.get()) else {
                continue;
            };
            let local = index >= route.local_start;
            for action in node.modifier.ordered_actions() {
                if let OrderedModifierAction::KeyboardPreviewInput(modifier) = action
                    && (local || modifier.is_window_shortcut_handler())
                {
                    run_keyboard_input_for_node(&mut context, node_id, |input| {
                        modifier.on_keyboard_input(input)
                    });
                }
            }
            if local {
                for handler in &node.interaction().keyboard_preview_handlers {
                    run_keyboard_input_for_node(&mut context, node_id, handler.as_ref());
                }
            }
        }
        for node_id in local_path.iter().rev().copied() {
            let Some(node) = context.tree.get(node_id).map(|node| node.get()) else {
                continue;
            };
            for action in node.modifier.ordered_actions() {
                if let OrderedModifierAction::KeyboardInput(modifier) = action {
                    run_keyboard_input_for_node(&mut context, node_id, |input| {
                        modifier.on_keyboard_input(input)
                    });
                }
            }
            for handler in &node.interaction().keyboard_handlers {
                run_keyboard_input_for_node(&mut context, node_id, handler.as_ref());
            }
        }
        use winit::keyboard::{Key, NamedKey};
        if context.keyboard_events.iter().any(|event| {
            event.state.is_pressed()
                && matches!(
                    event.logical_key,
                    Key::Named(
                        NamedKey::PageUp | NamedKey::PageDown | NamedKey::Home | NamedKey::End
                    )
                )
        }) {
            let hovered = self.pointer_index.hit_path(
                context.tree,
                context.metadatas,
                context.window_requests.keyboard_scroll_pointer,
            );
            let mut candidates: Vec<_> = route
                .popup
                .unwrap_or(root_node)
                .descendants(context.tree)
                .filter(|id| {
                    !local_path.contains(id)
                        && !blocked_by_modal(context.tree, self.popup_layers.modal, *id)
                })
                .filter_map(|id| {
                    let node = context.tree.get(id)?.get();
                    let modifier = node.modifier.ordered_actions().into_iter().find_map(
                        |action| match action {
                            OrderedModifierAction::KeyboardInput(modifier)
                                if modifier.scroll_navigation_fallback() =>
                            {
                                Some(modifier)
                            }
                            _ => None,
                        },
                    )?;
                    let bounds = component_node_bounds_precise(context.metadatas, id)?;
                    let hover_priority = hovered.iter().position(|hovered| *hovered == id);
                    Some((id, modifier, hover_priority, bounds.width * bounds.height))
                })
                .collect();
            candidates.sort_by(|left, right| {
                right
                    .2
                    .cmp(&left.2)
                    .then_with(|| right.3.total_cmp(&left.3))
            });
            for (id, modifier, _, _) in candidates {
                run_keyboard_input_for_node(&mut context, id, |input| {
                    modifier.on_keyboard_input(input)
                });
                if context.keyboard_events.is_empty() {
                    break;
                }
            }
        }
        let retry = dispatch_default_focus_keyboard_navigation(
            context.tree,
            context.keyboard_events,
            context.modifiers,
            context.focus_owner,
        );
        let dismiss_escape = events.iter().any(|event| {
            event.state.is_pressed()
                && (event.logical_key == Key::Named(NamedKey::Escape)
                    || event.physical_key
                        == winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape))
        }) && self.dismiss_popup_on_escape(route.popup);
        if !dismiss_escape && !events.is_empty() {
            let _phase = push_phase(RuntimePhase::Input);
            let _focus = bind_focus_owner(&mut self.focus_owner);
            for event in &events {
                crate::keyboard_state::dispatch_window_key(event, queued.modifiers);
            }
        }
        retry
    }

    fn dispatch_clipboard_action(&mut self, root_node: NodeId, request: QueuedClipboardAction) {
        let route = self.keyboard_input_route(root_node);
        let mut response = None;
        for node_id in route.path[route.local_start..].iter().rev().copied() {
            let Some(context) = resolve_node_input_context(&self.tree, &self.metadatas, node_id)
            else {
                continue;
            };
            let node = self.tree.get(node_id).expect("focused node").get();
            for action in node.modifier.ordered_actions() {
                if let OrderedModifierAction::ClipboardInput(modifier) = action {
                    let boundary = nearest_replay_boundary_instance_key(node_id, &self.tree);
                    let _node = push_current_node_with_instance_logic_id(
                        node_id,
                        context.instance_logic_id,
                        context.fn_name,
                    );
                    let _instance = push_current_component_instance_key(boundary);
                    let _phase = push_phase(RuntimePhase::Input);
                    let _focus = bind_focus_owner(&mut self.focus_owner);
                    modifier.on_clipboard_input(ClipboardInput {
                        action: &request.action,
                        response: &mut response,
                    });
                    if response.is_some() {
                        break;
                    }
                }
            }
            if response.is_some() {
                break;
            }
        }
        (request.reply)(response.unwrap_or(ClipboardResponse::Ignored));
    }

    fn dispatch_ime_input(
        &mut self,
        root_node: NodeId,
        events: &mut Vec<crate::ime_state::ImeEvent>,
        window_requests: &mut WindowRequests,
    ) {
        let route = self.keyboard_input_route(root_node);
        let path = &route.path[route.local_start..];
        let client = self.focus_owner.active_handle_id();
        let mut pending = std::mem::take(events)
            .into_iter()
            .filter_map(|(source, event)| {
                source
                    .is_none_or(|source| Some(source) == client)
                    .then_some(event)
            })
            .collect();
        let mut context = ImeInputDispatchContext {
            tree: &self.tree,
            metadatas: &self.metadatas,
            ime_events: &mut pending,
            window_requests,
            focus_owner: &mut self.focus_owner,
            client,
        };
        for node_id in path.iter().copied() {
            let Some(node) = self.tree.get(node_id).map(|node| node.get()) else {
                continue;
            };
            for action in node.modifier.ordered_actions() {
                if let OrderedModifierAction::ImePreviewInput(modifier) = action {
                    context.run(node_id, |input| modifier.on_ime_input(input));
                }
            }
            for handler in &node.interaction().ime_preview_handlers {
                context.run(node_id, handler.as_ref());
            }
        }
        for node_id in path.iter().rev().copied() {
            let Some(node) = self.tree.get(node_id).map(|node| node.get()) else {
                continue;
            };
            for action in node.modifier.ordered_actions() {
                if let OrderedModifierAction::ImeInput(modifier) = action {
                    context.run(node_id, |input| modifier.on_ime_input(input));
                }
            }
            for handler in &node.interaction().ime_handlers {
                context.run(node_id, handler.as_ref());
            }
        }
    }

    fn queue_focused_input(
        &mut self,
        keyboard: Vec<QueuedInput>,
        ime: Vec<QueuedInput<crate::ime_state::ImeEvent>>,
    ) {
        self.pending_focused_input
            .extend(keyboard.into_iter().map(QueuedFocusedInput::Keyboard));
        self.pending_focused_input
            .extend(ime.into_iter().map(QueuedFocusedInput::Ime));
        self.pending_focused_input.extend(
            clipboard::take_requests()
                .into_iter()
                .map(QueuedFocusedInput::Clipboard),
        );
        self.pending_focused_input
            .make_contiguous()
            .sort_by_key(QueuedFocusedInput::sequence);
    }

    fn dispatch_pending_focused_input(
        &mut self,
        root: NodeId,
        requests: &mut WindowRequests,
    ) -> Option<FocusDirection> {
        let mut events = std::mem::take(&mut self.pending_focused_input);
        let retry = if self.focus_owner.keyboard_is_deferred() {
            None
        } else {
            drain_pending_focused_input(&mut events, |event| {
                let cause = match &event {
                    QueuedFocusedInput::Ime(event) => {
                        let (client, event) = &event.event;
                        (client.is_none_or(|client| {
                            Some(client) == self.focus_owner.active_handle_id()
                        }) && !matches!(
                            event,
                            winit::event::Ime::Enabled | winit::event::Ime::Disabled
                        ))
                        .then_some(winit::event::ImeChangeCause::InputMethod)
                    }
                    _ => Some(winit::event::ImeChangeCause::Other),
                };
                let retry = match event {
                    QueuedFocusedInput::Keyboard(event) => {
                        self.dispatch_keyboard_event(root, event, requests)
                    }
                    QueuedFocusedInput::Clipboard(request) => {
                        self.dispatch_clipboard_action(root, request);
                        None
                    }
                    QueuedFocusedInput::Ime(event) => {
                        self.dispatch_ime_input(root, &mut vec![event.event], requests);
                        None
                    }
                };
                if let (Some(request), Some(cause)) = (&mut requests.ime_request, cause) {
                    request.change_cause = cause;
                }
                self.focus_owner.commit_pending();
                (retry, self.focus_owner.keyboard_is_deferred())
            })
        };
        self.pending_focused_input = events;
        if retry.is_some()
            || self.focus_owner.keyboard_is_deferred()
            || self.focus_owner.has_pending_navigation()
        {
            requests.ime_request = None;
        } else {
            let cause = requests
                .ime_request
                .as_ref()
                .map_or(winit::event::ImeChangeCause::Other, |request| {
                    request.change_cause
                });
            self.dispatch_ime_input(root, &mut Vec::new(), requests);
            if let Some(request) = &mut requests.ime_request {
                request.change_cause = cause;
            }
        }
        retry
    }

    pub(crate) fn flush_focused_input(
        &mut self,
        cursor: &mut crate::cursor::CursorState,
        modifiers: winit::keyboard::ModifiersState,
        keyboard: Vec<QueuedInput>,
        ime: Vec<QueuedInput<crate::ime_state::ImeEvent>>,
    ) -> WindowRequests {
        self.queue_focused_input(keyboard, ime);
        let Some(root) = self.tree.get_node_id_at(NonZero::<usize>::MIN) else {
            return WindowRequests::default();
        };
        if self
            .metadatas
            .get(&root)
            .is_none_or(|metadata| metadata.computed_data.is_none())
        {
            return WindowRequests::default();
        }
        let mut pointer = cursor.take_events();
        let mut position = cursor.position();
        let mut requests =
            self.dispatch_pointer_input(root, &mut pointer, &mut position, modifiers);
        self.focus_owner.commit_pending();
        if self.focus_owner.keyboard_is_deferred() || self.focus_owner.has_pending_navigation() {
            requests.ime_request = None;
            return requests;
        }
        let retry = self.dispatch_pending_focused_input(root, &mut requests);
        self.focus_owner.retain_navigation_retry(retry);
        requests
    }

    fn dispatch_post_layout_focus(
        &mut self,
        root_node: NodeId,
        keyboard_events: Vec<QueuedInput>,
        ime_events: Vec<QueuedInput<crate::ime_state::ImeEvent>>,
        retry_focus_move: Option<FocusDirection>,
        window_requests: &mut WindowRequests,
    ) -> (Option<FocusDirection>, bool) {
        self.focus_owner.commit_pending();
        let requested_move = self
            .focus_owner
            .take_pending_navigation()
            .or(retry_focus_move);
        let pending_focus_move_retry = requested_move.and_then(|direction| {
            match try_dispatch_focus_move_request(&self.tree, direction, &mut self.focus_owner) {
                FocusMoveRequestResult::Retry(direction) => Some(direction),
                FocusMoveRequestResult::Moved | FocusMoveRequestResult::NotHandled => None,
            }
        });
        self.queue_focused_input(keyboard_events, ime_events);
        let pending_focus_move_retry = pending_focus_move_retry
            .or_else(|| self.dispatch_pending_focused_input(root_node, window_requests));
        self.focus_owner
            .retain_navigation_retry(pending_focus_move_retry);
        let pending_keyboard_retry =
            needs_deferred_focus_retry(&self.focus_owner, !self.pending_focused_input.is_empty());
        (pending_focus_move_retry, pending_keyboard_retry)
    }

    pub(crate) fn has_deferred_layout_input(&self) -> bool {
        self.constraint_input.is_some()
    }

    fn clear_frame_structure_changes(&mut self) {
        let live_nodes = self.node_ids_by_instance_key.len();
        for (nodes, previous_count) in
            [&mut self.changed_frame_nodes, &mut self.removed_frame_nodes]
                .into_iter()
                .zip(&mut self.previous_structure_change_counts)
        {
            // Large journals pay for retained capacity only when the work recurs.
            let recent_count = nodes
                .len()
                .min(std::mem::replace(previous_count, nodes.len()));
            let capacity_limit = recent_count.min(live_nodes).max(64).saturating_mul(2);
            if nodes.capacity() > capacity_limit {
                *nodes = HashSet::default();
            } else {
                nodes.clear();
            }
        }
    }

    #[tracing::instrument(level = "debug", skip(self, params))]
    pub(crate) fn compute(
        &mut self,
        params: ComputeParams,
        mode: ComputeMode,
    ) -> (
        RenderGraph,
        WindowRequests,
        LayoutFrameDiagnostics,
        ComputeTimings,
        Option<FocusDirection>,
        bool,
        bool,
    ) {
        let mut stage_timer =
            tracing::enabled!(target: "compost_ui::frame_cost", tracing::Level::DEBUG)
                .then(Instant::now);
        self.metadatas.geometry_visits = 0;
        self.metadatas.geometry_changed.clear();
        self.metadatas.size_changed.clear();
        self.metadatas.placement_order_changed.clear();
        self.metadatas.paint_changed.clear();
        self.focus_owner.begin_layout();
        let ComputeParams {
            screen_size,
            mut cursor_position,
            mut pointer_changes,
            mut keyboard_events,
            mut ime_events,
            mut retry_focus_move,
            mut retry_focus_reveal,
            modifiers,
            layout_dirty_nodes,
        } = params;
        if let Some(mut pending) = self.constraint_input.take() {
            pending.pointer.append(&mut pointer_changes);
            pending.keyboard.append(&mut keyboard_events);
            pending.ime.append(&mut ime_events);
            pointer_changes = pending.pointer;
            keyboard_events = pending.keyboard;
            ime_events = pending.ime;
            retry_focus_move = pending.focus_move.or(retry_focus_move);
            retry_focus_reveal |= pending.focus_reveal;
        }
        let Some(root_node) = self
            .tree
            .get_node_id_at(NonZero::new(1).expect("root node index must be non-zero"))
        else {
            return (
                RenderGraph::default(),
                WindowRequests::default(),
                LayoutFrameDiagnostics {
                    pointer_nodes_dispatched: self.pointer_work.1.len() as u64,
                    ..Default::default()
                },
                ComputeTimings::default(),
                None,
                false,
                false,
            );
        };
        let screen_constraint = Constraint::new(
            AxisConstraint::at_most(screen_size.width),
            AxisConstraint::at_most(screen_size.height),
        );
        for key in &layout_dirty_nodes.transform_nodes {
            if let Some(&node_id) = self.node_ids_by_instance_key.get(key) {
                self.metadatas.mark_geometry_dirty(node_id);
            }
        }
        for key in &layout_dirty_nodes.paint_nodes {
            if let Some(&node_id) = self.node_ids_by_instance_key.get(key) {
                self.metadatas.mark_paint_dirty(node_id);
            }
        }
        let StructureReconcileResult {
            changed_nodes: structural_dirty_nodes,
            removed_nodes,
        } = crate::runtime::take_layout_structure_changes();
        self.remove_layout_snapshots(&removed_nodes);
        // Layout nodes dropped from the tree must also drop the state-read
        // dependencies they registered during measurement, otherwise recycled
        // instance keys would keep stale placement dirtiness alive.
        crate::runtime::remove_layout_state_read_dependencies(&removed_nodes);
        let mut semantics_changed = HashSet::default();
        for key in &layout_dirty_nodes.semantics_nodes {
            if !removed_nodes.contains(key)
                && let Some(&node_id) = self.node_ids_by_instance_key.get(key)
                && self.get(node_id).is_some()
                && let Some(metadata) = self.metadatas.get_mut(&node_id)
                && let Some(modifier) = &metadata.observed_semantics
            {
                let (accessibility, handler) = modifier.resolve_observed_semantics(*key);
                metadata.set_accessibility(Some(accessibility), handler);
                semantics_changed.insert(node_id);
            }
        }
        self.accessibility_index
            .invalidate(&semantics_changed, &HashSet::default());

        let mut measure_self_nodes = layout_dirty_nodes.measure_self_nodes;
        for key in &layout_dirty_nodes.parent_data_nodes {
            if let Some(&node_id) = self.node_ids_by_instance_key.get(key) {
                self.refresh_stacking(node_id);
                let mut parent = self.tree.get(node_id).and_then(|node| node.parent());
                while let Some(parent_id) = parent {
                    let node = &self.tree[parent_id];
                    if node.get().role == NodeRole::Layout || node.parent().is_none() {
                        measure_self_nodes.insert(node.get().instance_key);
                        break;
                    }
                    parent = node.parent();
                }
            }
        }
        let dirty_nodes_param = (measure_self_nodes.len()
            + layout_dirty_nodes
                .placement_self_nodes
                .difference(&measure_self_nodes)
                .count()) as u64;
        let dirty_nodes_structural = structural_dirty_nodes.len() as u64;
        let dirty_prepare_start = Instant::now();
        // Remeasure structural changes so placements use the current child set.
        measure_self_nodes.extend(structural_dirty_nodes);
        let dirty_paths = collect_dirty_layout_paths(
            &self.tree,
            &self.node_ids_by_instance_key,
            &measure_self_nodes,
            &layout_dirty_nodes.placement_self_nodes,
        );
        let dirty_expand_ns = dirty_prepare_start.elapsed().as_nanos() as u64;
        record_frame_stage(&mut stage_timer, "layout_dirty_paths");
        let mut diagnostics = LayoutDiagnosticsCollector::default();

        tracing::debug!(
            target: "compost_ui::frame_cost",
            changed = self.changed_frame_nodes.len(),
            removed = self.removed_frame_nodes.len(),
            "frame_consumer_candidates"
        );

        #[cfg(feature = "profiling")]
        {
            self.profiler_dirty_nodes
                .extend(self.changed_frame_nodes.iter().copied());
            self.profiler_dirty_nodes
                .extend(self.removed_frame_nodes.iter().copied());
            self.profiler_dirty_nodes
                .extend(dirty_paths.keys().copied());
            self.profiler_dirty_nodes.insert(root_node);
        }
        self.pointer_index.invalidate(
            &self.tree,
            &self.changed_frame_nodes,
            &self.removed_frame_nodes,
        );
        self.accessibility_index
            .invalidate(&self.changed_frame_nodes, &self.removed_frame_nodes);
        self.focus_owner.sync_changes(
            &self.tree,
            &self.changed_frame_nodes,
            &self.removed_frame_nodes,
        );
        self.focus_owner.commit_pending();
        self.refresh_popup_layers();

        record_frame_stage(&mut stage_timer, "consumer_attachments");
        let constraint_slots = RefCell::new(ConstraintSlots::default());
        {
            let consumed_insets = Cell::new(crate::Insets::default());
            let layout_ctx = LayoutContext::new(
                &consumed_insets,
                &mut self.layout_snapshots,
                &dirty_paths,
                &mut diagnostics,
                &constraint_slots,
            );

            let measure_timer = Instant::now();
            debug!("Start measuring the component tree...");

            match measure_node(
                root_node,
                &screen_constraint,
                &self.tree,
                &mut self.metadatas,
                Some(&layout_ctx),
            ) {
                Ok(_root_computed_data) => {
                    debug!("Component tree measured in {:?}", measure_timer.elapsed());
                }
                Err(e) => {
                    panic!(
                        "Root node ({root_node:?}) measurement failed: {e:?}. Aborting draw command computation."
                    );
                }
            }
            for &popup in &self.popup_layers.ordered {
                consumed_insets.set(crate::Insets::default());
                if let Err(e) = measure_node(
                    popup,
                    &screen_constraint,
                    &self.tree,
                    &mut self.metadatas,
                    Some(&layout_ctx),
                ) {
                    panic!("Popup node ({popup:?}) measurement failed: {e:?}.");
                }
            }
        }

        record_frame_stage(&mut stage_timer, "measure");
        let mut diagnostics_snapshot = diagnostics.snapshot(
            dirty_nodes_param,
            dirty_nodes_structural,
            dirty_paths.len() as u64,
            dirty_expand_ns,
        );
        let mut constraints_changed = false;
        for (slot, (key, constraint)) in constraint_slots.into_inner() {
            let Some(&node) = self.node_ids_by_instance_key.get(&key) else {
                continue;
            };
            if self.is_placed_by_measurement(node, root_node) && slot.is_alive() {
                constraints_changed |= slot.set_if_changed(Some(constraint));
            }
        }
        if constraints_changed && crate::runtime::has_ready_build_invalidations() {
            // The next pass no longer knows what changed, and may not reach it either.
            self.defer_unplaced_layout(
                &measure_self_nodes,
                &layout_dirty_nodes.placement_self_nodes,
                &layout_dirty_nodes.transform_nodes,
                |tree, id| tree.is_placed_by_measurement(id, root_node),
            );
            self.constraint_input = Some(ConstraintInput {
                pointer: pointer_changes,
                keyboard: keyboard_events,
                ime: ime_events,
                focus_move: retry_focus_move,
                focus_reveal: retry_focus_reveal,
            });
            return (
                self.frame_scene.last_graph(),
                WindowRequests::default(),
                diagnostics_snapshot,
                ComputeTimings::default(),
                None,
                false,
                false,
            );
        }
        let mut popup_phase = PopupPlacementPhase {
            stationary_position: cursor_position.filter(|position| {
                self.stationary_pointer
                    .as_ref()
                    .is_some_and(|pointer| pointer.position == *position)
            }),
            publish: std::mem::take(&mut self.deferred_popup_positions),
            deferred: HashSet::default(),
        };
        diagnostics_snapshot.geometry_nodes_updated = populate_layers(
            root_node,
            &self.popup_layers.ordered,
            screen_size,
            &self.tree,
            &mut self.metadatas,
            &mut popup_phase,
        );
        if self.refresh_popup_modality() {
            self.apply_modal_change(root_node);
        }
        self.defer_unplaced_layout(
            &measure_self_nodes,
            &layout_dirty_nodes.placement_self_nodes,
            &layout_dirty_nodes.transform_nodes,
            Self::is_placed_on_screen,
        );
        record_frame_stage(&mut stage_timer, "geometry");

        match mode {
            ComputeMode::Full => {}
            #[cfg(any(test, feature = "testing"))]
            ComputeMode::LayoutOnly => {
                self.frame_scene.clear_structure_changes();
                self.collect_globally_positioned_invocations(screen_size);
                diagnostics_snapshot.accessibility_nodes_updated =
                    self.sync_accessibility(root_node, true) as u64;
                self.focus_owner.sync_geometry_changes(
                    &self.tree,
                    &self.metadatas,
                    &self.metadatas.geometry_changed,
                    &self.changed_frame_nodes,
                );
                self.clear_frame_structure_changes();
                let mut window_requests = self.dispatch_pointer_input(
                    root_node,
                    pointer_changes.as_mut_slice(),
                    &mut cursor_position,
                    modifiers,
                );
                self.dispatch_file_drag();
                self.defer_popup_positions(popup_phase.deferred);
                diagnostics_snapshot.geometry_nodes_visited = self.metadatas.geometry_visits;
                diagnostics_snapshot.pointer_nodes_updated = self.pointer_work.0;
                diagnostics_snapshot.pointer_nodes_dispatched = self.pointer_work.1.len() as u64;
                diagnostics_snapshot.pointer_hit_test_candidates =
                    self.pointer_index.hit_candidates.get();
                let (pending_focus_move_retry, pending_keyboard_retry) = self
                    .dispatch_post_layout_focus(
                        root_node,
                        keyboard_events,
                        ime_events,
                        retry_focus_move,
                        &mut window_requests,
                    );
                let pending_focus_reveal_retry = if pending_focus_move_retry.is_none()
                    && !self.focus_owner.keyboard_is_deferred()
                {
                    dispatch_pending_focus_reveal_request(
                        &self.tree,
                        &self.metadatas,
                        &mut self.focus_owner,
                        retry_focus_reveal,
                    )
                } else {
                    false
                };
                return (
                    RenderGraph::default(),
                    window_requests,
                    diagnostics_snapshot,
                    ComputeTimings::default(),
                    pending_focus_move_retry,
                    pending_focus_reveal_retry,
                    pending_keyboard_retry,
                );
            }
        };

        let record_timer = Instant::now();
        let _focus_owner_guard = bind_focus_owner(&mut self.focus_owner);
        record_layout_commands(root_node, &self.tree, &mut self.metadatas);
        let record_cost = record_timer.elapsed();
        record_frame_stage(&mut stage_timer, "paint");
        diagnostics_snapshot.geometry_nodes_updated += populate_layers(
            root_node,
            &self.popup_layers.ordered,
            screen_size,
            &self.tree,
            &mut self.metadatas,
            &mut popup_phase,
        );
        if self.refresh_popup_modality() {
            self.apply_modal_change(root_node);
        }
        record_frame_stage(&mut stage_timer, "geometry_after_paint");
        tracing::debug!(
            target: "compost_ui::frame_cost",
            geometry_journal_nodes = self.metadatas.geometry_changed.len(),
            "geometry_journal"
        );
        self.collect_globally_positioned_invocations(screen_size);
        record_frame_stage(&mut stage_timer, "position_observers");
        diagnostics_snapshot.accessibility_nodes_updated =
            self.sync_accessibility(root_node, false) as u64;
        record_frame_stage(&mut stage_timer, "accessibility");
        diagnostics_snapshot.paint_nodes_recorded = self.metadatas.paint_changed.len() as u64;

        let compute_draw_timer = Instant::now();
        debug!("Start computing render graph...");
        let (graph, scene_updates) = self.frame_scene.update(
            root_node,
            &self.tree,
            &self.metadatas,
            &self.changed_frame_nodes,
            &self.removed_frame_nodes,
            screen_size,
        );
        let scene_cost = compute_draw_timer.elapsed();
        diagnostics_snapshot.scene_nodes_updated = scene_updates;
        record_frame_stage(&mut stage_timer, "scene");
        self.focus_owner.sync_geometry_changes(
            &self.tree,
            &self.metadatas,
            &self.metadatas.geometry_changed,
            &self.changed_frame_nodes,
        );
        self.clear_frame_structure_changes();
        record_frame_stage(&mut stage_timer, "focus_geometry");
        debug!(
            elapsed = ?compute_draw_timer.elapsed(),
            cached_ops = ?graph.cached_op_count(),
            "Render graph built"
        );

        let input_dispatch_timer = Instant::now();
        debug!("Start executing typed input dispatch...");
        let mut window_requests = self.dispatch_pointer_input(
            root_node,
            pointer_changes.as_mut_slice(),
            &mut cursor_position,
            modifiers,
        );
        self.dispatch_file_drag();
        self.defer_popup_positions(popup_phase.deferred);
        #[cfg(any(
            target_os = "android",
            target_os = "ios",
            target_os = "macos",
            target_os = "windows",
            target_os = "linux"
        ))]
        let graph = if graph.has_platform_views() {
            graph.with_platform_input_blockers(
                self.pointer_index
                    .platform_view_input_blockers(&self.platform_view_order_paths(root_node)),
            )
        } else {
            graph
        };
        record_frame_stage(&mut stage_timer, "pointer");

        diagnostics_snapshot.geometry_nodes_visited = self.metadatas.geometry_visits;
        diagnostics_snapshot.pointer_nodes_updated = self.pointer_work.0;
        diagnostics_snapshot.pointer_nodes_dispatched = self.pointer_work.1.len() as u64;
        diagnostics_snapshot.pointer_hit_test_candidates = self.pointer_index.hit_candidates.get();
        let (pending_focus_move_retry, pending_keyboard_retry) = self.dispatch_post_layout_focus(
            root_node,
            keyboard_events,
            ime_events,
            retry_focus_move,
            &mut window_requests,
        );
        let pending_focus_reveal_retry =
            if pending_focus_move_retry.is_none() && !self.focus_owner.keyboard_is_deferred() {
                dispatch_pending_focus_reveal_request(
                    &self.tree,
                    &self.metadatas,
                    &mut self.focus_owner,
                    retry_focus_reveal,
                )
            } else {
                false
            };

        let input_cost = input_dispatch_timer.elapsed();
        debug!("Typed input dispatch executed in {input_cost:?}");
        record_frame_stage(&mut stage_timer, "focused_input");
        (
            graph,
            window_requests,
            diagnostics_snapshot,
            ComputeTimings {
                record: record_cost,
                scene: scene_cost,
                input: input_cost,
            },
            pending_focus_move_retry,
            pending_focus_reveal_retry,
            pending_keyboard_retry,
        )
    }

    /// Orders the live popup roots.
    fn defer_popup_positions(&mut self, popups: HashSet<NodeId>) {
        for &popup in &popups {
            let instance_key = self.tree[popup].get().instance_key;
            crate::runtime::request_transform_update(instance_key);
        }
        self.deferred_popup_positions = popups;
    }

    fn refresh_popup_layers(&mut self) {
        let tree = &self.tree;
        self.popups.retain(|&id| {
            tree.get(id).is_some_and(|node| !node.is_removed()) && is_popup(tree, id)
        });
        let mut keyed: Vec<_> = self
            .popups
            .iter()
            .map(|&id| (layer_order_prefix(tree, id), id))
            .collect();
        keyed.sort_unstable();
        self.popup_layers.ordered = keyed.into_iter().map(|(_, id)| id).collect();
        self.frame_scene.set_popups(&self.popup_layers.ordered);
        self.popup_layers
            .back
            .retain(|id, _| self.popups.contains(id));
    }

    /// Selects the topmost placed modal popup and synchronizes popup dismissal
    /// through system back.
    fn refresh_popup_modality(&mut self) -> bool {
        let metadatas = &self.metadatas;
        let placed = |id: &NodeId| {
            metadatas
                .get(id)
                .is_some_and(|metadata| metadata.abs_position.is_some())
        };
        let modal = self.popup_layers.ordered.iter().rev().copied().find(|id| {
            placed(id)
                && self.tree[*id]
                    .get()
                    .popup
                    .as_ref()
                    .is_some_and(|popup| popup.modal)
        });
        for &id in &self.popup_layers.ordered {
            let popup = self.tree[id].get().popup.as_ref().expect("popup root");
            let callback = popup
                .dismisses_on_back()
                .then_some(popup.on_dismiss_request)
                .flatten()
                .map(|dismiss| (dismiss, popup.on_back_preview))
                .filter(|_| placed(&id) && !blocked_by_modal(&self.tree, modal, id));
            match (callback, self.popup_layers.back.get(&id)) {
                (Some(callback), Some(registration)) => registration.set(Some(callback)),
                (Some(callback), None) => {
                    let registration = crate::system_back::DismissRegistration::new();
                    registration.set(Some(callback));
                    self.popup_layers.back.insert(id, registration);
                }
                (None, Some(registration)) => registration.set(None),
                (None, None) => {}
            }
        }
        let changed = modal != self.popup_layers.modal;
        self.popup_layers.modal = modal;
        changed
    }

    fn dismissible_popups(
        &self,
        dismisses: fn(&crate::popup::PopupConfig) -> bool,
    ) -> impl DoubleEndedIterator<Item = (NodeId, crate::Callback)> + '_ {
        self.popup_layers.ordered.iter().filter_map(move |&id| {
            let config = self.tree.get(id)?.get().popup.as_ref()?;
            self.metadatas.get(&id)?.abs_position?;
            if !dismisses(config) || blocked_by_modal(&self.tree, self.popup_layers.modal, id) {
                return None;
            }
            Some((id, config.on_dismiss_request?))
        })
    }

    fn dismiss_popups_outside(&mut self, position: PxPosition) {
        let callbacks: Vec<_> = self
            .dismissible_popups(crate::popup::PopupConfig::dismisses_on_outside_press)
            .rev()
            .filter(|&(id, _)| {
                pointer::PointerIndex::is_outside_popup(
                    &self.tree,
                    &self.metadatas,
                    &self.popup_layers.ordered,
                    id,
                    position,
                )
            })
            .map(|(_, callback)| callback)
            .collect();
        for callback in callbacks {
            self.dispatch_popup_dismissal(callback);
        }
    }

    fn keyboard_input_route(&self, root: NodeId) -> KeyboardInputRoute {
        let path = collect_focus_chain_node_ids(root, &self.tree, &self.focus_owner);
        if let Some((index, &popup)) = path.iter().enumerate().rev().find(|&(_, &id)| {
            self.tree[id]
                .get()
                .popup
                .as_ref()
                .is_some_and(|popup| popup.isolates_keyboard_input())
        }) {
            return KeyboardInputRoute {
                path,
                local_start: index,
                popup: Some(popup),
            };
        }
        if let Some(popup) = self.popup_layers.modal {
            let mut path: Vec<_> = popup.ancestors(&self.tree).collect();
            path.reverse();
            let local_start = path.len() - 1;
            return KeyboardInputRoute {
                path,
                local_start,
                popup: Some(popup),
            };
        }
        KeyboardInputRoute {
            path,
            local_start: 0,
            popup: None,
        }
    }

    fn dismiss_popup_on_escape(&mut self, popup: Option<NodeId>) -> bool {
        let Some((_, callback)) = self
            .dismissible_popups(crate::popup::PopupConfig::dismisses_on_escape)
            .rev()
            .find(|&(id, _)| {
                if let Some(popup) = popup {
                    id == popup
                } else {
                    !self.tree[id]
                        .get()
                        .popup
                        .as_ref()
                        .is_some_and(|popup| popup.isolates_keyboard_input())
                }
            })
        else {
            return false;
        };
        self.dispatch_popup_dismissal(callback);
        true
    }

    fn dispatch_popup_dismissal(&mut self, callback: crate::Callback) {
        let _phase = push_phase(RuntimePhase::Input);
        let _focus = bind_focus_owner(&mut self.focus_owner);
        callback.call();
    }

    fn apply_modal_change(&mut self, root: NodeId) {
        let modal = self.popup_layers.modal;
        let saved = self.focus_owner.active_requestable();
        self.focus_owner.set_modal_root(&self.tree, modal);
        let tree = &self.tree;
        let still_open = |id: NodeId| {
            modal.is_some_and(|modal| modal.ancestors(tree).any(|ancestor| ancestor == id))
        };
        while let Some(&(closed, target)) = self.popup_layers.modal_focus.last() {
            if still_open(closed) {
                break;
            }
            self.popup_layers.modal_focus.pop();
            if let Some(target) = target {
                self.focus_owner.restore_unless_focused(target);
            }
        }
        if let Some(modal) = modal
            && self
                .popup_layers
                .modal_focus
                .last()
                .is_none_or(|&(top, _)| top != modal)
        {
            self.popup_layers.modal_focus.push((modal, saved));
            self.focus_owner.focus_first_available();
        }
        self.focus_owner.commit_pending();
        self.accessibility_index.set_modal(&self.tree, root, modal);
    }

    #[cfg(any(
        target_os = "android",
        target_os = "ios",
        target_os = "macos",
        target_os = "windows",
        target_os = "linux"
    ))]
    fn platform_view_order_paths(&self, root_node: indextree::NodeId) -> Vec<(u64, Vec<usize>)> {
        let mut views = Vec::new();
        for node_id in root_node.descendants(&self.tree) {
            let Some(metadata) = self.metadatas.get(&node_id) else {
                continue;
            };
            let ids = metadata
                .fragment
                .ops()
                .iter()
                .filter_map(|op| match &op.command {
                    crate::render::Command::PlatformView(id) => Some(*id),
                    _ => None,
                });
            for id in ids {
                views.push((id, layer_order_path(&self.tree, node_id)));
            }
        }
        views
    }
}

fn drain_pending_focused_input<E>(
    queue: &mut VecDeque<E>,
    mut dispatch: impl FnMut(E) -> (Option<FocusDirection>, bool),
) -> Option<FocusDirection> {
    while let Some(event) = queue.pop_front() {
        let (retry, defer) = dispatch(event);
        if let Some(direction) = retry {
            return Some(direction);
        }
        if defer {
            return None;
        }
    }
    None
}

#[derive(Clone)]
struct NodeInputContext {
    local_to_window: crate::LocalToWindow,
    input_transforms: Option<node::InputTransforms>,
    event_clip_bounds: Option<crate::FloatRect>,
    base_abs_pos: PxPosition,
    abs_pos: PxPosition,
    event_clip_rect: Option<PxRect>,
    node_computed_data: ComputedData,
    instance_logic_id: u64,
    instance_key: u64,
    fn_name: &'static str,
    parent_id: Option<indextree::NodeId>,
}

fn resolve_node_input_context(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    node_id: indextree::NodeId,
) -> Option<NodeInputContext> {
    let Some(node_ref) = tree.get(node_id) else {
        warn!("Node not found for node {node_id:?}; skipping input handling");
        return None;
    };
    let node = node_ref.get();
    if node.role != NodeRole::Layout {
        return None;
    }

    let Some(metadata) = metadatas.get(&node_id) else {
        warn!("Input metadata missing for node {node_id:?}; skipping input handling");
        return None;
    };
    let Some(base_abs_pos) = metadata.base_abs_position else {
        warn!("Base absolute position missing for node {node_id:?}; skipping input handling");
        return None;
    };
    let Some(abs_pos) = metadata.abs_position else {
        warn!("Absolute position missing for node {node_id:?}; skipping input handling");
        return None;
    };
    let event_clip_rect = metadata.event_clip_rect();
    let Some(node_computed_data) = metadata.computed_data else {
        warn!(
            "Computed data not found for node {:?} during input dispatch.",
            node_id
        );
        return None;
    };
    let instance_logic_id = node.instance_logic_id;
    let instance_key = node.instance_key;
    let parent_id = node_ref.parent();

    Some(NodeInputContext {
        local_to_window: metadata.local_to_window.unwrap_or_else(|| {
            crate::LocalToWindow::new(1.0, abs_pos).expect("unit scale is a valid transform")
        }),
        input_transforms: metadata.input_transforms.as_deref().cloned(),
        event_clip_bounds: metadata.event_clip_bounds,
        base_abs_pos,
        abs_pos,
        event_clip_rect,
        node_computed_data,
        instance_logic_id,
        instance_key,
        fn_name: node.fn_name,
        parent_id,
    })
}

fn attach_ime_position_if_needed(
    window_requests: &mut WindowRequests,
    transform: crate::LocalToWindow,
    source: Option<crate::focus::FocusHandleId>,
    active: Option<crate::focus::FocusHandleId>,
) {
    let Some(request) = window_requests.ime_request.as_mut() else {
        return;
    };
    let source = if request.position.is_none() {
        source
    } else {
        request.client_id
    };
    if source.is_none() || source != active {
        window_requests.ime_request = None;
        return;
    }
    if request.position.is_none() {
        request.client_id = source;
        let bounds = transform.map_rect(crate::FloatRect::from_position_size(
            request.local_position,
            request.size,
        ));
        request.position = Some(PxPosition::from_f32_xy(bounds.x, bounds.y));
        request.size = PxSize::new(
            crate::Px(bounds.width.ceil() as i32),
            crate::Px(bounds.height.ceil() as i32),
        );
    }
}

fn inside_shape_clips(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    node_id: indextree::NodeId,
    position: PxPosition,
) -> bool {
    if !metadatas
        .get(&node_id)
        .is_some_and(|metadata| metadata.has_shape_clipping)
    {
        return true;
    }
    layer_ancestors(tree, node_id).all(|ancestor| {
        metadatas
            .get(&ancestor)
            .is_none_or(|metadata| inside_own_clips(metadata, position))
    })
}

fn inside_own_clips(metadata: &ComponentNodeMetaData, position: PxPosition) -> bool {
    let Some(transform) = metadata.local_to_window else {
        return true;
    };
    let local = transform.inverse_point(position);
    if !metadata
        .nested_clips()
        .iter()
        .all(|region| region.contains(local))
    {
        return false;
    }
    if let Some(region) = metadata.clip_region() {
        return region.contains(local);
    }
    !metadata.clips_children
        || metadata.computed_data.is_none_or(|size| {
            crate::FloatRect::from_position_size(PxPosition::ZERO, size.into()).contains(local)
        })
}

fn bounds_hit_path(
    node_id: indextree::NodeId,
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    position: PxPosition,
) -> Option<indextree::NodeId> {
    let node = tree.get(node_id)?;
    if node.get().role != NodeRole::Layout {
        return None;
    }
    let metadata = metadatas.get(&node_id)?;
    let base_abs_pos = metadata.base_abs_position?;
    let abs_pos = metadata.abs_position?;
    let size = metadata.computed_data?;
    if size.width.0 <= 0 || size.height.0 <= 0 {
        return None;
    }
    if metadata
        .event_clip_bounds
        .is_some_and(|bounds| !bounds.contains(position))
    {
        return None;
    }
    if let Some(clip_rect) = metadata.event_clip_rect()
        && !clip_rect.contains(position)
    {
        return None;
    }
    if !inside_shape_clips(tree, metadatas, node_id, position) {
        return None;
    }
    let transform = metadata.local_to_window.unwrap_or_else(|| {
        crate::LocalToWindow::new(1.0, abs_pos).expect("unit scale is a valid transform")
    });
    let bounds = crate::FloatRect::from_position_size(
        PxPosition::ZERO,
        PxSize::new(size.width, size.height),
    );
    let node_data = node.get();
    let has_pointer_modifier = node_data.modifier.ordered_actions().any(|action| {
        matches!(
            action,
            OrderedModifierAction::Cursor(_)
                | OrderedModifierAction::FileDrop(_)
                | OrderedModifierAction::PointerPreviewInput(_)
                | OrderedModifierAction::PointerInput(_)
                | OrderedModifierAction::PointerFinalInput(_)
        )
    });
    let has_pointer_handler = node_data.interaction().has_pointer_handlers();
    if !has_pointer_modifier && !has_pointer_handler {
        return None;
    }
    let node_handles_hover = has_pointer_modifier
        && node_handles_pointer_at_position(
            node_data,
            base_abs_pos,
            position,
            transform,
            metadata,
            |local, size| {
                crate::FloatRect::from_position_size(PxPosition::ZERO, size).contains(local)
            },
        )
        || bounds.contains(transform.inverse_point(position)) && has_pointer_handler;
    node_handles_hover.then_some(node_id)
}

/// Where a modifier inside `count` layout modifiers hears the pointer, if that sticks out of the node: a required size
/// may be larger than what is around it leaves, and is pressed where it is drawn. A clip to the node ends it there; one
/// with a region of its own is heeded along with the clips around the node.
fn overflowing_reach(metadata: &ComponentNodeMetaData, count: usize) -> Option<DrawLayoutBounds> {
    let bounds = metadata.draw_layout.bounds_inside(count)?;
    let size = metadata.computed_data?;
    let (at, end) = (
        bounds.position,
        bounds.position
            + PxPosition::from_f32_xy(bounds.size.width.to_f32(), bounds.size.height.to_f32()),
    );
    let sticks_out =
        at.x < 0.0 || at.y < 0.0 || end.x > size.width.to_f32() || end.y > size.height.to_f32();
    (sticks_out && (!metadata.clips_children || metadata.clip_region().is_some())).then_some(bounds)
}

/// Whether `reaches` holds for a modifier that hears the pointer, given the point within it and its size.
fn node_handles_pointer_at_position(
    node: &crate::component_tree::ComponentNode,
    base_abs_pos: PxPosition,
    position: PxPosition,
    transform: crate::LocalToWindow,
    metadata: &ComponentNodeMetaData,
    mut reaches: impl FnMut(PxPosition, PxSize) -> bool,
) -> bool {
    let transforms = metadata.input_transforms.as_deref();
    let own_size = metadata.computed_data.unwrap_or(ComputedData::ZERO);
    let mut current_abs_pos = base_abs_pos;
    let mut layouts = 0;
    for (index, action) in node.modifier.ordered_actions().into_iter().enumerate() {
        if let Some(transform) = transforms.and_then(|transforms| transforms.get(index)) {
            current_abs_pos = transform.translation();
        }
        match action {
            OrderedModifierAction::Placement(placement) => {
                if transforms.is_none() {
                    crate::work::record(
                        node.instance_logic_id,
                        crate::work::WorkPhase::Transform,
                        placement.node().diagnostic_name(),
                    );
                    current_abs_pos = placement.node().transform_position(current_abs_pos);
                }
            }
            OrderedModifierAction::Cursor(_)
            | OrderedModifierAction::FileDrop(_)
            | OrderedModifierAction::PointerPreviewInput(_)
            | OrderedModifierAction::PointerInput(_)
            | OrderedModifierAction::PointerFinalInput(_) => {
                let local = transform.at(current_abs_pos).inverse_point(position);
                let reached = match overflowing_reach(metadata, layouts) {
                    Some(bounds) => reaches(local - bounds.position, bounds.size.into()),
                    None => reaches(local, own_size.into()),
                };
                if reached {
                    return true;
                }
            }
            OrderedModifierAction::Layout | OrderedModifierAction::PointerCoordinatesLayout => {
                layouts += 1;
            }
            _ => {}
        }
    }
    false
}

fn resolve_node_hover_cursor_icon(
    node: &crate::component_tree::ComponentNode,
    base_abs_pos: PxPosition,
    size: ComputedData,
    position: PxPosition,
    transform: crate::LocalToWindow,
    metadata: &ComponentNodeMetaData,
) -> Option<(winit::window::CursorIcon, bool)> {
    let transforms = metadata.input_transforms.as_deref();
    let mut layouts = 0;
    let mut current_abs_pos = base_abs_pos;
    let size = PxSize::new(size.width, size.height);
    let mut resolved = None;
    for (index, action) in node.modifier.ordered_actions().into_iter().enumerate() {
        if let Some(transform) = transforms.and_then(|transforms| transforms.get(index)) {
            current_abs_pos = transform.translation();
        }
        match action {
            OrderedModifierAction::Placement(placement) => {
                if transforms.is_none() {
                    crate::work::record(
                        node.instance_logic_id,
                        crate::work::WorkPhase::Transform,
                        placement.node().diagnostic_name(),
                    );
                    current_abs_pos = placement.node().transform_position(current_abs_pos);
                }
            }
            OrderedModifierAction::Cursor(cursor) => {
                let local = transform.at(current_abs_pos).inverse_point(position);
                let (at, size) = overflowing_reach(metadata, layouts)
                    .map_or((PxPosition::ZERO, size), |bounds| {
                        (bounds.position, bounds.size.into())
                    });
                if crate::FloatRect::from_position_size(at, size).contains(local) {
                    let overrides = cursor.overrides_descendants();
                    resolved = Some((cursor.cursor_icon(), overrides));
                    if overrides {
                        break;
                    }
                }
            }
            OrderedModifierAction::Layout | OrderedModifierAction::PointerCoordinatesLayout => {
                layouts += 1;
            }
            _ => {}
        }
    }
    resolved
}

fn build_pointer_change_paths(
    index: &pointer::PointerIndex,
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    pointer_changes: &[PointerChange],
    cursor_position: Option<PxPosition>,
    active_pointer_paths: &mut HashMap<u64, Vec<u64>>,
) -> Vec<Vec<u64>> {
    let mut paths = Vec::with_capacity(pointer_changes.len());
    for change in pointer_changes {
        let debug_position = change.resolved_position(cursor_position);
        if change.content.is_navigation_button() {
            paths.push(hit_path_instance_keys(
                index,
                tree,
                metadatas,
                debug_position,
            ));
            continue;
        }
        let path = match &change.content {
            CursorEventContent::Pressed(_) => {
                let pressed = index.press_path(tree, metadatas, debug_position, change);
                let computed_path = path_instance_keys(tree, pressed);
                if computed_path.is_empty() {
                    active_pointer_paths.remove(&change.pointer_id);
                } else {
                    active_pointer_paths.insert(change.pointer_id, computed_path.clone());
                }
                computed_path
            }
            CursorEventContent::Moved(position) => active_pointer_paths
                .get(&change.pointer_id)
                .cloned()
                .unwrap_or_else(|| hit_path_instance_keys(index, tree, metadatas, Some(*position))),
            CursorEventContent::Released(_) | CursorEventContent::Cancelled(_) => {
                let computed = active_pointer_paths
                    .get(&change.pointer_id)
                    .cloned()
                    .unwrap_or_else(|| {
                        hit_path_instance_keys(index, tree, metadatas, debug_position)
                    });
                active_pointer_paths.remove(&change.pointer_id);
                computed
            }
            CursorEventContent::Scroll(_) => active_pointer_paths
                .get(&change.pointer_id)
                .cloned()
                .unwrap_or_else(|| hit_path_instance_keys(index, tree, metadatas, debug_position)),
        };
        paths.push(path);
    }
    paths
}

fn hit_path_instance_keys(
    index: &pointer::PointerIndex,
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    position: Option<PxPosition>,
) -> Vec<u64> {
    path_instance_keys(tree, index.hit_path(tree, metadatas, position))
}

fn path_instance_keys(tree: &ComponentNodeTree, path: Vec<NodeId>) -> Vec<u64> {
    path.into_iter()
        .filter_map(|node_id| tree.get(node_id).map(|node| node.get().instance_key))
        .collect()
}

struct KeyboardInputRoute {
    path: Vec<NodeId>,
    local_start: usize,
    popup: Option<NodeId>,
}

fn collect_focus_chain_node_ids(
    root_node: indextree::NodeId,
    tree: &ComponentNodeTree,
    focus_owner: &FocusOwner,
) -> Vec<indextree::NodeId> {
    fn live_node(
        tree: &ComponentNodeTree,
        node_id: indextree::NodeId,
    ) -> Option<&indextree::Node<ComponentNode>> {
        tree.get(node_id).filter(|node| !node.is_removed())
    }

    let Some(focused_node_id) = focus_owner.active_component_node_id() else {
        return Vec::new();
    };
    if live_node(tree, focused_node_id).is_none() {
        return Vec::new();
    }

    let mut chain = Vec::new();
    let mut current = Some(focused_node_id);
    while let Some(node_id) = current {
        chain.push(node_id);
        if node_id == root_node {
            break;
        }
        current = live_node(tree, node_id).and_then(|node| node.parent());
    }
    if chain.last().copied() != Some(root_node) {
        return Vec::new();
    }
    chain.reverse();
    chain
}

#[derive(Clone)]
struct PointerNodePlan {
    context: NodeInputContext,
    modifier: Modifier,
}

struct PointerDispatchPlan {
    preorder: Vec<indextree::NodeId>,
    postorder: Vec<indextree::NodeId>,
    nodes: HashMap<indextree::NodeId, Rc<PointerNodePlan>>,
}

struct PointerInputDispatchContext<'a> {
    tree: &'a ComponentNodeTree,
    metadatas: &'a ComponentNodeMetaDatas,
    cursor_position: &'a mut Option<PxPosition>,
    pointer_changes: &'a mut [PointerChange],
    pointer_change_paths: &'a [Vec<u64>],
    nodes: &'a HashMap<indextree::NodeId, Rc<PointerNodePlan>>,
    active_pointer_paths: &'a HashMap<u64, Vec<u64>>,
    active_pointer_positions: &'a HashMap<u64, Option<PxPosition>>,
    modifiers: winit::keyboard::ModifiersState,
    pointer_index: &'a pointer::PointerIndex,
    window_requests: &'a mut WindowRequests,
    focus_owner: &'a mut FocusOwner,
}

fn dispatch_pointer_modifiers_for_node_pass(
    dispatch_ctx: &mut PointerInputDispatchContext<'_>,
    node_id: indextree::NodeId,
    pass: PointerEventPass,
) {
    let nodes = dispatch_ctx.nodes;
    let Some(plan) = nodes.get(&node_id) else {
        return;
    };
    let mut current_abs_pos = plan.context.base_abs_pos;
    let mut previous_layout_position = PxPosition::ZERO;
    let mut pointer_offset = PxPosition::ZERO;
    let mut layout_index = 0;
    let mut pointer_size = None;
    let mut main_handlers: SmallVec<[_; 4]> = SmallVec::new();
    let layout_layers = dispatch_ctx
        .metadatas
        .get(&node_id)
        .and_then(|metadata| metadata.draw_layout.layers.as_deref())
        .unwrap_or_default();
    for (index, action) in plan.modifier.ordered_actions().into_iter().enumerate() {
        if let Some(transform) = plan
            .context
            .input_transforms
            .as_ref()
            .and_then(|transforms| transforms.get(index))
        {
            current_abs_pos = transform.translation();
        }
        let overflow = (dispatch_ctx.metadatas.get(&node_id))
            .and_then(|metadata| overflowing_reach(metadata, layout_index));
        let (pointer_offset_here, pointer_size_here) = match overflow {
            Some(bounds) => (bounds.position, Some(bounds.size)),
            None => (pointer_offset, pointer_size),
        };
        let pointer_origin =
            current_abs_pos + plan.context.local_to_window.map_vector(pointer_offset_here);
        match action {
            OrderedModifierAction::Layout | OrderedModifierAction::PointerCoordinatesLayout => {
                if let Some(bounds) = layout_layers.get(layout_index).copied().flatten() {
                    if matches!(action, OrderedModifierAction::PointerCoordinatesLayout) {
                        pointer_offset =
                            pointer_offset + bounds.position - previous_layout_position;
                        pointer_size = Some(bounds.size);
                    }
                    previous_layout_position = bounds.position;
                }
                layout_index += 1;
            }
            OrderedModifierAction::Placement(placement) => {
                if plan.context.input_transforms.is_none() {
                    crate::work::record(
                        plan.context.instance_logic_id,
                        crate::work::WorkPhase::Transform,
                        placement.node().diagnostic_name(),
                    );
                    current_abs_pos = placement.node().transform_position(current_abs_pos);
                }
            }
            OrderedModifierAction::PointerPreviewInput(modifier)
                if pass == PointerEventPass::Initial =>
            {
                run_pointer_modifier_for_node(
                    dispatch_ctx,
                    node_id,
                    pass,
                    pointer_origin,
                    pointer_size_here,
                    modifier,
                );
            }
            OrderedModifierAction::PointerInput(modifier) if pass == PointerEventPass::Main => {
                main_handlers.push((pointer_origin, pointer_size_here, modifier));
            }
            OrderedModifierAction::PointerFinalInput(modifier)
                if pass == PointerEventPass::Final =>
            {
                run_pointer_modifier_for_node(
                    dispatch_ctx,
                    node_id,
                    pass,
                    pointer_origin,
                    pointer_size_here,
                    modifier,
                );
            }
            _ => {}
        }
    }
    for (origin, size, handler) in main_handlers.into_iter().rev() {
        run_pointer_modifier_for_node(dispatch_ctx, node_id, pass, origin, size, handler);
    }
}

fn run_pointer_handler_for_node(
    dispatch_ctx: &mut PointerInputDispatchContext<'_>,
    node_id: indextree::NodeId,
    pass: PointerEventPass,
    pointer_handler: &PointerInputHandlerFn,
) {
    let Some(abs_pos) = dispatch_ctx
        .nodes
        .get(&node_id)
        .map(|node| node.context.abs_pos)
    else {
        return;
    };
    run_pointer_input_for_node(
        dispatch_ctx,
        node_id,
        pass,
        abs_pos,
        None,
        false,
        pointer_handler,
    );
}

fn run_pointer_modifier_for_node(
    dispatch_ctx: &mut PointerInputDispatchContext<'_>,
    node_id: indextree::NodeId,
    pass: PointerEventPass,
    abs_pos_override: PxPosition,
    size_override: Option<ComputedData>,
    pointer_modifier: &dyn PointerInputModifierNode,
) {
    run_pointer_input_for_node(
        dispatch_ctx,
        node_id,
        pass,
        abs_pos_override,
        size_override,
        pointer_modifier.receives_consumed(),
        |input| pointer_modifier.on_pointer_input(input),
    );
}

fn run_pointer_input_for_node<F>(
    dispatch_ctx: &mut PointerInputDispatchContext<'_>,
    node_id: indextree::NodeId,
    pass: PointerEventPass,
    abs_pos_override: PxPosition,
    size_override: Option<ComputedData>,
    receives_consumed: bool,
    dispatch: F,
) where
    F: FnOnce(PointerInput<'_>),
{
    let nodes = dispatch_ctx.nodes;
    let Some(NodeInputContext {
        local_to_window,
        input_transforms: _,
        event_clip_bounds,
        base_abs_pos: _,
        abs_pos: _,
        event_clip_rect,
        node_computed_data,
        instance_logic_id,
        instance_key,
        fn_name,
        parent_id,
    }) = nodes.get(&node_id).map(|node| &node.context)
    else {
        return;
    };
    let event_clip_rect = *event_clip_rect;
    let node_computed_data = size_override.unwrap_or(*node_computed_data);
    let instance_logic_id = *instance_logic_id;
    let instance_key = *instance_key;
    let parent_id = *parent_id;
    #[cfg(not(feature = "profiling"))]
    let _ = parent_id;

    let abs_pos = abs_pos_override;
    let transform = local_to_window.at(abs_pos);

    let owns_sample = dispatch_ctx
        .pointer_change_paths
        .iter()
        .any(|path| path.contains(&instance_key));
    let captured_position = if owns_sample {
        None
    } else {
        dispatch_ctx
            .active_pointer_paths
            .iter()
            .filter_map(|(&pointer_id, path)| {
                if pointer_id == MOUSE_POINTER_ID || !path.contains(&instance_key) {
                    return None;
                }
                dispatch_ctx
                    .active_pointer_positions
                    .get(&pointer_id)
                    .map(|position| (pointer_id, *position))
            })
            .min_by_key(|(pointer_id, _)| *pointer_id)
            .map(|(_, position)| position)
    };
    let mut captured_cursor_position = captured_position.flatten();
    let mut cursor_position_ref = if captured_position.is_some() {
        &mut captured_cursor_position
    } else {
        &mut *dispatch_ctx.cursor_position
    };
    let mut dummy_cursor_position = None;
    let by_finger = captured_position.is_some()
        || dispatch_ctx
            .pointer_changes
            .iter()
            .zip(dispatch_ctx.pointer_change_paths)
            .any(|(change, path)| {
                change.pointer_id != MOUSE_POINTER_ID && path.contains(&instance_key)
            });
    let beside_clip = by_finger
        && cursor_position_ref.is_some_and(|position| {
            pointer::touch_passes_clips(
                dispatch_ctx.tree,
                dispatch_ctx.metadatas,
                node_id,
                position,
            ) == Some(true)
        });
    // What a press began in follows the pointer to wherever it goes, as in Compose.
    let holds_pointer = dispatch_ctx
        .active_pointer_paths
        .values()
        .any(|path| path.contains(&instance_key))
        || dispatch_ctx
            .pointer_changes
            .iter()
            .zip(dispatch_ctx.pointer_change_paths)
            .any(|(change, path)| {
                matches!(change.content, CursorEventContent::Released(_))
                    && path.contains(&instance_key)
            });
    let heeds_clips = !beside_clip && !holds_pointer;
    if heeds_clips
        && let (Some(cursor_pos), Some(clip_rect)) = (*cursor_position_ref, event_clip_rect)
        && !clip_rect.contains(cursor_pos)
    {
        cursor_position_ref = &mut dummy_cursor_position;
    }
    if heeds_clips
        && let Some(position) = *cursor_position_ref
        && !inside_shape_clips(dispatch_ctx.tree, dispatch_ctx.metadatas, node_id, position)
    {
        cursor_position_ref = &mut dummy_cursor_position;
    }
    if heeds_clips
        && let (Some(position), Some(bounds)) = (*cursor_position_ref, *event_clip_bounds)
        && !bounds.contains(position)
    {
        cursor_position_ref = &mut dummy_cursor_position;
    }
    let mut selected_change_indices = Vec::new();
    let mut local_pointer_changes = Vec::new();
    let mut propagation_blocked = false;
    for (index, change) in dispatch_ctx.pointer_changes.iter().enumerate() {
        if let Some((blocker, blocked_pass)) = change.propagation_blocker()
            && blocker != node_id
        {
            let descendant_final = blocked_pass == PointerEventPass::Main
                && pass == PointerEventPass::Final
                && node_id
                    .ancestors(dispatch_ctx.tree)
                    .any(|ancestor| ancestor == blocker);
            if !descendant_final {
                propagation_blocked = true;
                continue;
            }
        }
        if change.is_consumed() && !receives_consumed {
            continue;
        }
        let Some(path) = dispatch_ctx.pointer_change_paths.get(index) else {
            continue;
        };
        if path.contains(&instance_key) {
            selected_change_indices.push(index);
            let mut local_change = change.clone();
            if (transform.scale() != 1.0 || transform.rotated())
                && let CursorEventContent::Scroll(scroll) = &mut local_change.content
            {
                let delta = transform
                    .inverse_vector(PxPosition::from_f32_xy(scroll.delta_x, scroll.delta_y));
                let unit_scale = if scroll.unit == crate::ScrollDeltaUnit::Line {
                    transform.scale()
                } else {
                    1.0
                };
                scroll.delta_x = delta.x * unit_scale;
                scroll.delta_y = delta.y * unit_scale;
            }
            local_pointer_changes.push(local_change);
        }
    }
    if (owns_sample && propagation_blocked && local_pointer_changes.is_empty())
        || (!owns_sample
            && captured_position.is_none()
            && cursor_position_ref.is_some_and(|position| {
                dispatch_ctx.pointer_index.occluded(
                    dispatch_ctx.tree,
                    dispatch_ctx.metadatas,
                    node_id,
                    position,
                )
            }))
    {
        cursor_position_ref = &mut dummy_cursor_position;
    }
    let current_cursor_position = cursor_position_ref.map(|pos| transform.inverse_point(pos));
    #[cfg(feature = "profiling")]
    let mut profiler_guard = Some(ProfilerScopeGuard::new(
        ProfilerPhase::Input,
        Some(node_id),
        parent_id,
        Some(fn_name),
    ));
    let replay_boundary_instance_key =
        nearest_replay_boundary_instance_key(node_id, dispatch_ctx.tree);
    let _node_ctx_guard =
        push_current_node_with_instance_logic_id(node_id, instance_logic_id, fn_name);
    let _instance_ctx_guard = push_current_component_instance_key(replay_boundary_instance_key);
    let _phase_guard = push_phase(RuntimePhase::Input);
    let _focus_owner_guard = bind_focus_owner(dispatch_ctx.focus_owner);
    let input = PointerInput {
        node_id,
        pass,
        local_to_window: transform,
        computed_data: node_computed_data,
        cursor_position_rel: current_cursor_position,
        touch_padding: if by_finger {
            pointer::touch_padding(node_computed_data.into())
        } else {
            PxPosition::ZERO
        },
        cursor_position_abs: cursor_position_ref,
        pointer_changes: &mut local_pointer_changes,
        key_modifiers: dispatch_ctx.modifiers,
        ime_request: &mut dispatch_ctx.window_requests.ime_request,
        request_window_drag: &mut dispatch_ctx.window_requests.request_window_drag,
    };
    crate::runtime::with_pointer_state_reader(instance_key, || dispatch(input));
    for (local_change, &original_index) in local_pointer_changes
        .iter()
        .zip(selected_change_indices.iter())
    {
        if let Some(original) = dispatch_ctx.pointer_changes.get_mut(original_index) {
            let mut window_change = local_change.clone();
            if let CursorEventContent::Scroll(scroll) = &mut window_change.content {
                let delta =
                    transform.map_vector(PxPosition::from_f32_xy(scroll.delta_x, scroll.delta_y));
                let unit_scale = if scroll.unit == crate::ScrollDeltaUnit::Line {
                    transform.scale()
                } else {
                    1.0
                };
                scroll.delta_x = delta.x / unit_scale;
                scroll.delta_y = delta.y / unit_scale;
            }
            *original = window_change;
        }
    }

    #[cfg(feature = "profiling")]
    {
        let abs_tuple = (abs_pos.x_px().0, abs_pos.y_px().0);
        if let Some(g) = &mut profiler_guard {
            g.set_positions(Some(abs_tuple));
        }
        let _ = profiler_guard.take();
    }
    let ime_client = dispatch_ctx
        .window_requests
        .ime_request
        .as_ref()
        .filter(|request| request.position.is_none())
        .and_then(|_| dispatch_ctx.focus_owner.active_component_node_id())
        .filter(|focused| {
            focused
                .ancestors(dispatch_ctx.tree)
                .any(|owner| owner == node_id)
                || node_id
                    .ancestors(dispatch_ctx.tree)
                    .any(|owner| owner == *focused)
        })
        .and(dispatch_ctx.focus_owner.active_handle_id());
    attach_ime_position_if_needed(
        dispatch_ctx.window_requests,
        transform,
        ime_client,
        dispatch_ctx.focus_owner.active_handle_id(),
    );
}

struct KeyboardInputDispatchContext<'a> {
    tree: &'a ComponentNodeTree,
    metadatas: &'a ComponentNodeMetaDatas,
    keyboard_events: &'a mut Vec<crate::KeyboardEvent>,
    modifiers: winit::keyboard::ModifiersState,
    timestamp: crate::time::Instant,
    ime_client: Option<FocusHandleId>,
    window_requests: &'a mut WindowRequests,
    focus_owner: &'a mut FocusOwner,
}

fn run_keyboard_input_for_node<F>(
    dispatch_ctx: &mut KeyboardInputDispatchContext<'_>,
    node_id: indextree::NodeId,
    dispatch: F,
) where
    F: FnOnce(KeyboardInput<'_>),
{
    let Some(NodeInputContext {
        local_to_window: transform,
        abs_pos,
        event_clip_rect: _,
        node_computed_data,
        instance_logic_id,
        instance_key: _,
        fn_name,
        parent_id,
        ..
    }) = resolve_node_input_context(dispatch_ctx.tree, dispatch_ctx.metadatas, node_id)
    else {
        return;
    };
    #[cfg(not(feature = "profiling"))]
    let _ = (parent_id, abs_pos);

    #[cfg(feature = "profiling")]
    let mut profiler_guard = Some(ProfilerScopeGuard::new(
        ProfilerPhase::Input,
        Some(node_id),
        parent_id,
        Some(fn_name),
    ));
    let replay_boundary_instance_key =
        nearest_replay_boundary_instance_key(node_id, dispatch_ctx.tree);
    let _node_ctx_guard =
        push_current_node_with_instance_logic_id(node_id, instance_logic_id, fn_name);
    let _instance_ctx_guard = push_current_component_instance_key(replay_boundary_instance_key);
    let _phase_guard = push_phase(RuntimePhase::Input);
    let _focus_owner_guard = bind_focus_owner(dispatch_ctx.focus_owner);
    let input = KeyboardInput {
        computed_data: node_computed_data,
        keyboard_events: dispatch_ctx.keyboard_events,
        key_modifiers: dispatch_ctx.modifiers,
        timestamp: dispatch_ctx.timestamp,
        ime_request: &mut dispatch_ctx.window_requests.ime_request,
    };
    dispatch(input);

    #[cfg(feature = "profiling")]
    {
        let abs_tuple = (abs_pos.x_px().0, abs_pos.y_px().0);
        if let Some(g) = &mut profiler_guard {
            g.set_positions(Some(abs_tuple));
        }
        let _ = profiler_guard.take();
    }
    attach_ime_position_if_needed(
        dispatch_ctx.window_requests,
        transform,
        dispatch_ctx.ime_client,
        dispatch_ctx.focus_owner.active_handle_id(),
    );
}

struct ImeInputDispatchContext<'a> {
    tree: &'a ComponentNodeTree,
    metadatas: &'a ComponentNodeMetaDatas,
    ime_events: &'a mut Vec<winit::event::Ime>,
    window_requests: &'a mut WindowRequests,
    focus_owner: &'a mut FocusOwner,
    client: Option<FocusHandleId>,
}

impl ImeInputDispatchContext<'_> {
    fn run(&mut self, node_id: NodeId, dispatch: impl FnOnce(ImeInput<'_>)) {
        let Some(NodeInputContext {
            local_to_window: transform,
            abs_pos,
            event_clip_rect: _,
            node_computed_data,
            instance_logic_id,
            instance_key: _,
            fn_name,
            parent_id,
            ..
        }) = resolve_node_input_context(self.tree, self.metadatas, node_id)
        else {
            return;
        };
        #[cfg(not(feature = "profiling"))]
        let _ = (parent_id, abs_pos);

        #[cfg(feature = "profiling")]
        let mut profiler_guard = Some(ProfilerScopeGuard::new(
            ProfilerPhase::Input,
            Some(node_id),
            parent_id,
            Some(fn_name),
        ));
        let replay_boundary_instance_key = nearest_replay_boundary_instance_key(node_id, self.tree);
        let _node_ctx_guard =
            push_current_node_with_instance_logic_id(node_id, instance_logic_id, fn_name);
        let _instance_ctx_guard = push_current_component_instance_key(replay_boundary_instance_key);
        let _phase_guard = push_phase(RuntimePhase::Input);
        let _focus_owner_guard = bind_focus_owner(self.focus_owner);
        let input = ImeInput {
            computed_data: node_computed_data,
            ime_events: self.ime_events,
            ime_request: &mut self.window_requests.ime_request,
        };
        dispatch(input);

        #[cfg(feature = "profiling")]
        {
            let abs_tuple = (abs_pos.x_px().0, abs_pos.y_px().0);
            if let Some(g) = &mut profiler_guard {
                g.set_positions(Some(abs_tuple));
            }
            let _ = profiler_guard.take();
        }
        attach_ime_position_if_needed(
            self.window_requests,
            transform,
            self.client,
            self.focus_owner.active_handle_id(),
        );
    }
}

fn dispatch_default_focus_keyboard_navigation(
    tree: &ComponentNodeTree,
    keyboard_events: &mut Vec<crate::KeyboardEvent>,
    modifiers: winit::keyboard::ModifiersState,
    focus_owner: &mut FocusOwner,
) -> Option<FocusDirection> {
    if keyboard_events.is_empty() {
        return None;
    }

    let mut pending_focus_move_retry = None;
    keyboard_events.retain(|event| {
        if pending_focus_move_retry.is_some() {
            return false;
        }
        let Some(direction) = default_focus_navigation_direction(event, modifiers) else {
            return true;
        };
        // With the focus nowhere, only Tab brings it into the window. The arrows go from where it is.
        let by_tab = matches!(direction, FocusDirection::Next | FocusDirection::Previous);
        if !by_tab && focus_owner.active_handle_id().is_none() {
            return true;
        }
        match try_dispatch_focus_move_request(tree, direction, focus_owner) {
            FocusMoveRequestResult::Moved => false,
            FocusMoveRequestResult::Retry(direction) => {
                pending_focus_move_retry = Some(direction);
                false
            }
            FocusMoveRequestResult::NotHandled => true,
        }
    });
    pending_focus_move_retry
}

fn default_focus_navigation_direction(
    event: &crate::KeyboardEvent,
    modifiers: winit::keyboard::ModifiersState,
) -> Option<FocusDirection> {
    if event.state != winit::event::ElementState::Pressed {
        return None;
    }

    if modifiers.control_key() || modifiers.alt_key() || modifiers.super_key() {
        return None;
    }

    match &event.logical_key {
        winit::keyboard::Key::Named(winit::keyboard::NamedKey::Tab) => {
            if modifiers.shift_key() {
                Some(FocusDirection::Previous)
            } else {
                Some(FocusDirection::Next)
            }
        }
        winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowLeft) => {
            (!modifiers.shift_key()).then_some(FocusDirection::Left)
        }
        winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowRight) => {
            (!modifiers.shift_key()).then_some(FocusDirection::Right)
        }
        winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowUp) => {
            (!modifiers.shift_key()).then_some(FocusDirection::Up)
        }
        winit::keyboard::Key::Named(winit::keyboard::NamedKey::ArrowDown) => {
            (!modifiers.shift_key()).then_some(FocusDirection::Down)
        }
        _ => None,
    }
}

enum FocusMoveRequestResult {
    NotHandled,
    Moved,
    Retry(FocusDirection),
}

fn try_dispatch_focus_move_request(
    tree: &ComponentNodeTree,
    direction: FocusDirection,
    focus_owner: &mut FocusOwner,
) -> FocusMoveRequestResult {
    if !focus_owner.allows_navigation() {
        return FocusMoveRequestResult::NotHandled;
    }
    if focus_owner.move_focus(direction) {
        return FocusMoveRequestResult::Moved;
    }
    if dispatch_focus_beyond_bounds_request(tree, direction, focus_owner) {
        return FocusMoveRequestResult::Retry(direction);
    }
    FocusMoveRequestResult::NotHandled
}

fn dispatch_focus_beyond_bounds_request(
    tree: &ComponentNodeTree,
    direction: FocusDirection,
    focus_owner: &FocusOwner,
) -> bool {
    let Some(active) = focus_owner.active_component_node_id() else {
        return false;
    };
    for node_id in layer_ancestors(tree, active) {
        let Some(node_ref) = tree.get(node_id) else {
            break;
        };
        let node = node_ref.get();
        if let Some(handler) = &node.interaction().focus_beyond_bounds_handler
            && handler.call(direction)
        {
            return true;
        }
    }
    false
}

fn needs_deferred_focus_retry(focus_owner: &FocusOwner, has_queued_input: bool) -> bool {
    focus_owner.keyboard_is_deferred() && (has_queued_input || focus_owner.has_pending_reveal())
}

pub(crate) fn dispatch_pending_focus_reveal_request(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    focus_owner: &mut FocusOwner,
    retry_active_focus: bool,
) -> bool {
    let handle_id = focus_owner.take_pending_reveal().or_else(|| {
        retry_active_focus
            .then(|| focus_owner.active_handle_id())
            .flatten()
    });
    let Some(handle_id) = handle_id else {
        return false;
    };
    dispatch_focus_reveal_request(tree, metadatas, focus_owner, handle_id)
}

fn dispatch_focus_reveal_request(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    focus_owner: &FocusOwner,
    handle_id: FocusHandleId,
) -> bool {
    let Some(target_node_id) = focus_owner.component_node_id_of(handle_id) else {
        return false;
    };
    let Some(target_bounds) = component_node_bounds_precise(metadatas, target_node_id) else {
        return false;
    };

    for node_id in layer_ancestors(tree, target_node_id) {
        let Some(node_ref) = tree.get(node_id) else {
            break;
        };
        let Some(viewport_rect) = component_node_viewport_rect(metadatas, node_id) else {
            continue;
        };
        let node = node_ref.get();
        if let Some(handler) = &node.interaction().focus_reveal_handler {
            let metadata = metadatas
                .get(&node_id)
                .expect("Reveal container must have metadata");
            let origin = metadata.abs_position.unwrap_or(PxPosition::ZERO);
            let transform = metadata.local_to_window.unwrap_or_else(|| {
                crate::LocalToWindow::new(1.0, origin).expect("unit scale is a valid transform")
            });
            let viewport_bounds = component_node_bounds_precise(metadatas, node_id)
                .and_then(|bounds| {
                    metadata
                        .event_clip_bounds
                        .map_or(Some(bounds), |clip| clip.intersection(bounds))
                })
                .unwrap_or_else(|| viewport_rect.into());
            let handled = handler.call(crate::focus::FocusRevealRequest::with_geometry(
                target_bounds,
                viewport_bounds,
                transform,
            ));
            if handled {
                return true;
            }
        }
    }
    false
}

fn component_node_bounds_precise(
    metadatas: &ComponentNodeMetaDatas,
    node_id: NodeId,
) -> Option<crate::FloatRect> {
    let metadata = metadatas.get(&node_id)?;
    let origin = metadata.abs_position?;
    let size = metadata.computed_data?;
    let transform = metadata.local_to_window.unwrap_or_else(|| {
        crate::LocalToWindow::new(1.0, origin).expect("unit scale is a valid transform")
    });
    Some(transform.map_rect(crate::FloatRect::from_position_size(
        PxPosition::ZERO,
        PxSize::new(size.width, size.height),
    )))
}

fn component_node_bounds_rect(
    metadatas: &ComponentNodeMetaDatas,
    node_id: indextree::NodeId,
) -> Option<PxRect> {
    let metadata = metadatas.get(&node_id)?;
    let _ = metadata;
    component_node_bounds_precise(metadatas, node_id).map(crate::FloatRect::outward)
}

fn component_node_viewport_rect(
    metadatas: &ComponentNodeMetaDatas,
    node_id: indextree::NodeId,
) -> Option<PxRect> {
    let node_rect = component_node_bounds_rect(metadatas, node_id)?;
    let metadata = metadatas.get(&node_id)?;
    Some(
        metadata
            .event_clip_rect()
            .and_then(|clip_rect| clip_rect.intersection(&node_rect))
            .unwrap_or(node_rect),
    )
}

fn collect_dirty_layout_paths(
    tree: &ComponentNodeTree,
    node_ids: &HashMap<u64, indextree::NodeId>,
    measure_self: &HashSet<u64>,
    placement_self: &HashSet<u64>,
) -> HashMap<NodeId, DirtyLayoutPath> {
    use std::collections::hash_map::Entry;

    let mut paths: HashMap<_, DirtyLayoutPath> = HashMap::default();
    for dirty_key in measure_self
        .iter()
        .chain(placement_self.difference(measure_self))
    {
        let mut current = node_ids.get(dirty_key).copied();
        let mut layout_child = None;
        while let Some(node_id) = current {
            let Some(node) = tree.get(node_id) else { break };
            let data = node.get();
            current = node.parent().filter(|_| data.popup.is_none());
            if data.role != NodeRole::Layout && current.is_some() {
                continue;
            }
            let (path, new) = match paths.entry(node_id) {
                Entry::Occupied(entry) => (entry.into_mut(), false),
                Entry::Vacant(entry) => (
                    entry.insert(DirtyLayoutPath {
                        measure: measure_self.contains(&data.instance_key),
                        placement: placement_self.contains(&data.instance_key),
                        children: SmallVec::new(),
                    }),
                    true,
                ),
            };
            if let Some(child) = layout_child
                && !path.measure
            {
                path.children.push(child);
            }
            // A previously visited parent already carries its own path to the root.
            if !new {
                break;
            }
            layout_child = Some(node_id);
        }
    }
    paths
}

fn record_layout_commands(
    root_node: indextree::NodeId,
    tree: &ComponentNodeTree,
    metadatas: &mut ComponentNodeMetaDatas,
) {
    struct DrawModifierChainContent<'a> {
        instance: u64,
        draw_nodes: &'a [(&'a dyn crate::modifier::DrawModifierNode, DrawLayoutBounds)],
        node_draw: &'a dyn crate::modifier::DrawModifierNode,
        node_bounds: Option<DrawLayoutBounds>,
        parent_bounds: DrawLayoutBounds,
        pending_start: usize,
    }

    struct TerminalDrawContent;

    impl DrawModifierContent for TerminalDrawContent {
        fn draw(&mut self, input: &mut RenderInput<'_>) {
            input.mark_content();
        }
    }

    impl DrawModifierContent for DrawModifierChainContent<'_> {
        fn draw(&mut self, input: &mut RenderInput<'_>) {
            input.finish_draw_range(self.pending_start, self.parent_bounds);
            if let Some(((draw_modifier, bounds), remaining)) = self.draw_nodes.split_first() {
                input.draw_bounds = *bounds;
                let start = input.recorded_op_count();
                let mut draw_ctx = DrawModifierContext {
                    render_input: input,
                };
                let mut next = DrawModifierChainContent {
                    instance: self.instance,
                    draw_nodes: remaining,
                    node_draw: self.node_draw,
                    node_bounds: self.node_bounds,
                    parent_bounds: *bounds,
                    pending_start: start,
                };
                crate::work::record(
                    self.instance,
                    crate::work::WorkPhase::Paint,
                    draw_modifier.diagnostic_name(),
                );
                draw_modifier.draw(&mut draw_ctx, &mut next);
                input.finish_draw_range(next.pending_start, *bounds);
            } else if let Some(bounds) = self.node_bounds {
                input.draw_bounds = bounds;
                let start = input.recorded_op_count();
                let mut draw_ctx = DrawModifierContext {
                    render_input: input,
                };
                crate::work::record(
                    self.instance,
                    crate::work::WorkPhase::Paint,
                    self.node_draw.diagnostic_name(),
                );
                self.node_draw.draw(&mut draw_ctx, &mut TerminalDrawContent);
                input.mark_content();
                input.finish_draw_range(start, bounds);
            }
            input.draw_bounds = self.parent_bounds;
            self.pending_start = input.recorded_op_count();
        }
    }

    let pending = std::mem::take(&mut metadatas.paint_dirty_nodes);
    let mut draw_nodes = Vec::new();
    for node_id in pending {
        let Some(node) = tree.get(node_id).filter(|node| !node.is_removed()) else {
            continue;
        };
        let visible = layer_ancestors(tree, node_id).all(|ancestor| {
            tree[ancestor].get().role != NodeRole::Layout
                || metadatas.get(&ancestor).is_some_and(|metadata| {
                    metadata.computed_data.is_some()
                        && (ancestor == root_node || metadata.rel_position.is_some())
                })
        });
        if !visible {
            continue;
        }
        let _phase = push_phase(RuntimePhase::Paint);
        let _instance = push_current_component_instance_key(node.get().instance_key);
        crate::runtime::clear_phase_state_reads(
            node.get().instance_key,
            crate::runtime::ReadPhase::Paint,
        );
        #[cfg(feature = "profiling")]
        let _record_profiler_guard = {
            let parent_id = node.parent();
            Some(ProfilerScopeGuard::new(
                ProfilerPhase::Record,
                Some(node_id),
                parent_id,
                Some(node.get().fn_name),
            ))
        };
        // Recording also runs on layout cache hits, so visual state must be
        // reset independently of measurement invalidation.
        let previous_visual = metadatas.get(&node_id).map(|metadata| {
            (
                metadata.clips_children,
                metadata.clip_region().copied(),
                metadata.opacity,
            )
        });
        if let Some(metadata) = metadatas.get_mut(&node_id) {
            metadata.fragment = Default::default();
            metadata.clips_children = false;
            metadata.set_clip_region(None);
            metadata.opacity = 1.0;
        }
        let mut input = RenderInput::new(node_id, metadatas);
        let node_ref = node.get();
        let mut bounds = Some(input.draw_bounds);
        let mut layer_index = 0;
        draw_nodes.clear();
        let layers = input.draw_layers();
        for action in node_ref.modifier.ordered_actions() {
            match action {
                OrderedModifierAction::Layout | OrderedModifierAction::PointerCoordinatesLayout => {
                    bounds = layers.get(layer_index).copied().flatten();
                    layer_index += 1;
                }
                OrderedModifierAction::Draw(node) => {
                    if let Some(bounds) = bounds {
                        draw_nodes.push((node, bounds));
                    }
                }
                _ => {}
            }
        }
        let mut content = DrawModifierChainContent {
            instance: node_ref.instance_logic_id,
            draw_nodes: &draw_nodes,
            node_draw: node_ref.draw_node.as_ref(),
            node_bounds: bounds,
            parent_bounds: input.draw_bounds,
            pending_start: 0,
        };
        content.draw(&mut input);
        let nested_clips_changed = input.finish_scoped_clips();
        metadatas.paint_changed.insert(node_id);
        if let Some(metadata) = metadatas.get_mut(&node_id) {
            metadata.paint_dirty = false;
        }
        let next_visual = metadatas.get(&node_id).map(|metadata| {
            (
                metadata.clips_children,
                metadata.clip_region().copied(),
                metadata.opacity,
            )
        });
        if previous_visual != next_visual || nested_clips_changed {
            metadatas.mark_geometry_dirty(node_id);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct PreparedLayoutMetadata {
    local_position: PxPosition,
    layer_transform: crate::LocalToWindow,
    local_to_window: crate::LocalToWindow,
    child_local_to_window: crate::LocalToWindow,
    child_clip_bounds: Option<crate::FloatRect>,
    size: PxSize,
    clips_children: bool,
    cumulative_opacity: f32,
    has_shape_clipping: bool,
}

impl PreparedLayoutMetadata {
    fn child_geometry_eq(&self, other: &Self) -> bool {
        self.child_local_to_window == other.child_local_to_window
            && self.child_clip_bounds == other.child_clip_bounds
            && self.cumulative_opacity == other.cumulative_opacity
            && self.has_shape_clipping == other.has_shape_clipping
    }
}

pub(crate) fn map_clip_region(
    mut region: crate::render::ClipRegion,
    transform: crate::LocalToWindow,
) -> crate::render::ClipRegion {
    region.position = transform.map_point(region.position);
    region.size = [
        region.size[0] * transform.scale(),
        region.size[1] * transform.scale(),
    ];
    if let crate::render::ClipShape::RoundedRectangle { ref mut radii, .. } = region.shape {
        for radius in radii {
            *radius *= transform.scale();
        }
    }
    region
}

fn record_frame_stage(timer: &mut Option<Instant>, stage: &'static str) {
    if let Some(start) = timer {
        tracing::debug!(target: "compost_ui::frame_cost", stage, duration_ns = start.elapsed().as_nanos(), "frame_stage_cpu");
        *start = Instant::now();
    }
}

fn geometry_parent(tree: &ComponentNodeTree, node_id: NodeId) -> Option<NodeId> {
    if is_popup(tree, node_id) {
        return None;
    }
    popup_anchor(tree, node_id)
}

/// The nearest layout ancestor, or the build root.
fn popup_anchor(tree: &ComponentNodeTree, node_id: NodeId) -> Option<NodeId> {
    node_id
        .ancestors(tree)
        .skip(1)
        .find(|&id| tree[id].get().role == NodeRole::Layout || tree[id].parent().is_none())
}

pub(crate) fn is_popup(tree: &ComponentNodeTree, node_id: NodeId) -> bool {
    tree.get(node_id)
        .is_some_and(|node| node.get().popup.is_some())
}

/// Ancestors of `node_id` up to and including the root of its layer, from
/// the node upwards.
pub(crate) fn layer_ancestors(
    tree: &ComponentNodeTree,
    node_id: NodeId,
) -> impl Iterator<Item = NodeId> + '_ {
    let mut done = false;
    node_id.ancestors(tree).take_while(move |&id| {
        if done {
            return false;
        }
        done = is_popup(tree, id);
        true
    })
}

/// The popup roots containing `node_id`, outermost first.
pub(crate) fn popup_chain(tree: &ComponentNodeTree, node_id: NodeId) -> SmallVec<[NodeId; 2]> {
    let mut chain: SmallVec<[NodeId; 2]> = node_id
        .ancestors(tree)
        .filter(|&id| is_popup(tree, id))
        .collect();
    chain.reverse();
    chain
}

/// Orders the layer containing `node_id` before positions within that layer.
///
/// Comparing `prefix ++ path` lexicographically places main content below
/// every popup, a popup's content below the popups it declares, and sibling
/// popups by modality and then opening order.
pub(crate) fn layer_order_prefix(
    tree: &ComponentNodeTree,
    node_id: NodeId,
) -> SmallVec<[usize; 4]> {
    let mut prefix = SmallVec::new();
    for popup in popup_chain(tree, node_id) {
        let config = tree[popup].get().popup.as_ref().expect("popup root");
        prefix.extend([
            1,
            usize::from(config.modal),
            usize::try_from(config.sequence).unwrap_or(usize::MAX),
        ]);
    }
    prefix.push(0);
    prefix
}

/// The stacking order of `node_id`: its layer, then its sibling path within
/// that layer. Later paths are drawn and hit-tested above earlier ones.
pub(crate) fn layer_order_path(tree: &ComponentNodeTree, node_id: NodeId) -> Vec<usize> {
    let mut path = layer_order_prefix(tree, node_id).to_vec();
    let start = path.len();
    // Compared before the siblings, whatever groups lie between.
    let mut stacked = None;
    for id in layer_ancestors(tree, node_id) {
        let node = tree[id].get();
        if node.role == NodeRole::Layout {
            path.extend(stacked.replace(node::z_index(node).order()));
        }
        path.push(sibling_index(id, tree));
    }
    path.extend(stacked);
    path[start..].reverse();
    path
}

/// Whether a modal popup blocks `node_id`.
pub(crate) fn blocked_by_modal(
    tree: &ComponentNodeTree,
    modal: Option<NodeId>,
    node_id: NodeId,
) -> bool {
    modal.is_some_and(|modal| !node_id.ancestors(tree).any(|id| id == modal))
}

fn layout_rect_in_space(
    tree: &ComponentNodeTree,
    metadata: &ComponentNodeMetaDatas,
    node_id: NodeId,
    local: crate::FloatRect,
) -> Option<crate::FloatRect> {
    let mut transform = crate::LocalToWindow::IDENTITY;
    let mut child_transform = None;
    let mut ancestors = node_id.ancestors(tree);
    while let Some(id) = ancestors.next() {
        let node = tree[id].get();
        if node.role != NodeRole::Layout {
            continue;
        }
        if node.popup.is_some() && !node.layout_coordinate_space {
            // Popup layers are placed in window coordinates rather than
            // relative to their parent, so map across them through the window.
            let space = ancestors.find(|&id| {
                let node = tree[id].get();
                node.role == NodeRole::Layout && node.layout_coordinate_space
            })?;
            let relative = metadata
                .get(&space)?
                .local_to_window?
                .inverse()
                .compose(metadata.get(&node_id)?.local_to_window?)?;
            return Some(relative.map_rect(local));
        }
        let prepared = metadata.get(&id)?.prepared_layout?;
        if let Some(child) = child_transform {
            transform = crate::LocalToWindow::new(node.children_scale, PxPosition::ZERO)?
                .compose(child)?
                .compose(transform)?;
        }
        if node.layout_coordinate_space {
            return Some(transform.map_rect(local));
        }
        child_transform = Some(
            crate::LocalToWindow::IDENTITY
                .with_local_origin(prepared.local_position)
                .compose(prepared.layer_transform)?,
        );
    }
    None
}

#[derive(Clone, Copy)]
struct InheritedGeometry {
    transform: crate::LocalToWindow,
    clip_bounds: Option<crate::FloatRect>,
    opacity: f32,
    has_shape_clipping: bool,
}

fn prepare_layout_metadata_for_node(
    node: &ComponentNode,
    metadata: &mut ComponentNodeMetaData,
    parent: InheritedGeometry,
    is_root: bool,
    reuse_local_placement: bool,
) -> (Option<PreparedLayoutMetadata>, bool) {
    metadata.has_shape_clipping = parent.has_shape_clipping
        || metadata.clip_region().is_some()
        || !metadata.nested_clips().is_empty();
    let rel_pos = match metadata.rel_position {
        Some(pos) => pos,
        None if is_root => PxPosition::ZERO,
        _ => {
            metadata.base_abs_position = None;
            metadata.abs_position = None;
            metadata.local_to_window = None;
            metadata.event_clip_bounds = None;
            metadata.prepared_layout = None;
            metadata.set_prepared_clip_region(None);
            metadata.geometry_initialized = true;
            return (None, false);
        }
    };
    let rel_pos = rel_pos + metadata.allocation_offset();
    let size = metadata.computed_data.map(PxSize::from).unwrap_or_default();
    let cached_placement = reuse_local_placement
        .then(|| {
            metadata
                .prepared_layout
                .as_ref()
                .filter(|previous| previous.size == size)
        })
        .flatten();
    let (local_position, layer_transform, input_positions) =
        if let Some(previous) = cached_placement {
            (previous.local_position, previous.layer_transform, None)
        } else {
            let _phase = push_phase(RuntimePhase::Place);
            let _instance = push_current_component_instance_key(node.instance_key);
            crate::runtime::clear_phase_state_reads(
                node.instance_key,
                crate::runtime::ReadPhase::Transform,
            );
            let (position, inputs) = node
                .modifier
                .resolve_placement(rel_pos, node.instance_logic_id);
            let layer_transform = node.modifier.resolve_layer_transform(size, position);
            (position, layer_transform, Some(inputs))
        };
    let local_to_window = parent
        .transform
        .with_local_origin(local_position)
        .compose(layer_transform)
        .expect("finite window layer transform");
    let input_parent = if layer_transform == crate::LocalToWindow::IDENTITY {
        parent.transform
    } else {
        local_to_window.with_local_origin(PxPosition::ZERO - local_position)
    };
    if let Some(positions) = input_positions {
        metadata.set_input_transforms(input_parent, positions);
    } else if let Some(transforms) = &mut metadata.input_transforms {
        transforms.parent = input_parent;
    }
    let base_self_position = input_parent.map_point(rel_pos);
    let self_position = local_to_window.translation();
    let child_scale = node.children_scale;
    let child_local_to_window = if child_scale == 1.0 {
        local_to_window
    } else {
        local_to_window
            .compose(
                crate::LocalToWindow::new(child_scale, PxPosition::ZERO)
                    .expect("Child scale must be finite and positive"),
            )
            .expect("Composed child transform must remain finite and invertible")
    };
    metadata.local_to_window = Some(local_to_window);
    if local_to_window.rotated() && metadata.clips_children {
        metadata.has_shape_clipping = true;
    }
    let cumulative_opacity = parent.opacity * metadata.opacity;
    metadata.base_abs_position = Some(base_self_position);
    metadata.abs_position = Some(self_position);
    metadata.event_clip_bounds = parent.clip_bounds;

    let clips_children = metadata.clips_children;
    let clip_region = metadata
        .clip_region()
        .map(|&region| map_clip_region(region, local_to_window));
    let previous_shape = metadata
        .prepared_layout
        .as_ref()
        .filter(|layout| layout.clips_children)
        .and(metadata.prepared_clip_region());
    let next_shape = clips_children.then_some(clip_region.as_ref()).flatten();
    let shape_changed = previous_shape != next_shape;
    let child_clip_bounds = if clips_children {
        let own_clip_bounds = metadata
            .clip_region()
            .map(|region| {
                local_to_window.map_rect(crate::FloatRect {
                    x: region.position.x,
                    y: region.position.y,
                    width: region.size[0],
                    height: region.size[1],
                })
            })
            .unwrap_or_else(|| {
                local_to_window
                    .map_rect(crate::FloatRect::from_position_size(PxPosition::ZERO, size))
            });
        let own_clip_bounds =
            metadata
                .nested_clips()
                .iter()
                .fold(own_clip_bounds, |bounds, clip| {
                    bounds
                        .intersection(local_to_window.map_rect(crate::FloatRect {
                            x: clip.position.x,
                            y: clip.position.y,
                            width: clip.size[0],
                            height: clip.size[1],
                        }))
                        .unwrap_or(crate::FloatRect::ZERO)
                });
        Some(parent.clip_bounds.map_or(own_clip_bounds, |parent| {
            parent
                .intersection(own_clip_bounds)
                .unwrap_or(crate::FloatRect::ZERO)
        }))
    } else {
        parent.clip_bounds
    };
    let prepared = PreparedLayoutMetadata {
        local_position,
        layer_transform,
        local_to_window,
        child_local_to_window,
        child_clip_bounds,
        size,
        clips_children,
        cumulative_opacity,
        has_shape_clipping: metadata.has_shape_clipping,
    };
    metadata.prepared_layout = Some(prepared);
    metadata.set_prepared_clip_region(clip_region);
    metadata.geometry_initialized = true;
    (Some(prepared), shape_changed)
}

fn popup_position(
    tree: &ComponentNodeTree,
    metadatas: &ComponentNodeMetaDatas,
    popup: NodeId,
    window_size: PxSize,
) -> Option<PxPosition> {
    let config = tree.get(popup)?.get().popup.as_ref()?;
    let anchor = popup_anchor(tree, popup)?;
    let anchor_metadata = metadatas.get(&anchor)?;
    anchor_metadata.abs_position?;
    let prepared = anchor_metadata.prepared_layout?;
    let size = metadatas.get(&popup)?.computed_data?;
    // The anchor as its children see it, so a popup stands clear of its padding.
    let content = anchor_metadata.draw_layout.content_bounds();
    let anchor = crate::LayoutCoordinates {
        local_size: content.map_or(prepared.size, |content| content.size.into()),
        local_to_window: content.map_or(prepared.local_to_window, |content| {
            prepared.local_to_window.with_local_origin(content.position)
        }),
        clip: anchor_metadata.event_clip_bounds,
        parent: None,
    };
    let bounds = crate::FloatRect::from_position_size(PxPosition::ZERO, window_size);
    let anchor_bounds = anchor.window_bounds();
    let visible_anchor = anchor_metadata
        .event_clip_bounds
        .map_or(Some(anchor_bounds), |clip| clip.intersection(anchor_bounds))
        .and_then(|visible| visible.intersection(bounds));
    Some(config.position.position(&crate::popup::PopupPositionInput {
        anchor,
        visible_anchor,
        bounds,
        popup_size: PxSize::new(size.width, size.height),
    }))
}

#[cfg(test)]
fn populate_layout_metadata(
    root_node: indextree::NodeId,
    tree: &ComponentNodeTree,
    metadatas: &mut ComponentNodeMetaDatas,
) -> u64 {
    populate_layers(
        root_node,
        &[],
        PxSize::default(),
        tree,
        metadatas,
        &mut PopupPlacementPhase::default(),
    )
}

#[derive(Default)]
struct PopupPlacementPhase {
    stationary_position: Option<PxPosition>,
    publish: HashSet<NodeId>,
    deferred: HashSet<NodeId>,
}

impl PopupPlacementPhase {
    fn holds_position(
        &mut self,
        popup: NodeId,
        metadata: &ComponentNodeMetaData,
        position: Option<PxPosition>,
    ) -> bool {
        let (Some(pointer), Some(old), Some(new), Some(transform), Some(size)) = (
            self.stationary_position,
            metadata.rel_position,
            position,
            metadata.local_to_window,
            metadata.computed_data,
        ) else {
            return false;
        };
        if self.publish.contains(&popup) {
            return false;
        }
        let bounds = crate::FloatRect::from_position_size(
            PxPosition::ZERO,
            PxSize::new(size.width, size.height),
        );
        let old_hit = bounds.contains(transform.inverse_point(pointer));
        let adjusted =
            PxPosition::from_f32_xy(pointer.x + old.x - new.x, pointer.y + old.y - new.y);
        if old_hit == bounds.contains(transform.inverse_point(adjusted)) {
            return false;
        }
        // Hover observers must see the latest main-tree geometry before a moved popup changes
        // the stationary hit target. Publish the layout-derived popup position after input.
        self.deferred.insert(popup);
        true
    }
}

fn populate_layers(
    root_node: indextree::NodeId,
    popups: &[NodeId],
    window_size: PxSize,
    tree: &ComponentNodeTree,
    metadatas: &mut ComponentNodeMetaDatas,
    popup_phase: &mut PopupPlacementPhase,
) -> u64 {
    let order_dirty = std::mem::take(&mut metadatas.placement_order_dirty);
    for id in order_dirty {
        if let Some(node) = tree.get(id).filter(|node| !node.is_removed()) {
            let id = if node.get().role == NodeRole::Layout || id == root_node {
                Some(id)
            } else {
                geometry_parent(tree, id)
            };
            if let Some(id) = id {
                metadatas.placement_order_dirty.insert(id);
                metadatas.geometry_dirty.insert(id);
            }
        }
    }
    let mut dirty = std::mem::take(&mut metadatas.geometry_dirty);
    dirty.retain(|&id| {
        tree.get(id)
            .filter(|node| !node.is_removed())
            .is_some_and(|node| node.get().role == NodeRole::Layout || id == root_node)
    });
    let mut dirty_children: HashMap<NodeId, SmallVec<[NodeId; 4]>> = HashMap::default();
    if !dirty.is_empty() {
        let seeds: Vec<_> = dirty.iter().copied().collect();
        for mut id in seeds {
            while let Some(parent) = geometry_parent(tree, id) {
                // `dirty.insert(parent)` stops at the first already-dirty ancestor,
                // so each `(parent, id)` edge is recorded at most once.
                dirty_children.entry(parent).or_default().push(id);
                if !dirty.insert(parent) {
                    break;
                }
                id = parent;
            }
        }
    }
    struct LayoutVisit<'a> {
        tree: &'a ComponentNodeTree,
        metadatas: &'a mut ComponentNodeMetaDatas,
        dirty: &'a mut HashSet<NodeId>,
        dirty_children: &'a HashMap<NodeId, SmallVec<[NodeId; 4]>>,
        root: NodeId,
        updates: u64,
    }

    impl LayoutVisit<'_> {
        fn visit(
            &mut self,
            node_id: NodeId,
            parent: InheritedGeometry,
            inherited_order_changed: bool,
            inherited_shape_clip_changed: bool,
            inherited_changed: bool,
        ) {
            let tree = self.tree;
            let metadatas = &mut *self.metadatas;
            metadatas.geometry_visits += 1;
            let Some(node) = tree.get(node_id).map(|node| node.get()) else {
                return;
            };
            let self_dirty = self.dirty.contains(&node_id);
            let (
                previous,
                was_hidden,
                became_placed,
                initialized,
                paint_dirty,
                prepared,
                publishes_geometry,
                size_changed,
                own_shape_changed,
            ) = if let Some(metadata) = metadatas.get_mut(&node_id) {
                let initialized = metadata.geometry_initialized;
                if initialized && !inherited_changed && !self_dirty {
                    return;
                }
                let previous = metadata.prepared_layout;
                let was_placed = metadata.abs_position.is_some();
                let was_hidden = metadata.prepared_layout.is_none();
                let paint_dirty = metadata.paint_dirty;
                let (prepared, own_shape_changed) = prepare_layout_metadata_for_node(
                    node,
                    metadata,
                    parent,
                    node_id == self.root,
                    initialized && !self_dirty,
                );
                let publishes_geometry = metadata.observes_geometry
                    || metadata.accessibility.is_some()
                    || metadata.clips_children
                    || prepared.is_some_and(|node| node.layer_transform.rotated())
                    || !metadata.fragment.ops().is_empty();
                let size_changed = metadata.observes_size
                    && (was_placed != prepared.is_some()
                        || previous.map(|layout| layout.size)
                            != prepared.map(|layout| layout.size));
                (
                    previous,
                    was_hidden,
                    !was_placed && prepared.is_some(),
                    initialized,
                    paint_dirty,
                    prepared,
                    publishes_geometry,
                    size_changed,
                    own_shape_changed,
                )
            } else {
                (None, true, false, false, false, None, false, false, false)
            };
            self.updates += 1;
            if size_changed {
                metadatas.size_changed.insert(node_id);
            }
            if previous.is_some_and(|node| node.layer_transform.rotated())
                != prepared.is_some_and(|node| node.layer_transform.rotated())
            {
                metadatas.paint_changed.insert(node_id);
            }
            if initialized && was_hidden && prepared.is_none() && !self_dirty {
                return;
            }
            let order_changed = metadatas.placement_order_dirty.remove(&node_id);
            let order_changed = order_changed || inherited_order_changed;
            if became_placed || order_changed {
                // Layout traversal skips groups. Their semantics inherit placement
                // and reading order from the enclosing layout.
                fn invalidate_groups(
                    tree: &ComponentNodeTree,
                    metadatas: &mut ComponentNodeMetaDatas,
                    parent: NodeId,
                    order_changed: bool,
                ) {
                    for child in parent.children(tree) {
                        if tree[child].get().role == NodeRole::Group {
                            if metadatas
                                .get(&child)
                                .is_some_and(|node| node.accessibility.is_some())
                            {
                                metadatas.geometry_changed.insert(child);
                                if order_changed {
                                    metadatas.placement_order_changed.insert(child);
                                }
                            }
                            invalidate_groups(tree, metadatas, child, order_changed);
                        }
                    }
                }
                invalidate_groups(tree, metadatas, node_id, order_changed);
            }
            if order_changed {
                metadatas.placement_order_changed.insert(node_id);
            }
            let changed = inherited_changed
                || !initialized
                || prepared != previous
                || order_changed
                || own_shape_changed;
            if changed && publishes_geometry {
                metadatas.geometry_changed.insert(node_id);
            }
            if prepared.is_some() && paint_dirty {
                metadatas.paint_dirty_nodes.insert(node_id);
            }
            if prepared.is_none() && node.role == NodeRole::Layout {
                for descendant in node_id.descendants(tree) {
                    let size_hidden = if let Some(metadata) = metadatas.get_mut(&descendant) {
                        let size_hidden = metadata.observes_size && metadata.abs_position.is_some();
                        metadata.base_abs_position = None;
                        metadata.abs_position = None;
                        metadata.local_to_window = None;
                        metadata.event_clip_bounds = None;
                        size_hidden
                    } else {
                        false
                    };
                    if size_hidden {
                        metadatas.size_changed.insert(descendant);
                    }
                    metadatas.geometry_changed.insert(descendant);
                }
                return;
            }
            let child_geometry = prepared.map_or(parent, |prepared| InheritedGeometry {
                transform: prepared.child_local_to_window,
                clip_bounds: prepared.child_clip_bounds,
                opacity: prepared.cumulative_opacity,
                has_shape_clipping: prepared.has_shape_clipping,
            });
            // Shape changes can invalidate descendant hit tests without changing
            // their rectangular clip bounds or coordinate transforms.
            let shape_clip_changed = inherited_shape_clip_changed || own_shape_changed;
            let children_changed = !initialized
                || became_placed
                || order_changed
                || shape_clip_changed
                || match (previous, prepared) {
                    (Some(previous), Some(prepared)) => !previous.child_geometry_eq(&prepared),
                    (None, None) => false,
                    _ => true,
                };
            let dirty_children = self.dirty_children;
            let mut visit_child = |child| {
                self.visit(
                    child,
                    child_geometry,
                    order_changed,
                    shape_clip_changed,
                    children_changed,
                );
            };
            if children_changed {
                if let Some(children) = node.layout_children.as_ref() {
                    for &child in children.iter() {
                        visit_child(child);
                    }
                } else {
                    for &child in direct_layout_children(node_id, tree).iter() {
                        visit_child(child);
                    }
                }
            } else if let Some(children) = dirty_children.get(&node_id) {
                for &child in children {
                    visit_child(child);
                }
            }
        }
    }
    let mut visit = LayoutVisit {
        tree,
        metadatas,
        dirty: &mut dirty,
        dirty_children: &dirty_children,
        root: root_node,
        updates: 0,
    };
    visit.visit(
        root_node,
        InheritedGeometry {
            transform: crate::LocalToWindow::IDENTITY,
            clip_bounds: None,
            opacity: 1.0,
            has_shape_clipping: false,
        },
        false,
        false,
        false,
    );
    // Anchors precede the popups they position, either in the main tree or
    // in an earlier popup.
    for &popup in popups {
        let position = popup_position(tree, visit.metadatas, popup, window_size);
        if let Some(metadata) = visit.metadatas.get_mut(&popup)
            && metadata.rel_position != position
            && !popup_phase.holds_position(popup, metadata, position)
        {
            metadata.rel_position = position;
            visit.dirty.insert(popup);
        }
        visit.visit(
            popup,
            InheritedGeometry {
                transform: crate::LocalToWindow::IDENTITY,
                clip_bounds: None,
                opacity: 1.0,
                has_shape_clipping: false,
            },
            false,
            false,
            false,
        );
    }
    visit.updates
}

#[cfg(test)]
fn build_render_graph(
    root: NodeId,
    tree: &ComponentNodeTree,
    metadata: &mut ComponentNodeMetaDatas,
    viewport: PxSize,
) -> RenderGraph {
    let changed = root.descendants(tree).collect();
    scene::FrameScene::default()
        .update(
            root,
            tree,
            metadata,
            &changed,
            &HashSet::default(),
            viewport,
        )
        .0
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{
        Px,
        component_tree::{ComponentNode, NodeRole},
    };

    fn node_with_role(
        name: &'static str,
        role: NodeRole,
        instance_logic_id: u64,
        instance_key: u64,
    ) -> ComponentNode {
        ComponentNode {
            instance_logic_id,
            instance_key,
            ..ComponentNode::new(name, role)
        }
    }

    fn node(name: &'static str, instance_logic_id: u64, instance_key: u64) -> ComponentNode {
        node_with_role(name, NodeRole::Layout, instance_logic_id, instance_key)
    }

    #[test]
    fn unchanged_child_coordinates_stop_geometry_propagation_but_shape_changes_reach_inputs() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let moving = tree.add_node(node("moving", 2, 2));
        let pinned = tree.add_node(node("pinned", 3, 3));
        let inner = tree.add_node(node("inner", 4, 4));
        let mut control = node("control", 5, 5);
        control
            .interaction_mut()
            .pointer_handlers
            .push(Box::new(|_| {}));
        let leaf = tree.add_node(control);
        for _ in 0..5 {
            tree.pop_node();
        }
        for id in [root, moving, pinned, inner, leaf] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(100),
                height: Px(100),
            });
            metadata.rel_position = Some(PxPosition::ZERO);
            metadata.placement_order = Some(0);
        }
        node::place_node(leaf, PxPosition::new(Px(2), Px(2)), 0, &mut tree.metadatas);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        tree.metadatas.geometry_changed.clear();
        tree.metadatas.geometry_visits = 0;

        node::place_node(
            moving,
            PxPosition::new(Px(35), Px(0)),
            0,
            &mut tree.metadatas,
        );
        node::place_node(
            pinned,
            PxPosition::new(Px(-35), Px(0)),
            0,
            &mut tree.metadatas,
        );
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert_eq!(
            tree.metadatas
                .get(&leaf)
                .expect("test fixture entry exists")
                .abs_position,
            Some(PxPosition::new(Px(2), Px(2)))
        );
        assert!(
            !tree.metadatas.geometry_changed.contains(&leaf),
            "a counter-translated branch must not invalidate unchanged descendant input geometry"
        );
        assert_eq!(tree.metadatas.geometry_visits, 3);

        tree.metadatas.geometry_changed.clear();
        tree.metadatas.entry_or_default(pinned).computed_data = Some(ComputedData {
            width: Px(120),
            height: Px(100),
        });
        tree.metadatas.mark_geometry_dirty(pinned);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert!(
            !tree.metadatas.geometry_changed.contains(&leaf),
            "an unclipped parent's size must not invalidate unchanged child coordinates"
        );

        node::place_node(leaf, PxPosition::new(Px(3), Px(3)), 0, &mut tree.metadatas);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert_eq!(
            tree.metadatas
                .get(&leaf)
                .expect("test fixture entry exists")
                .abs_position,
            Some(PxPosition::new(Px(3), Px(3)))
        );
        assert!(tree.metadatas.geometry_changed.contains(&leaf));

        let clip = crate::render::ClipRegion {
            position: PxPosition::ZERO,
            size: [100.0, 100.0],
            shape: crate::render::ClipShape::RoundedRectangle {
                radii: [0.0; 4],
                exponents: [2.0; 4],
            },
        };
        let metadata = tree.metadatas.entry_or_default(root);
        metadata.clips_children = true;
        metadata.set_clip_region(Some(clip));
        tree.metadatas.mark_geometry_dirty(root);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert!(inside_shape_clips(
            &tree.tree,
            &tree.metadatas,
            leaf,
            PxPosition::new(Px(4), Px(4))
        ));
        tree.metadatas.geometry_changed.clear();

        tree.metadatas
            .entry_or_default(root)
            .set_clip_region(Some(crate::render::ClipRegion {
                shape: crate::render::ClipShape::RoundedRectangle {
                    radii: [40.0; 4],
                    exponents: [2.0; 4],
                },
                ..clip
            }));
        tree.metadatas.mark_geometry_dirty(root);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert!(tree.metadatas.geometry_changed.contains(&leaf));
        assert!(!inside_shape_clips(
            &tree.tree,
            &tree.metadatas,
            leaf,
            PxPosition::new(Px(4), Px(4))
        ));

        tree.metadatas.geometry_changed.clear();
        tree.metadatas.entry_or_default(root).set_clip_region(None);
        tree.metadatas.mark_geometry_dirty(root);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert!(tree.metadatas.geometry_changed.contains(&leaf));
        assert!(inside_shape_clips(
            &tree.tree,
            &tree.metadatas,
            leaf,
            PxPosition::new(Px(4), Px(4))
        ));

        tree.metadatas.entry_or_default(pinned).rel_position = None;
        tree.metadatas.mark_geometry_dirty(pinned);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert!(
            tree.metadatas
                .get(&leaf)
                .expect("test fixture entry exists")
                .abs_position
                .is_none()
        );
        tree.metadatas.entry_or_default(inner).geometry_initialized = false;
        node::place_node(
            pinned,
            PxPosition::new(Px(-35), Px(0)),
            0,
            &mut tree.metadatas,
        );
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        assert_eq!(
            tree.metadatas
                .get(&leaf)
                .expect("test fixture entry exists")
                .abs_position,
            Some(PxPosition::new(Px(3), Px(3)))
        );
    }

    #[derive(Clone, Default, PartialEq)]
    struct RevealProbe {
        handler: crate::testing::TestProbe<
            Option<crate::CallbackWith<crate::focus::FocusRevealRequest, bool>>,
        >,
        scroll: crate::testing::TestProbe<i32>,
        rects: crate::testing::TestProbe<Vec<crate::PxRect>>,
    }

    #[crate::compost]
    fn retry_reveal_callback_fixture(probe: RevealProbe) {
        let handler = crate::CallbackWith::new({
            let probe = probe.clone();
            move |request: crate::focus::FocusRevealRequest| {
                probe
                    .rects
                    .with_mut(|rects| rects.push(request.target_rect));
                probe.scroll.set(-request.target_rect.y.0);
                true
            }
        });
        probe.handler.set(Some(handler));
        crate::layout::layout(crate::layout::Stack);
    }

    fn reveal_viewport_tree(
        probe: RevealProbe,
    ) -> (
        ComponentTree,
        NodeId,
        crate::focus::FocusRegistration,
        crate::testing::UiTest<'static>,
    ) {
        use crate::focus::{FocusNode, FocusRegistration};

        let mut session = crate::testing::UiTest::new().content({
            let probe = probe.clone();
            move || retry_reveal_callback_fixture(probe.clone())
        });
        session.frame();
        probe.rects.with_mut(Vec::clear);
        probe.scroll.set(0);
        let mut tree = ComponentTree::new();
        let mut viewport = node("viewport", 1, 1);
        viewport.interaction_mut().focus_reveal_handler = probe.handler.get();
        let root = tree.add_node(viewport);
        let focus = FocusRegistration::target(FocusNode::new());
        let mut target = node("focused control", 2, 2);
        target.interaction_mut().focus_registration = Some(focus);
        let target = tree.add_node(target);
        tree.pop_node();
        tree.pop_node();
        for (id, y, width, height) in [(root, 0, 200, 100), (target, 300, 80, 24)] {
            let metadata = tree
                .metadatas
                .get_mut(&id)
                .expect("test fixture entry exists");
            metadata.abs_position = Some(PxPosition::new(Px::ZERO, Px(y)));
            metadata.base_abs_position = metadata.abs_position;
            metadata.computed_data = Some(ComputedData {
                width: Px(width),
                height: Px(height),
            });
        }
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        (tree, root, focus, session)
    }

    #[test]
    fn pending_focus_reveal_retries_a_keyboard_barrier_without_queued_input() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let probe = RevealProbe::default();
        use crate::focus::{self, bind_focus_owner};

        let (mut tree, _, focus, _session) = reveal_viewport_tree(probe.clone());
        {
            let _binding = bind_focus_owner(&mut tree.focus_owner);
            focus::defer_keyboard_until_layout();
        }
        assert!(
            !needs_deferred_focus_retry(&tree.focus_owner, false),
            "a barrier without pending work must not schedule an idle retry"
        );
        tree.focus_owner.request_focus(focus.id);
        assert!(
            needs_deferred_focus_retry(&tree.focus_owner, false),
            "a pending reveal must schedule another pass even without keyboard or IME events"
        );
        tree.focus_owner.begin_layout();
        assert!(needs_deferred_focus_retry(&tree.focus_owner, false));
        tree.focus_owner.finish_layout();
        assert!(
            tree.has_pending_focus_reveal(),
            "post-layout scheduling must still retry an unconsumed reveal even after the barrier clears"
        );
        assert!(tree.pending_focused_input.is_empty());
        assert!(dispatch_pending_focus_reveal_request(
            &tree.tree,
            &tree.metadatas,
            &mut tree.focus_owner,
            false
        ));
        assert_eq!(
            probe.scroll.get(),
            -300,
            "the settled barrier must allow the real viewport handler to reveal the pending target"
        );
        assert_eq!(
            probe.rects.with(|rects| rects.clone()),
            [crate::PxRect::new(Px::ZERO, Px(300), Px(80), Px(24))]
        );
        assert!(!needs_deferred_focus_retry(&tree.focus_owner, false));
        assert!(
            !tree.has_pending_focus_reveal(),
            "the post-flush scheduler must stop retrying once the viewport has handled the request"
        );
    }

    #[test]
    fn reveal_retry_consumes_the_request_before_a_later_pointer_frame() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let probe = RevealProbe::default();
        let (mut tree, root, focus, _session) = reveal_viewport_tree(probe.clone());
        tree.focus_owner.request_focus(focus.id);
        assert!(dispatch_pending_focus_reveal_request(
            &tree.tree,
            &tree.metadatas,
            &mut tree.focus_owner,
            true
        ));
        assert_eq!(
            probe.scroll.get(),
            -300,
            "the retry must deliver the actual pending reveal to the viewport handler"
        );
        assert_eq!(
            probe.rects.with(|rects| rects.clone()),
            [crate::PxRect::new(Px::ZERO, Px(300), Px(80), Px(24))]
        );
        probe.scroll.set(-600);
        let mut pointer = Some(PxPosition::new(Px(180), Px(50)));
        let mut changes = [crate::PointerChange {
            timestamp: crate::time::Instant::now(),
            pointer_id: crate::MOUSE_POINTER_ID,
            content: crate::CursorEventContent::Moved(
                pointer.expect("test fixture provides pointer"),
            ),
            gesture_state: crate::GestureState::TapCandidate,
            sampled_position: Default::default(),
            consumed: false,
            tap_claimed: false,
            scroll_discrete: None,
            live_consumption: None,
        }];
        tree.dispatch_pointer_input(
            root,
            &mut changes,
            &mut pointer,
            winit::keyboard::ModifiersState::empty(),
        );
        assert!(
            !dispatch_pending_focus_reveal_request(
                &tree.tree,
                &tree.metadatas,
                &mut tree.focus_owner,
                false
            ),
            "an ordinary pointer frame must not repeat a reveal already handled by the retry"
        );
        assert_eq!(
            probe.scroll.get(),
            -600,
            "the later pointer frame preserves the user's new scroll position"
        );
        assert_eq!(probe.rects.with(Vec::len), 1);
        assert!(
            dispatch_pending_focus_reveal_request(
                &tree.tree,
                &tree.metadatas,
                &mut tree.focus_owner,
                true
            ),
            "an explicit retry without a new request still visits the active target"
        );
        assert_eq!(probe.rects.with(Vec::len), 2);
    }

    #[test]
    fn newer_nonzero_scroll_suppresses_only_the_reveal_of_an_older_deferred_focus_command() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let probe = RevealProbe::default();
        use crate::focus::{FocusNode, FocusRegistration};

        for delta_y in [0.0, -24.0] {
            for newer_request_before_attach in [false, true] {
                let (mut tree, root, original, _session) = reveal_viewport_tree(probe.clone());
                let original_node = tree
                    .focus_owner
                    .component_node_id_of(original.id)
                    .expect("test fixture provides component_node_id_of");
                let delayed = FocusRegistration::target(FocusNode::new());
                tree.focus_owner.request_focus(delayed.id);
                let mut pointer = Some(PxPosition::new(Px(180), Px(50)));
                let mut changes = [crate::PointerChange {
                    timestamp: crate::time::Instant::now(),
                    pointer_id: crate::MOUSE_POINTER_ID,
                    content: crate::CursorEventContent::Scroll(crate::cursor::ScrollEventContent {
                        delta_x: 0.0,
                        delta_y,
                        unit: crate::cursor::ScrollDeltaUnit::Pixel,
                        source: crate::cursor::ScrollEventSource::Wheel,
                    }),
                    gesture_state: crate::GestureState::TapCandidate,
                    sampled_position: Default::default(),
                    consumed: false,
                    tap_claimed: false,
                    scroll_discrete: None,
                    live_consumption: None,
                }];
                tree.dispatch_pointer_input(
                    root,
                    &mut changes,
                    &mut pointer,
                    winit::keyboard::ModifiersState::empty(),
                );
                if newer_request_before_attach {
                    tree.focus_owner.request_focus(original.id);
                }

                let mut target = node("delayed focus target", 3, 3);
                target.interaction_mut().focus_registration = Some(delayed);
                let target = tree.add_node(target);
                tree.pop_node();
                root.append(target, &mut tree.tree);
                let metadata = tree
                    .metadatas
                    .get_mut(&target)
                    .expect("test fixture entry exists");
                metadata.abs_position = Some(PxPosition::new(Px(0), Px(500)));
                metadata.base_abs_position = metadata.abs_position;
                metadata.computed_data = Some(ComputedData {
                    width: Px(80),
                    height: Px(24),
                });
                tree.focus_owner.sync_from_component_tree(root, &tree.tree);
                tree.focus_owner.commit_pending();
                assert_eq!(
                    tree.focus_owner.active_component_node_id(),
                    Some(if newer_request_before_attach {
                        original_node
                    } else {
                        target
                    })
                );
                assert_eq!(
                    dispatch_pending_focus_reveal_request(
                        &tree.tree,
                        &tree.metadatas,
                        &mut tree.focus_owner,
                        false,
                    ),
                    newer_request_before_attach || delta_y == 0.0,
                    "a zero scroll must preserve the deferred reveal; a newer nonzero scroll must suppress it"
                );
                assert_eq!(
                    probe.rects.with(Vec::len),
                    usize::from(newer_request_before_attach || delta_y == 0.0)
                );

                tree.focus_owner
                    .request_focus(if newer_request_before_attach {
                        delayed.id
                    } else {
                        original.id
                    });
                assert!(dispatch_pending_focus_reveal_request(
                    &tree.tree,
                    &tree.metadatas,
                    &mut tree.focus_owner,
                    false,
                ));
                let revealed_y = if newer_request_before_attach {
                    500
                } else {
                    300
                };
                assert_eq!(probe.scroll.get(), -revealed_y);
                assert_eq!(
                    probe.rects.with(|rects| rects.last().copied()),
                    Some(crate::PxRect::new(Px(0), Px(revealed_y), Px(80), Px(24)))
                );
            }
        }
    }

    #[test]
    fn isolated_opacity_wraps_only_inner_drawing_and_children() {
        use crate::render::{AlphaMask, Command, DrawCommand};

        #[derive(Clone, Copy, PartialEq)]
        struct Paint(u8);
        impl DrawCommand for Paint {
            fn apply_opacity(&mut self, _: f32) {
                panic!("isolated opacity must not change an individual draw")
            }
        }
        impl crate::DrawModifierNode for Paint {
            fn draw(
                &self,
                ctx: &mut crate::DrawModifierContext<'_, '_>,
                content: &mut dyn crate::DrawModifierContent,
            ) {
                ctx.render_input
                    .metadata_mut()
                    .fragment_mut()
                    .push_draw_command(*self);
                content.draw(ctx.render_input);
            }
        }
        #[derive(Clone, Copy, PartialEq)]
        struct Half;
        impl crate::DrawModifierNode for Half {
            fn draw(
                &self,
                ctx: &mut crate::DrawModifierContext<'_, '_>,
                content: &mut dyn crate::DrawModifierContent,
            ) {
                ctx.render_input
                    .draw_layer(AlphaMask::Uniform(0.5), content);
            }
        }
        #[derive(Clone, Copy, PartialEq)]
        struct Tile;
        impl crate::LayoutPolicy for Tile {
            fn measure(
                &self,
                _: &mut crate::layout::MeasureScope<'_>,
            ) -> Result<crate::layout::LayoutResult, crate::MeasurementError> {
                Ok(crate::layout::LayoutResult::new(ComputedData {
                    width: Px(20),
                    height: Px(20),
                }))
            }
        }

        #[crate::compost]
        fn painted_tile(id: u8) {
            crate::layout::layout(Tile).draw(Paint(id));
        }

        #[crate::compost]
        fn overlapping_tiles() {
            crate::layout::layout(crate::layout::Stack)
                .modifier(
                    crate::Modifier::new()
                        .push_draw(Paint(1))
                        .push_draw(Half)
                        .push_draw(Paint(2)),
                )
                .child(|| {
                    painted_tile(3);
                    painted_tile(4);
                });
        }

        let session = crate::RuntimeSession::new();
        let _scope = session.enter();
        crate::build_tree::build_component_tree(&overlapping_tiles);
        let layout_dirty_nodes = crate::runtime::take_layout_dirty_nodes();
        let graph = crate::runtime::CompostRuntime::with_mut(|runtime| {
            runtime.component_tree.begin_frame_diagnostics();
            runtime
                .component_tree
                .compute(
                    ComputeParams {
                        screen_size: PxSize::new(Px(32), Px(32)),
                        cursor_position: None,
                        pointer_changes: Vec::new(),
                        keyboard_events: Vec::new(),
                        ime_events: Vec::new(),
                        retry_focus_move: None,
                        retry_focus_reveal: false,
                        modifiers: Default::default(),
                        layout_dirty_nodes,
                    },
                    ComputeMode::Full,
                )
                .0
        });
        let operations: Vec<_> = graph
            .ops()
            .iter()
            .map(|op| match &op.command {
                Command::AlphaMaskPush(AlphaMask::Uniform(0.5)) => 8,
                Command::AlphaMaskPop => 9,
                command => {
                    command
                        .downcast_draw_ref::<Paint>()
                        .expect("a paint operation")
                        .0
                }
            })
            .collect();
        assert_eq!(operations, [1, 8, 2, 3, 4, 9]);
    }

    #[test]
    fn retained_scene_keeps_child_drawing_when_parent_paint_appears_and_disappears() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        #[derive(Clone)]
        struct Marker(u32);
        impl crate::render::DrawCommand for Marker {
            fn apply_opacity(&mut self, _: f32) {}
        }
        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let wrapper = tree.add_node(node("wrapper", 2, 2));
        let visual = tree.add_node(node("visual", 3, 3));
        let label = tree.add_node(node("label", 4, 4));
        tree.pop_node();
        tree.pop_node();
        tree.pop_node();
        let sibling = tree.add_node(node("sibling", 5, 5));
        tree.pop_node();
        tree.pop_node();
        for id in [root, wrapper, visual, label, sibling] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(32),
                height: Px(32),
            });
            metadata.rel_position = Some(PxPosition::ZERO);
        }
        tree.metadatas
            .entry_or_default(label)
            .fragment
            .push_draw_command(Marker(1));
        tree.metadatas
            .entry_or_default(sibling)
            .fragment
            .push_draw_command(Marker(2));
        tree.metadatas.entry_or_default(label).rel_position = None;
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let mut scene = scene::FrameScene::default();
        let viewport = PxSize::new(Px(100), Px(100));
        scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &root.descendants(&tree.tree).collect(),
            &HashSet::default(),
            viewport,
        );
        tree.metadatas.geometry_changed.clear();
        node::place_node(label, PxPosition::ZERO, 0, &mut tree.metadatas);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let (revealed, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(revealed.ops().len(), 2);
        tree.metadatas.geometry_changed.clear();
        for painted in [true, false, true, false] {
            let metadata = tree.metadatas.entry_or_default(visual);
            metadata.fragment = Default::default();
            if painted {
                metadata.fragment.push_draw_command(Marker(3));
            }
            tree.metadatas.paint_changed.insert(visual);
            let (graph, _) = scene.update(
                root,
                &tree.tree,
                &tree.metadatas,
                &HashSet::default(),
                &HashSet::default(),
                viewport,
            );
            let values = graph
                .ops()
                .iter()
                .filter_map(|op| op.command.downcast_draw_ref::<Marker>())
                .map(|marker| marker.0)
                .collect::<Vec<_>>();
            assert_eq!(values, if painted { vec![3, 1, 2] } else { vec![1, 2] });
            tree.metadatas.paint_changed.clear();
        }
    }

    #[test]
    fn retained_scene_reuses_fragment_commands_on_translation_and_refreshes_paint() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::testing::TestProbe;

        struct Marker {
            clones: TestProbe<usize>,
            value: u32,
            opacity: f32,
        }

        impl Clone for Marker {
            fn clone(&self) -> Self {
                self.clones.with_mut(|clones| *clones += 1);
                Self {
                    clones: self.clones.clone(),
                    value: self.value,
                    opacity: self.opacity,
                }
            }
        }

        impl crate::render::DrawCommand for Marker {
            fn apply_opacity(&mut self, opacity: f32) {
                self.opacity *= opacity;
            }
        }

        let clones = TestProbe::new(0usize);
        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let leaf = tree.add_node(node("leaf", 2, 2));
        tree.pop_node();
        let outside = tree.add_node(node("outside", 3, 3));
        tree.pop_node();
        let sibling = tree.add_node(node("sibling", 4, 4));
        tree.pop_node();
        tree.pop_node();
        for id in [root, leaf, outside, sibling] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(32),
                height: Px(32),
            });
            metadata.rel_position = Some(PxPosition::ZERO);
        }
        let outside_clones = TestProbe::new(0usize);
        let metadata = tree.metadatas.entry_or_default(outside);
        metadata.rel_position = Some(PxPosition::from_f32_xy(150.0, 0.0));
        metadata.fragment.push_draw_command(Marker {
            clones: outside_clones.clone(),
            value: 3,
            opacity: 1.0,
        });
        tree.metadatas
            .entry_or_default(sibling)
            .fragment
            .push_draw_command(Marker {
                clones: TestProbe::new(0usize),
                value: 5,
                opacity: 1.0,
            });
        tree.metadatas
            .entry_or_default(leaf)
            .fragment
            .push_draw_command(Marker {
                clones: clones.clone(),
                value: 1,
                opacity: 1.0,
            });
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let viewport = PxSize::new(Px(100), Px(100));
        let mut scene = scene::FrameScene::default();
        scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &root.descendants(&tree.tree).collect(),
            &HashSet::default(),
            viewport,
        );
        clones.set(0);
        tree.metadatas.geometry_changed.clear();
        let metadata = tree.metadatas.entry_or_default(outside);
        metadata.fragment = Default::default();
        metadata.fragment.push_draw_command(Marker {
            clones: outside_clones,
            value: 4,
            opacity: 1.0,
        });
        tree.metadatas.paint_changed.insert(outside);
        let (graph, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(
            clones.get(),
            0,
            "offscreen paint must not reassemble unchanged visible commands"
        );
        assert_eq!(
            graph
                .ordered_ops(None)
                .filter_map(|op| op.command.downcast_draw_ref::<Marker>())
                .map(|marker| marker.value)
                .collect::<Vec<_>>(),
            vec![1, 5]
        );
        tree.metadatas.paint_changed.clear();
        tree.metadatas.geometry_changed.insert(leaf);
        scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(
            clones.get(),
            0,
            "an unchanged draw in the geometry journal must retain its visible output"
        );
        for (offset, opacity) in [(1.25, 1.0), (2.5, 0.5), (3.75, 0.5)] {
            clones.set(0);
            tree.metadatas.geometry_changed.clear();
            tree.metadatas.mark_geometry_dirty(root);
            let metadata = tree.metadatas.entry_or_default(root);
            metadata.rel_position = Some(PxPosition::from_f32_xy(offset, 0.0));
            metadata.opacity = opacity;
            populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
            assert!(
                !tree.metadatas.geometry_changed.contains(&root),
                "a passive layout must not publish geometry notifications for its own translation"
            );
            assert_eq!(
                tree.metadatas
                    .get(&root)
                    .expect("test fixture entry exists")
                    .abs_position,
                Some(PxPosition::from_f32_xy(offset, 0.0)),
                "passive layout coordinates must remain available for inspection"
            );
            assert!(tree.metadatas.geometry_changed.contains(&leaf));
            let (graph, _) = scene.update(
                root,
                &tree.tree,
                &tree.metadatas,
                &HashSet::default(),
                &HashSet::default(),
                viewport,
            );
            let op = graph
                .ordered_ops(None)
                .find(|op| op.command.downcast_draw_ref::<Marker>().is_some())
                .expect("test fixture value is present");
            let marker = op
                .command
                .downcast_draw_ref::<Marker>()
                .expect("test fixture provides downcast_draw_ref");
            assert_eq!(marker.value, 1);
            assert_eq!(marker.opacity, opacity);
            assert_eq!(
                clones.get(),
                usize::from(opacity != 1.0),
                "translation must reuse recorded content when materializing the frame"
            );
            assert_eq!(
                op.geometry.window_origin(),
                PxPosition::from_f32_xy(offset, 0.0)
            );
        }
        let metadata = tree.metadatas.entry_or_default(leaf);
        metadata.fragment = Default::default();
        metadata.fragment.push_draw_command(Marker {
            clones,
            value: 2,
            opacity: 1.0,
        });
        tree.metadatas.paint_changed.insert(leaf);
        let (graph, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        let marker = graph
            .ordered_ops(None)
            .find_map(|op| op.command.downcast_draw_ref::<Marker>())
            .expect("test fixture provides downcast_draw_ref");
        assert_eq!(marker.value, 2);
        assert_eq!(marker.opacity, 0.5);
        tree.metadatas.paint_changed.clear();
        for (offset, width, visible) in [
            (150.0, 100, false),
            (160.0, 100, false),
            (160.0, 200, true),
            (160.0, 100, false),
            (0.25, 100, true),
        ] {
            tree.metadatas.geometry_changed.clear();
            tree.metadatas.mark_geometry_dirty(root);
            tree.metadatas.entry_or_default(root).rel_position =
                Some(PxPosition::from_f32_xy(offset, 0.0));
            populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
            let (graph, _) = scene.update(
                root,
                &tree.tree,
                &tree.metadatas,
                &HashSet::default(),
                &HashSet::default(),
                PxSize::new(Px(width), Px(100)),
            );
            assert_eq!(
                graph
                    .ordered_ops(None)
                    .any(|op| op.command.downcast_draw_ref::<Marker>().is_some()),
                visible,
                "retained visibility must follow translation and viewport resizing"
            );
        }
        tree.metadatas.geometry_changed.clear();
        tree.metadatas.mark_geometry_dirty(outside);
        tree.metadatas.entry_or_default(outside).rel_position =
            Some(PxPosition::from_f32_xy(40.0, 0.0));
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let (graph, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(
            graph
                .ordered_ops(None)
                .filter_map(|op| op.command.downcast_draw_ref::<Marker>())
                .map(|marker| marker.value)
                .collect::<Vec<_>>(),
            vec![2, 4, 5],
            "revealing an omitted branch must publish its latest paint in sibling order"
        );
    }

    #[test]
    fn unplaced_layout_subtrees_hide_geometry_input_drawing_semantics_and_focus() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{FocusNode, FocusRegistration};

        #[derive(Clone)]
        struct Marker;

        impl crate::render::DrawCommand for Marker {
            fn apply_opacity(&mut self, _opacity: f32) {}
        }

        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        tree.add_node(node_with_role("transparent", NodeRole::Group, 2, 2));
        let panel = tree.add_node(node("panel", 3, 3));
        tree.add_node(node_with_role("content", NodeRole::Group, 4, 4));
        let leaf_focus = FocusRegistration::target(FocusNode::new());
        let mut leaf_node = node("leaf", 5, 5);
        leaf_node.interaction_mut().focus_registration = Some(leaf_focus);
        let leaf = tree.add_node(leaf_node);
        for _ in 0..4 {
            tree.pop_node();
        }
        let outside_focus = FocusRegistration::target(FocusNode::new());
        let mut outside_node = node("outside", 6, 6);
        outside_node.interaction_mut().focus_registration = Some(outside_focus);
        let outside = tree.add_node(outside_node);
        tree.pop_node();
        tree.pop_node();
        for (id, length) in [(root, 200), (panel, 30), (leaf, 6), (outside, 6)] {
            tree.metadatas.entry_or_default(id).computed_data = Some(ComputedData {
                width: Px(length),
                height: Px(length),
            });
        }
        tree.metadatas.entry_or_default(leaf).rel_position = Some(PxPosition::new(Px(4), Px(5)));
        tree.metadatas.entry_or_default(outside).rel_position =
            Some(PxPosition::new(Px(240), Px(240)));
        tree.metadatas.entry_or_default(root).clips_children = true;
        tree.metadatas.entry_or_default(leaf).set_accessibility(
            Some(
                crate::accessibility::AccessibilityNode::new()
                    .with_role(accesskit::Role::Button)
                    .with_label("Panel action"),
            ),
            None,
        );
        for position in [Some(20), None, Some(40)] {
            tree.metadatas.mark_geometry_dirty(panel);
            tree.metadatas.entry_or_default(panel).rel_position =
                position.map(|position| PxPosition::new(Px(position), Px(position)));
            let metadata = tree.metadatas.entry_or_default(leaf);
            metadata.fragment = Default::default();
            metadata.fragment.push_draw_command(Marker);
            populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
            assert_eq!(
                tree.metadatas
                    .get(&outside)
                    .expect("test fixture entry exists")
                    .event_clip_rect(),
                Some(PxRect::new(Px::ZERO, Px::ZERO, Px(200), Px(200))),
                "the placed traversal target is outside its ancestor's clip"
            );
            tree.focus_owner.sync_from_component_tree(root, &tree.tree);
            tree.focus_owner
                .sync_layout_from_component_tree(&tree.tree, &tree.metadatas);
            if position.is_none() {
                assert_eq!(
                    tree.focus_owner.active_component_node_id(),
                    None,
                    "hiding the active subtree releases focus, including capture"
                );
            }
            tree.focus_owner.clear_focus_global(true);
            tree.focus_owner.request_focus(leaf_focus.id);
            tree.focus_owner.commit_pending();
            assert_eq!(
                tree.focus_owner.active_component_node_id(),
                position.map(|_| leaf),
                "unplaced descendants reject direct focus requests"
            );
            tree.focus_owner.clear_focus_global(true);
            assert!(tree.focus_owner.move_focus(FocusDirection::Next));
            assert_eq!(
                tree.focus_owner.active_component_node_id(),
                Some(if position.is_some() { leaf } else { outside }),
                "forward traversal skips the unplaced subtree"
            );
            if position.is_some() {
                assert!(tree.focus_owner.move_focus(FocusDirection::Next));
            }
            assert_eq!(
                tree.focus_owner.move_focus(FocusDirection::Previous),
                position.is_some(),
                "reverse traversal also skips the unplaced subtree"
            );
            assert_eq!(
                tree.focus_owner.active_component_node_id(),
                Some(if position.is_some() { leaf } else { outside })
            );
            if position.is_some() {
                tree.focus_owner.capture_focus(leaf_focus.id);
            }
            let graph = build_render_graph(
                root,
                &tree.tree,
                &mut tree.metadatas,
                PxSize::new(Px(200), Px(200)),
            );
            let expected =
                position.map(|position| PxPosition::new(Px(position + 4), Px(position + 5)));
            assert_eq!(
                tree.metadatas
                    .get(&leaf)
                    .expect("test fixture entry exists")
                    .abs_position,
                expected
            );
            assert_eq!(
                tree.metadatas
                    .get(&leaf)
                    .expect("test fixture entry exists")
                    .base_abs_position,
                expected
            );
            assert_eq!(
                resolve_node_input_context(&tree.tree, &tree.metadatas, leaf).is_some(),
                expected.is_some()
            );
            let marker_ops: Vec<_> = graph
                .ops()
                .iter()
                .filter(|op| op.type_id == std::any::TypeId::of::<Marker>())
                .collect();
            assert_eq!(marker_ops.len(), usize::from(expected.is_some()));
            let accessibility = crate::accessibility::build_tree_update(
                &tree.tree,
                &tree.metadatas,
                root,
                None,
                Some(leaf),
            )
            .expect("accessibility tree");
            assert_eq!(
                accessibility
                    .nodes
                    .iter()
                    .any(|(_, node)| node.label() == Some("Panel action")),
                expected.is_some()
            );
            assert_eq!(
                accessibility
                    .nodes
                    .iter()
                    .find(|(id, _)| *id == accessibility.focus)
                    .and_then(|(_, node)| node.label()),
                expected.map(|_| "Panel action")
            );
            if let Some(expected) = expected {
                assert_eq!(marker_ops[0].geometry.window_origin(), expected);
            } else {
                tree.metadatas.geometry_changed.clear();
                tree.metadatas.mark_geometry_dirty(root);
                tree.metadatas.entry_or_default(root).rel_position =
                    Some(PxPosition::from_f32_xy(0.25, 0.5));
                populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
                assert!(
                    !tree.metadatas.geometry_changed.contains(&leaf),
                    "moving an ancestor must not invalidate an already hidden subtree"
                );
                assert!(
                    tree.metadatas
                        .get(&leaf)
                        .expect("test fixture entry exists")
                        .abs_position
                        .is_none()
                );
                tree.metadatas.entry_or_default(root).rel_position = None;
                tree.metadatas.mark_geometry_dirty(root);
            }
        }
    }

    #[test]
    fn pointer_samples_route_at_their_own_positions_and_complete_passes_in_order() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::cursor::{GestureState, MOUSE_POINTER_ID, PressKeyEventType};

        let log = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let origin = Instant::now();
        for index in 0..2 {
            let mut target = node("target", index + 2, index + 2);
            for pass in [
                PointerEventPass::Initial,
                PointerEventPass::Main,
                PointerEventPass::Final,
            ] {
                let log = Arc::clone(&log);
                let handler: Box<PointerInputHandlerFn> = Box::new(move |input| {
                    for change in input.pointer_changes.iter() {
                        log.lock().expect("test lock is not poisoned").push((
                            index,
                            pass,
                            change.timestamp.duration_since(origin).as_nanos(),
                            input.cursor_position_rel,
                        ));
                    }
                });
                match pass {
                    PointerEventPass::Initial => target
                        .interaction_mut()
                        .pointer_preview_handlers
                        .push(handler),
                    PointerEventPass::Main => {
                        target.interaction_mut().pointer_handlers.push(handler)
                    }
                    PointerEventPass::Final => target
                        .interaction_mut()
                        .pointer_final_handlers
                        .push(handler),
                }
            }
            let id = tree.add_node(target);
            let metadata = tree
                .metadatas
                .get_mut(&id)
                .expect("test fixture entry exists");
            let position = PxPosition::new(Px(index as i32 * 200), Px::ZERO);
            metadata.base_abs_position = Some(position);
            metadata.abs_position = Some(position);
            metadata.computed_data = Some(ComputedData {
                width: Px(100),
                height: Px(100),
            });
            tree.pop_node();
        }
        tree.pop_node();
        let metadata = tree
            .metadatas
            .get_mut(&root)
            .expect("test fixture entry exists");
        metadata.base_abs_position = Some(PxPosition::ZERO);
        metadata.abs_position = Some(PxPosition::ZERO);
        metadata.computed_data = Some(ComputedData {
            width: Px(400),
            height: Px(100),
        });
        let left = PxPosition::new(Px(20), Px(20));
        let right = PxPosition::new(Px(220), Px(20));
        let outside = PxPosition::new(Px(500), Px(20));
        let mut events: Vec<_> = [
            (
                CursorEventContent::Pressed(PressKeyEventType::Left),
                Some(left),
            ),
            (
                CursorEventContent::Released(PressKeyEventType::Left),
                Some(left),
            ),
            (CursorEventContent::Moved(outside), Some(outside)),
            (
                CursorEventContent::Pressed(PressKeyEventType::Left),
                Some(right),
            ),
            (
                CursorEventContent::Released(PressKeyEventType::Left),
                Some(right),
            ),
            (CursorEventContent::Moved(outside), Some(outside)),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (content, position))| {
            PointerChange::new(
                origin + std::time::Duration::from_nanos(index as u64),
                MOUSE_POINTER_ID,
                content,
                GestureState::TapCandidate,
            )
            .with_position(position)
        })
        .collect();
        tree.dispatch_pointer_input(
            root,
            &mut events,
            &mut Some(outside),
            winit::keyboard::ModifiersState::empty(),
        );
        let expected: Vec<_> = [(0, 0), (0, 1), (1, 3), (1, 4)]
            .into_iter()
            .flat_map(|(index, sample)| {
                [
                    PointerEventPass::Initial,
                    PointerEventPass::Main,
                    PointerEventPass::Final,
                ]
                .map(|pass| (index, pass, sample, Some(left)))
            })
            .collect();
        assert_eq!(*log.lock().expect("test lock is not poisoned"), expected);
        assert!(tree.active_pointer_paths.is_empty());
        log.lock().expect("test lock is not poisoned").clear();
        let mut captured: Vec<_> = [
            (
                CursorEventContent::Pressed(PressKeyEventType::Left),
                Some(left),
            ),
            (CursorEventContent::Moved(outside), Some(outside)),
            (CursorEventContent::Released(PressKeyEventType::Left), None),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (content, position))| {
            PointerChange::new(
                origin + std::time::Duration::from_nanos(index as u64),
                MOUSE_POINTER_ID,
                content,
                GestureState::TapCandidate,
            )
            .with_position(position)
        })
        .collect();
        tree.dispatch_pointer_input(
            root,
            &mut captured,
            &mut Some(right),
            winit::keyboard::ModifiersState::empty(),
        );
        let expected: Vec<_> = [Some(left), Some(outside), None]
            .into_iter()
            .enumerate()
            .flat_map(|(sample, position)| {
                [
                    PointerEventPass::Initial,
                    PointerEventPass::Main,
                    PointerEventPass::Final,
                ]
                .map(|pass| (0, pass, sample as u128, position))
            })
            .collect();
        assert_eq!(
            *log.lock().expect("test lock is not poisoned"),
            expected,
            "capture delivers outside movement and an unavailable-position release to the original target"
        );
        assert!(tree.active_pointer_paths.is_empty());

        let mut press = [PointerChange::new(
            origin,
            MOUSE_POINTER_ID,
            CursorEventContent::Pressed(PressKeyEventType::Left),
            GestureState::TapCandidate,
        )
        .with_position(Some(left))];
        tree.dispatch_pointer_input(
            root,
            &mut press,
            &mut Some(left),
            winit::keyboard::ModifiersState::empty(),
        );
        let target = tree
            .find_node_id_by_instance_key(2)
            .expect("test fixture entry exists");
        tree.metadatas
            .get_mut(&target)
            .expect("test fixture entry exists")
            .event_clip_bounds = Some(crate::FloatRect::ZERO);
        tree.metadatas.geometry_changed.insert(target);
        log.lock().expect("test lock is not poisoned").clear();
        let mut release = [PointerChange::new(
            origin + std::time::Duration::from_nanos(1),
            MOUSE_POINTER_ID,
            CursorEventContent::Released(PressKeyEventType::Left),
            GestureState::TapCandidate,
        )
        .with_position(Some(left))];
        tree.dispatch_pointer_input(
            root,
            &mut release,
            &mut Some(left),
            winit::keyboard::ModifiersState::empty(),
        );
        assert_eq!(
            *log.lock().expect("test lock is not poisoned"),
            [
                PointerEventPass::Initial,
                PointerEventPass::Main,
                PointerEventPass::Final
            ]
            .map(|pass| (0, pass, 1, Some(left))),
            "a captured target scrolled outside its clip must still receive release"
        );
        assert!(tree.active_pointer_paths.is_empty());
    }

    #[test]
    fn recomposition_preserves_pointer_capture_but_runtime_reset_discards_it() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut tree = ComponentTree::new();
        tree.active_pointer_paths.insert(7, vec![1, 2]);
        tree.active_pointer_positions
            .insert(7, Some(PxPosition::ZERO));
        tree.clear();
        assert_eq!(tree.active_pointer_paths.get(&7), Some(&vec![1, 2]));
        assert_eq!(
            tree.active_pointer_positions.get(&7),
            Some(&Some(PxPosition::ZERO))
        );
        tree.reset();
        assert!(tree.active_pointer_paths.is_empty());
        assert!(tree.active_pointer_positions.is_empty());
    }

    fn focus_targets(attach: bool) -> (ComponentTree, Vec<(NodeId, FocusHandleId)>) {
        use crate::focus::{FocusNode, FocusRegistration};

        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let mut targets = Vec::new();
        for index in 0..2 {
            let registration = FocusRegistration::target(FocusNode::new());
            let mut target = node("target", index + 2, index + 2);
            target.interaction_mut().focus_registration = Some(registration);
            let node_id = tree.add_node(target);
            targets.push((node_id, registration.id));
            tree.pop_node();
        }
        tree.pop_node();
        if attach {
            tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        }
        (tree, targets)
    }

    #[test]
    fn repeated_focus_request_does_not_replay_after_action_restores_another_target() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let (mut tree, targets) = focus_targets(true);
        let [(action, action_handle), (anchor, anchor_handle)] = targets.as_slice() else {
            unreachable!();
        };
        tree.focus_owner.request_focus(*action_handle);
        assert_eq!(tree.focus_owner.active_component_node_id(), Some(*action));
        tree.focus_owner.request_focus(*action_handle);
        tree.focus_owner.request_focus(*anchor_handle);
        tree.focus_owner.commit_pending();
        assert_eq!(tree.focus_owner.active_component_node_id(), Some(*anchor));
        tree.focus_owner.commit_pending();
        assert_eq!(tree.focus_owner.active_component_node_id(), Some(*anchor));
    }

    #[test]
    fn clearing_an_unfocused_attached_target_does_not_clear_its_future_focus() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let (mut tree, targets) = focus_targets(true);
        tree.focus_owner.request_focus(targets[1].1);
        tree.focus_owner.clear_focus(targets[0].1);
        tree.focus_owner.request_focus(targets[0].1);
        tree.focus_owner.commit_pending();
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(targets[0].0)
        );
    }

    #[test]
    fn rejected_capture_does_not_capture_a_later_focus_request() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let (mut tree, targets) = focus_targets(true);
        tree.focus_owner.request_focus(targets[1].1);
        tree.focus_owner.capture_focus(targets[0].1);
        tree.focus_owner.request_focus(targets[0].1);
        tree.focus_owner.commit_pending();
        tree.focus_owner.request_focus(targets[1].1);
        tree.focus_owner.commit_pending();
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(targets[1].0)
        );
    }

    #[test]
    fn redundant_free_does_not_release_a_later_capture() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let (mut tree, targets) = focus_targets(true);
        tree.focus_owner.request_focus(targets[0].1);
        tree.focus_owner.free_focus(targets[0].1);
        tree.focus_owner.capture_focus(targets[0].1);
        tree.focus_owner.commit_pending();
        tree.focus_owner.request_focus(targets[1].1);
        tree.focus_owner.commit_pending();
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(targets[0].0)
        );
    }

    #[test]
    fn requests_before_attachment_are_consumed_once_the_target_is_attached() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let (mut tree, targets) = focus_targets(false);
        tree.focus_owner.request_focus(targets[0].1);
        tree.focus_owner.request_focus(targets[0].1);
        let root = tree
            .tree
            .get(targets[0].0)
            .expect("test fixture entry exists")
            .parent()
            .expect("test fixture provides parent");
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner.commit_pending();
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(targets[0].0)
        );
        tree.focus_owner.request_focus(targets[1].1);
        tree.focus_owner.commit_pending();
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(targets[1].0)
        );
    }

    #[test]
    fn deferred_request_rejected_after_attachment_does_not_activate_on_enable() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let (mut tree, targets) = focus_targets(false);
        tree.focus_owner.request_focus(targets[0].1);
        let root = tree
            .tree
            .get(targets[0].0)
            .expect("test fixture entry exists")
            .parent()
            .expect("test fixture provides parent");
        tree.tree
            .get_mut(targets[0].0)
            .expect("test fixture entry exists")
            .get_mut()
            .interaction_mut()
            .focus_registration
            .as_mut()
            .expect("test fixture value is present")
            .properties
            .can_focus = false;
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner.commit_pending();
        assert_eq!(tree.focus_owner.active_component_node_id(), None);
        tree.tree
            .get_mut(targets[0].0)
            .expect("test fixture entry exists")
            .get_mut()
            .interaction_mut()
            .focus_registration
            .as_mut()
            .expect("test fixture value is present")
            .properties
            .can_focus = true;
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner.commit_pending();
        assert_eq!(tree.focus_owner.active_component_node_id(), None);
    }

    #[test]
    fn queued_navigation_routes_activation_to_the_new_focus_chain() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{FocusNode, FocusRegistration};

        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let mut trigger = node("trigger", 2, 2);
        trigger.interaction_mut().focus_registration =
            Some(FocusRegistration::target(FocusNode::new()));
        let trigger = tree.add_node(trigger);
        tree.pop_node();
        let popup = tree.add_node(node("popup", 3, 3));
        let mut action = node("action", 4, 4);
        action.interaction_mut().focus_registration =
            Some(FocusRegistration::target(FocusNode::new()));
        let action = tree.add_node(action);
        tree.pop_node();
        tree.pop_node();
        tree.pop_node();
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        assert!(tree.focus_owner.move_focus(FocusDirection::Next));
        let mut events = VecDeque::from(["Tab", "Enter", "Shift+Tab", "Enter"]);
        let mut activations = Vec::new();
        let retry = drain_pending_focused_input(&mut events, |event| {
            match event {
                "Tab" => assert!(tree.focus_owner.move_focus(FocusDirection::Next)),
                "Shift+Tab" => assert!(tree.focus_owner.move_focus(FocusDirection::Previous)),
                "Enter" => activations.push(collect_focus_chain_node_ids(
                    root,
                    &tree.tree,
                    &tree.focus_owner,
                )),
                _ => unreachable!(),
            }
            tree.focus_owner.commit_pending();
            (None, false)
        });
        assert_eq!(retry, None);
        assert!(events.is_empty());
        assert_eq!(
            activations,
            [vec![root, popup, action], vec![root, trigger]]
        );
    }

    #[test]
    fn native_focus_slot_joins_tab_order_only_when_the_host_reports_it_focusable() {
        use crate::focus::{FocusNode, FocusRegistration};

        let session = crate::RuntimeSession::new();
        let _session = session.enter();
        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let platform_id = crate::PlatformViewId::new();
        let [before, native, after] = std::array::from_fn(|index| {
            let mut item = node("target", index as u64 + 2, index as u64 + 2);
            let mut target = FocusRegistration::target(FocusNode::new());
            target.platform_view = (index == 1).then_some(platform_id);
            item.interaction_mut().focus_registration = Some(target);
            let id = tree.add_node(item);
            tree.pop_node();
            id
        });
        tree.pop_node();
        let owner = &mut tree.focus_owner;
        owner.sync_from_component_tree(root, &tree.tree);
        assert!(owner.move_focus(FocusDirection::Next));
        assert_eq!(owner.active_component_node_id(), Some(before));
        assert!(owner.move_focus(FocusDirection::Next));
        assert_eq!(owner.active_component_node_id(), Some(after));

        let id = platform_id.as_raw();
        owner.sync_native_focus(&[id], 0, 0);
        assert!(owner.move_focus(FocusDirection::Previous));
        assert_eq!(owner.native_focus_target(), Some((id, true)));
        assert!(owner.move_focus(FocusDirection::Previous));
        owner.sync_native_focus(&[id], 0, id);
        assert_eq!(owner.active_component_node_id(), Some(before));

        owner.sync_native_focus(&[id], id, 0);
        assert_eq!(owner.active_component_node_id(), Some(native));
        owner.sync_native_focus(&[], 0, id);
        assert_eq!(owner.active_component_node_id(), None);
    }

    #[test]
    fn skipped_focus_targets_anchor_navigation_without_becoming_destinations() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{FocusNode, FocusRegistration, FocusScopeNode};

        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let scope = FocusRegistration::scope(FocusScopeNode::new());
        let mut container = node("scope", 2, 2);
        container.interaction_mut().focus_registration = Some(scope);
        tree.add_node(container);
        let mut targets = Vec::new();
        for index in 0..3 {
            let mut registration = FocusRegistration::target(FocusNode::new());
            registration.properties.skip_traversal = index == 1;
            let mut target = node("target", index + 3, index + 3);
            target.interaction_mut().focus_registration = Some(registration);
            targets.push((tree.add_node(target), registration.id));
            tree.pop_node();
        }
        tree.pop_node();
        tree.pop_node();
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        for scoped in [false, true] {
            for (direction, expected) in [(FocusDirection::Next, 2), (FocusDirection::Previous, 0)]
            {
                tree.focus_owner.request_focus(targets[1].1);
                assert_eq!(
                    tree.focus_owner.active_component_node_id(),
                    Some(targets[1].0)
                );
                assert!(if scoped {
                    tree.focus_owner
                        .move_focus_in_scope(scope.id, direction, true)
                } else {
                    tree.focus_owner.move_focus(direction)
                });
                assert_eq!(
                    tree.focus_owner.active_component_node_id(),
                    Some(targets[expected].0)
                );
            }
        }
        tree.focus_owner.request_focus(targets[0].1);
        assert!(tree.focus_owner.move_focus(FocusDirection::Next));
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(targets[2].0)
        );
        for index in [0, 2] {
            tree.tree[targets[index].0]
                .get_mut()
                .interaction_mut()
                .focus_registration
                .as_mut()
                .expect("test fixture value is present")
                .properties
                .can_focus = false;
        }
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner.request_focus(targets[1].1);
        for direction in [FocusDirection::Next, FocusDirection::Previous] {
            assert!(
                !tree
                    .focus_owner
                    .move_focus_in_scope(scope.id, direction, true)
            );
        }
    }

    #[test]
    fn removing_unscoped_focus_does_not_activate_an_unrelated_control() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let (mut tree, targets) = focus_targets(true);
        tree.focus_owner.request_focus(targets[0].1);
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(targets[0].0)
        );
        tree.focus_owner
            .remove_handles(&[targets[0].1].into_iter().collect(), &HashSet::default());
        assert_eq!(tree.focus_owner.active_component_node_id(), None);
    }

    #[test]
    fn removing_focused_handles_restores_to_a_surviving_scope_target() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{FocusNode, FocusRegistration, FocusRequester, FocusScopeNode};

        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let scope = FocusRegistration::scope(FocusScopeNode::new());
        let fallback = FocusRequester::new();
        let mut container = node("scope", 2, 2);
        container.interaction_mut().focus_registration = Some(scope);
        container.interaction_mut().focus_restorer_fallback = Some(fallback);
        tree.add_node(container);
        let removed = FocusRegistration::target(FocusNode::new());
        let mut target = node("removed", 3, 3);
        target.interaction_mut().focus_registration = Some(removed);
        let removed_node = tree.add_node(target);
        tree.pop_node();
        let mut target = node("survivor", 4, 4);
        target.interaction_mut().focus_registration =
            Some(FocusRegistration::target(FocusNode::new()));
        target.interaction_mut().focus_requester_bindings = vec![fallback];
        let survivor = tree.add_node(target);
        tree.pop_node();
        tree.pop_node();
        tree.pop_node();
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner.request_focus(removed.id);
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(removed_node)
        );
        tree.focus_owner
            .remove_handles(&[removed.id].into_iter().collect(), &HashSet::default());
        assert_eq!(tree.focus_owner.active_component_node_id(), Some(survivor));
    }

    #[test]
    fn detached_focus_scopes_retain_their_target_through_layout_until_reattached() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{FocusNode, FocusRegistration, FocusScopeNode};

        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let mut container = node_with_role("scope", NodeRole::Group, 2, 2);
        container.interaction_mut().focus_registration =
            Some(FocusRegistration::scope(FocusScopeNode::new()));
        let scope = tree.add_node(container);
        let registration = FocusRegistration::target(FocusNode::new());
        let mut target = node("target", 3, 3);
        target.interaction_mut().focus_registration = Some(registration);
        let target = tree.add_node(target);
        for _ in 0..3 {
            tree.pop_node();
        }
        for id in [root, target] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(20),
                height: Px(20),
            });
            metadata.rel_position = Some(PxPosition::ZERO);
        }
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner
            .sync_layout_from_component_tree(&tree.tree, &tree.metadatas);
        tree.focus_owner.request_focus(registration.id);
        assert_eq!(tree.focus_owner.active_component_node_id(), Some(target));

        scope.detach(&mut tree.tree);
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner
            .sync_layout_from_component_tree(&tree.tree, &tree.metadatas);
        assert_eq!(tree.focus_owner.active_component_node_id(), None);
        root.append(scope, &mut tree.tree);
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner
            .sync_layout_from_component_tree(&tree.tree, &tree.metadatas);
        assert_eq!(tree.focus_owner.active_component_node_id(), Some(target));
    }

    #[test]
    fn redundant_scope_restore_does_not_pull_focus_back_from_another_scope() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{FocusNode, FocusRegistration, FocusScopeNode};

        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        let scope = FocusRegistration::scope(FocusScopeNode::new());
        let mut container = node("scope", 2, 2);
        container.interaction_mut().focus_registration = Some(scope);
        tree.add_node(container);
        let inside = FocusRegistration::target(FocusNode::new());
        let mut target = node("inside", 3, 3);
        target.interaction_mut().focus_registration = Some(inside);
        tree.add_node(target);
        tree.pop_node();
        tree.pop_node();
        let outside = FocusRegistration::target(FocusNode::new());
        let mut target = node("outside", 4, 4);
        target.interaction_mut().focus_registration = Some(outside);
        let outside_node = tree.add_node(target);
        tree.pop_node();
        tree.pop_node();
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        tree.focus_owner.request_focus(inside.id);
        tree.focus_owner.restore_focus(scope.id);
        tree.focus_owner.request_focus(outside.id);
        tree.focus_owner.commit_pending();
        assert_eq!(
            tree.focus_owner.active_component_node_id(),
            Some(outside_node)
        );
    }

    #[test]
    fn focus_retry_keeps_later_keys_before_newly_received_input() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut events = VecDeque::from(["Tab into lazy content", "Enter", "Shift+Tab"]);
        let mut dispatched = Vec::new();
        let retry = drain_pending_focused_input(&mut events, |event| {
            dispatched.push(event);
            (Some(FocusDirection::Next), false)
        });
        assert_eq!(retry, Some(FocusDirection::Next));
        assert_eq!(dispatched, ["Tab into lazy content"]);
        events.push_back("new input");
        assert_eq!(
            drain_pending_focused_input(&mut events, |event| {
                dispatched.push(event);
                (None, false)
            }),
            None
        );
        assert_eq!(
            dispatched,
            ["Tab into lazy content", "Enter", "Shift+Tab", "new input"]
        );
        assert!(events.is_empty());
    }

    #[test]
    fn keyboard_barrier_preserves_order_until_a_subsequent_layout_finishes() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{self, bind_focus_owner};

        let mut owner = FocusOwner::new();
        let mut events = VecDeque::from(["close popup", "Enter", "Tab"]);
        let mut delivered = Vec::new();
        assert_eq!(
            drain_pending_focused_input(&mut events, |event| {
                delivered.push(event);
                {
                    let _binding = bind_focus_owner(&mut owner);
                    focus::defer_keyboard_until_layout();
                }
                (None, owner.keyboard_is_deferred())
            }),
            None
        );
        assert_eq!(delivered, ["close popup"]);
        assert_eq!(events, ["Enter", "Tab"]);
        owner.finish_layout();
        assert!(
            owner.keyboard_is_deferred(),
            "the old layout cannot release the barrier"
        );
        owner.begin_layout();
        assert!(
            owner.keyboard_is_deferred(),
            "focus callbacks still have to finish"
        );
        {
            let _binding = bind_focus_owner(&mut owner);
            focus::defer_keyboard_until_layout();
        }
        owner.finish_layout();
        assert!(
            owner.keyboard_is_deferred(),
            "a new transition survives the old layout callback"
        );
        owner.begin_layout();
        owner.finish_layout();
        assert!(!owner.keyboard_is_deferred());
        events.push_back("new input");
        drain_pending_focused_input(&mut events, |event| {
            delivered.push(event);
            (None, owner.keyboard_is_deferred())
        });
        assert_eq!(delivered, ["close popup", "Enter", "Tab", "new input"]);
        assert!(events.is_empty());
    }

    #[test]
    fn recomposition_retains_deferred_input_but_runtime_reset_discards_it() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{self, bind_focus_owner};

        let mut tree = ComponentTree::new();
        {
            let _binding = bind_focus_owner(&mut tree.focus_owner);
            focus::defer_keyboard_until_layout();
            assert!(focus::request_move_focus(FocusDirection::Previous));
            assert!(focus::request_move_focus(FocusDirection::Next));
        }
        assert_eq!(
            tree.focus_owner.take_pending_navigation(),
            Some(FocusDirection::Next)
        );
        tree.focus_owner
            .retain_navigation_retry(Some(FocusDirection::Next));
        let mut ime = crate::ime_state::ImeState::default();
        ime.push_event_for(None, winit::event::Ime::Commit("pending text".into()));
        tree.queue_focused_input(Vec::new(), ime.take_events());
        clipboard::request_clipboard_action(
            crate::clipboard::ClipboardAction::Paste("pending paste".into()),
            |_| panic!("reset clipboard request must not execute"),
        );
        tree.pending_focused_input.extend(
            clipboard::take_requests()
                .into_iter()
                .map(QueuedFocusedInput::Clipboard),
        );
        tree.clear();
        assert_eq!(tree.pending_focused_input.len(), 2);
        assert!(tree.focus_owner.has_pending_navigation());
        assert!(tree.focus_owner.keyboard_is_deferred());
        assert!(matches!(
            tree.pending_focused_input.front(),
            Some(QueuedFocusedInput::Ime(QueuedInput { event: (None, winit::event::Ime::Commit(text)), .. })) if text == "pending text"
        ));
        tree.focus_owner.set_owner_focused(false);
        assert!(!tree.focus_owner.has_pending_navigation());
        {
            let _binding = bind_focus_owner(&mut tree.focus_owner);
            assert!(!focus::is_window_focused());
            assert!(!focus::request_move_focus(FocusDirection::Previous));
        }
        tree.focus_owner.set_owner_focused(true);
        {
            let _binding = bind_focus_owner(&mut tree.focus_owner);
            assert!(focus::request_move_focus(FocusDirection::Previous));
        }
        tree.reset();
        assert!(!tree.focus_owner.has_pending_navigation());
        assert!(!tree.focus_owner.keyboard_is_deferred());
        assert!(tree.pending_focused_input.is_empty());
    }

    #[test]
    fn ime_commit_is_delivered_once_to_its_focused_client() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        use crate::focus::{FocusNode, FocusRegistration};

        let delivered = Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut tree = ComponentTree::new();
        let root = tree.add_node(node("root", 1, 1));
        for index in 0..2 {
            let mut input = node("input", index + 2, index + 2);
            input.interaction_mut().focus_registration =
                Some(FocusRegistration::target(FocusNode::new()));
            let keys = Arc::clone(&delivered);
            input
                .interaction_mut()
                .keyboard_handlers
                .push(Box::new(move |input| {
                    for _ in input.keyboard_events.drain(..) {
                        keys.lock()
                            .expect("test lock is not poisoned")
                            .push((index, "key".into()));
                    }
                }));
            let delivered = Arc::clone(&delivered);
            input
                .interaction_mut()
                .ime_handlers
                .push(Box::new(move |input| {
                    for event in input.ime_events.drain(..) {
                        if let winit::event::Ime::Commit(text) = event {
                            delivered
                                .lock()
                                .expect("test lock is not poisoned")
                                .push((index, text));
                        }
                    }
                }));
            tree.add_node(input);
            if index == 1 {
                let mut content = node("content", 10, 10);
                content
                    .interaction_mut()
                    .pointer_handlers
                    .push(Box::new(|mut input| {
                        input
                            .ime_session()
                            .show(ImeRequest::new(PxSize::new(Px(1), Px(1))));
                    }));
                tree.add_node(content);
                tree.pop_node();
            }
            tree.pop_node();
        }
        tree.pop_node();
        for id in root.descendants(&tree.tree) {
            let metadata = tree
                .metadatas
                .get_mut(&id)
                .expect("test fixture entry exists");
            metadata.base_abs_position = Some(PxPosition::ZERO);
            metadata.abs_position = Some(PxPosition::ZERO);
            metadata.computed_data = Some(ComputedData {
                width: Px(100),
                height: Px(40),
            });
        }
        tree.focus_owner.sync_from_component_tree(root, &tree.tree);
        assert!(tree.focus_owner.move_focus(FocusDirection::Next));
        let stale_client = tree.focus_owner.active_handle_id();
        assert!(tree.focus_owner.move_focus(FocusDirection::Next));
        let requests = tree.dispatch_pointer_input(
            root,
            &mut [],
            &mut Some(PxPosition::new(Px(5), Px(5))),
            winit::keyboard::ModifiersState::empty(),
        );
        let request = requests
            .ime_request
            .expect("test fixture provides ime_request");
        assert_eq!(request.client_id, tree.focus_owner.active_handle_id());
        assert!(request.show_keyboard);
        let mut events = vec![
            (stale_client, winit::event::Ime::Commit("stale text".into())),
            (
                tree.focus_owner.active_handle_id(),
                winit::event::Ime::Commit("composed text".into()),
            ),
        ];
        let mut requests = WindowRequests::default();
        tree.dispatch_ime_input(root, &mut events, &mut requests);
        tree.dispatch_ime_input(root, &mut events, &mut requests);
        assert_eq!(
            *delivered.lock().expect("test lock is not poisoned"),
            [(1, "composed text".into())]
        );
        let mut ime = crate::ime_state::ImeState::default();
        let mut keyboard = crate::keyboard_state::KeyboardState::default();
        ime.push_event_for(None, winit::event::Ime::Commit("before".into()));
        keyboard.push_event(crate::KeyboardEvent::named(
            winit::keyboard::NamedKey::Backspace,
            winit::event::ElementState::Pressed,
        ));
        ime.push_event_for(None, winit::event::Ime::Commit("after".into()));
        tree.flush_focused_input(
            &mut crate::cursor::CursorState::default(),
            winit::keyboard::ModifiersState::empty(),
            keyboard.take_events(),
            ime.take_events(),
        );
        assert_eq!(
            &delivered.lock().expect("test lock is not poisoned")[1..],
            [(1, "before".into()), (1, "key".into()), (1, "after".into())]
        );
        let inputs: Vec<_> = root.children(&tree.tree).collect();
        tree.tree
            .get_mut(inputs[0])
            .expect("test fixture entry exists")
            .get_mut()
            .interaction_mut()
            .ime_handlers = vec![Box::new(|mut input| {
            assert!(crate::focus::move_focus(FocusDirection::Next));
            input
                .ime_session()
                .update(ImeRequest::new(PxSize::new(Px(1), Px(1))));
            input.block_ime();
        })];
        tree.tree
            .get_mut(inputs[1])
            .expect("test fixture entry exists")
            .get_mut()
            .interaction_mut()
            .ime_handlers
            .push(Box::new(|mut input| {
                input
                    .ime_session()
                    .update(ImeRequest::new(PxSize::new(Px(1), Px(1))));
            }));
        assert!(tree.focus_owner.move_focus(FocusDirection::Previous));
        events.push((
            tree.focus_owner.active_handle_id(),
            winit::event::Ime::Commit("switch".into()),
        ));
        tree.dispatch_ime_input(root, &mut events, &mut requests);
        assert!(requests.ime_request.is_none());
        events.push((
            tree.focus_owner.active_handle_id(),
            winit::event::Ime::Commit("next text".into()),
        ));
        tree.dispatch_ime_input(root, &mut events, &mut requests);
        assert_eq!(
            requests
                .ime_request
                .expect("test fixture provides ime_request")
                .client_id,
            tree.focus_owner.active_handle_id()
        );
        assert_eq!(
            delivered.lock().expect("test lock is not poisoned").last(),
            Some(&(1, "next text".into()))
        );
        requests = WindowRequests::default();
        tree.dispatch_ime_input(root, &mut events, &mut requests);
        assert_eq!(
            requests
                .ime_request
                .expect("test fixture provides ime_request")
                .client_id,
            tree.focus_owner.active_handle_id()
        );
        for (source, expected) in [
            (stale_client, winit::event::ImeChangeCause::Other),
            (
                tree.focus_owner.active_handle_id(),
                winit::event::ImeChangeCause::InputMethod,
            ),
        ] {
            let mut ime = crate::ime_state::ImeState::default();
            ime.push_event_for(source, winit::event::Ime::Commit("source".into()));
            let requests = tree.flush_focused_input(
                &mut crate::cursor::CursorState::default(),
                winit::keyboard::ModifiersState::empty(),
                Vec::new(),
                ime.take_events(),
            );
            assert_eq!(
                requests
                    .ime_request
                    .expect("test fixture provides ime_request")
                    .change_cause,
                expected
            );
        }
        tree.tree
            .get_mut(inputs[0])
            .expect("test fixture entry exists")
            .get_mut()
            .interaction_mut()
            .ime_handlers = vec![Box::new(|mut input| {
            input
                .ime_session()
                .update(ImeRequest::new(PxSize::new(Px(1), Px(1))));
        })];
        tree.tree
            .get_mut(root)
            .expect("test fixture entry exists")
            .get_mut()
            .interaction_mut()
            .ime_preview_handlers = vec![Box::new(|_| {
            assert!(crate::focus::move_focus(FocusDirection::Next));
        })];
        assert!(tree.focus_owner.move_focus(FocusDirection::Previous));
        requests = WindowRequests::default();
        tree.dispatch_ime_input(root, &mut events, &mut requests);
        assert!(requests.ime_request.is_none());
    }

    fn built_tree() -> ComponentTree {
        let mut tree = ComponentTree::new();
        tree.begin_build_root();
        tree
    }

    fn begin(tree: &mut ComponentTree, key: u64) {
        let (id, _) = tree.locate_call(key, |_, _| SnapshotUpdate::Keep);
        tree.begin_call(id, key, key, "node");
    }

    fn retain(tree: &mut ComponentTree, key: u64) -> bool {
        let (id, _) = tree.locate_call(key, |_, _| SnapshotUpdate::Keep);
        tree.attach_retained_call(id.expect("retained call is live"), key)
    }

    fn host(tree: &ComponentTree, key: u64) -> NodeId {
        let id = tree.calls.id(key).expect("call is live");
        tree.calls.host(id).expect("call has a host")
    }

    fn emit(tree: &mut ComponentTree, key: u64, role: NodeRole) -> NodeId {
        begin(tree, key);
        let (id, previous) = tree.rebuild_node(NodeInput {
            fn_name: "node",
            role,
            instance_logic_id: key,
            instance_key: key,
            policy: &crate::layout::Stack,
        });
        tree.emit_call_node(id, previous);
        id
    }

    fn end_call(tree: &mut ComponentTree, key: u64) {
        let _ = key;
        if tree.finish_call().is_some() {
            tree.pop_node();
        }
    }

    fn leaf(tree: &mut ComponentTree, key: u64) -> NodeId {
        let id = emit(tree, key, NodeRole::Layout);
        end_call(tree, key);
        id
    }

    fn replay(
        tree: &mut ComponentTree,
        key: u64,
        build: impl FnOnce(&mut ComponentTree),
    ) -> ReplayReplaceResult {
        let context = tree.begin_replace_call(tree.call_id(key).expect("replayed call is live"));
        build(tree);
        let mut result = ReplayReplaceResult::default();
        tree.finish_replace_subtree(context, &mut result);
        tree.finish_replay_round();
        result
    }

    #[test]
    fn replaying_a_call_replaces_its_output_before_the_following_sibling() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut tree = built_tree();
        begin(&mut tree, 2);
        let reused = emit(&mut tree, 3, NodeRole::Layout);
        leaf(&mut tree, 30);
        end_call(&mut tree, 3);
        leaf(&mut tree, 4);
        end_call(&mut tree, 2);
        let following = leaf(&mut tree, 5);
        tree.pop_node();
        let root = host(&tree, 2);

        let result = replay(&mut tree, 2, |tree| {
            begin(tree, 2);
            assert_eq!(emit(tree, 3, NodeRole::Layout), reused);
            end_call(tree, 3);
            leaf(tree, 7);
            end_call(tree, 2);
        });

        let added = tree
            .find_node_id_by_instance_key(7)
            .expect("test fixture entry exists");
        assert_eq!(
            root.children(tree.tree()).collect::<Vec<_>>(),
            vec![reused, added, following]
        );
        assert_eq!(
            result.executed_keys().collect::<HashSet<_>>(),
            [2, 3, 7].into_iter().collect()
        );
        for removed in [4, 30] {
            assert!(result.removed_instance_keys.contains(&removed));
            assert!(result.removed_instance_logic_ids.contains(&removed));
            assert!(!tree.has_call(removed));
        }
        assert!(!result.removed_instance_keys.contains(&3));
    }

    #[test]
    fn adjacent_replay_roots_share_a_replacement_without_touching_the_next_sibling() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut tree = built_tree();
        begin(&mut tree, 2);
        let first = leaf(&mut tree, 3);
        let second = leaf(&mut tree, 4);
        end_call(&mut tree, 2);
        let following = leaf(&mut tree, 5);
        tree.pop_node();
        let host = host(&tree, 3);
        let roots = [(3, tree.call_id(3).unwrap()), (4, tree.call_id(4).unwrap())];
        assert_eq!(tree.group_replay_roots(roots.to_vec()), [roots.to_vec()]);
        assert_eq!(
            tree.group_replay_roots(vec![roots[0], (5, tree.call_id(5).unwrap())])
                .len(),
            2
        );

        let context = tree.begin_replace_batch(&roots);
        assert_eq!(emit(&mut tree, 3, NodeRole::Layout), first);
        end_call(&mut tree, 3);
        tree.select_replay_batch_call(roots[1].1);
        assert_eq!(emit(&mut tree, 4, NodeRole::Layout), second);
        end_call(&mut tree, 4);
        let mut result = ReplayReplaceResult::default();
        tree.finish_replace_subtree(context, &mut result);
        tree.finish_replay_round();

        assert_eq!(
            host.children(tree.tree()).collect::<Vec<_>>(),
            vec![first, second, following]
        );
        assert_eq!(
            result.executed_keys().collect::<HashSet<_>>(),
            [3, 4].into_iter().collect()
        );
        assert!(result.removed_instance_keys.is_empty());
        assert!(tree.has_call(5));
    }

    #[test]
    fn a_call_without_output_reinserts_content_at_its_composition_position() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut tree = built_tree();
        let before = leaf(&mut tree, 1);
        begin(&mut tree, 2);
        end_call(&mut tree, 2);
        let after = leaf(&mut tree, 3);
        tree.pop_node();
        let root = host(&tree, 2);

        replay(&mut tree, 2, |tree| {
            begin(tree, 2);
            let inserted = leaf(tree, 4);
            end_call(tree, 2);
            assert_eq!(
                root.children(tree.tree()).collect::<Vec<_>>(),
                vec![before, inserted, after]
            );
        });
    }

    #[test]
    fn retained_calls_keep_their_nodes_and_stay_out_of_removed_sets() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut tree = built_tree();
        begin(&mut tree, 2);
        let retained = emit(&mut tree, 3, NodeRole::Layout);
        let nested = leaf(&mut tree, 30);
        end_call(&mut tree, 3);
        end_call(&mut tree, 2);
        let following = leaf(&mut tree, 4);
        tree.pop_node();
        let root = host(&tree, 2);

        let result = replay(&mut tree, 2, |tree| {
            begin(tree, 2);
            assert!(retain(tree, 3));
            end_call(tree, 2);
        });

        assert_eq!(
            root.children(tree.tree()).collect::<Vec<_>>(),
            vec![retained, following]
        );
        assert_eq!(tree.find_node_id_by_instance_key(30), Some(nested));
        assert!(result.executed_keys().eq([2]));
        assert!(result.removed_instance_keys.is_empty());
        assert!(result.removed_instance_logic_ids.is_empty());
        assert!(tree.removed_frame_nodes.is_empty());
    }

    #[test]
    fn reordered_calls_inside_a_group_update_layout_adjacency() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let mut tree = built_tree();
        let outer = emit(&mut tree, 2, NodeRole::Layout);
        emit(&mut tree, 3, NodeRole::Group);
        let first = leaf(&mut tree, 4);
        let second = leaf(&mut tree, 5);
        end_call(&mut tree, 3);
        end_call(&mut tree, 2);
        tree.pop_node();
        assert_eq!(
            direct_layout_children(outer, tree.tree()).as_ref(),
            &[first, second]
        );

        replay(&mut tree, 3, |tree| {
            emit(tree, 3, NodeRole::Group);
            assert!(retain(tree, 5));
            assert!(retain(tree, 4));
            end_call(tree, 3);
        });

        assert_eq!(
            direct_layout_children(outer, tree.tree()).as_ref(),
            &[second, first]
        );
    }
}

#[cfg(all(test, feature = "testing"))]
#[path = "component_tree_behavior_tests.rs"]
mod component_tree_behavior_tests;
