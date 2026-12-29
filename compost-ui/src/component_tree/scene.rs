use std::sync::{Arc, OnceLock};

use imbl::OrdMap;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use crate::{
    NodeId, PxPosition, PxRect, PxSize,
    render::{ClipRegion, Command, DrawRegion},
    render_graph::{DrawGeometry, RenderFragment, RenderGraph, RenderGraphBuilder},
    time::Instant,
};

use super::{
    ComponentNodeMetaData, ComponentNodeMetaDatas, ComponentNodeTree, NodeRole, geometry_parent,
    node::stacked_children, node_map::DenseNodeMap, record_frame_stage,
};

#[derive(PartialEq)]
enum SceneClip {
    Shape(ClipRegion),
    Rect(PxRect),
    Local {
        region: Option<ClipRegion>,
        geometry: DrawGeometry,
    },
}

#[derive(Clone, Copy, PartialEq)]
struct RotatedTarget {
    basis: crate::LocalToWindow,
    max_dimension: i32,
}

impl RotatedTarget {
    fn geometry(self, bounds: PxRect) -> DrawGeometry {
        let source = self.basis.inverse_rect(bounds.into()).outward();
        let margin = crate::Px(1);
        let width = source.width + margin + margin;
        let height = source.height + margin + margin;
        let scale = (width.0.max(height.0) as f32 / self.max_dimension as f32).max(1.0);
        let dimension = |extent: crate::Px| {
            crate::Px(((extent.to_f32() / scale).ceil() as i32).clamp(1, self.max_dimension))
        };
        let transform = self
            .basis
            .with_local_origin(PxPosition::new(source.x - margin, source.y - margin))
            .compose(
                crate::LocalToWindow::new(scale, PxPosition::ZERO).expect("positive raster scale"),
            )
            .expect("finite layer coordinates");
        DrawGeometry::new(PxSize::new(dimension(width), dimension(height)), transform)
    }
}

struct SceneDraw {
    fragment: RenderFragment,
    viewport_fragment: Option<(PxSize, RenderFragment)>,
    geometry: DrawGeometry,
    opacity: f32,
    visible: bool,
    bounds: Option<PxRect>,
    partial_redraw: bool,
}

impl SceneDraw {
    fn resolved_fragment(&self) -> &RenderFragment {
        self.viewport_fragment
            .as_ref()
            .map_or(&self.fragment, |(_, fragment)| fragment)
    }
}

pub(crate) struct SceneRope {
    draw: Option<Arc<SceneDraw>>,
    clip: Option<Arc<SceneClip>>,
    rotation: Option<RotatedTarget>,
    children: SceneChildren,
    bounds: Option<PxRect>,
    partial_redraw: bool,
    has_platform_views: OnceLock<bool>,
    rotation_layer: Option<DrawGeometry>,
}

enum SceneChildren {
    Empty,
    One(Arc<SceneRope>),
    Many(OrdMap<usize, Arc<SceneRope>>),
}

impl SceneChildren {
    fn values(&self) -> impl Iterator<Item = &Arc<SceneRope>> {
        let (one, many) = match self {
            Self::Empty => (None, None),
            Self::One(child) => (Some(child), None),
            Self::Many(children) => (None, Some(children)),
        };
        one.into_iter()
            .chain(many.into_iter().flat_map(OrdMap::values))
    }

    fn ptr_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Empty, Self::Empty) => true,
            (Self::One(a), Self::One(b)) => Arc::ptr_eq(a, b),
            (Self::Many(a), Self::Many(b)) => a.ptr_eq(b),
            _ => false,
        }
    }
}

#[derive(Default)]
enum BranchChildren {
    #[default]
    Empty,
    One {
        id: NodeId,
        output: Option<Arc<SceneRope>>,
    },
    Many(Box<WideBranchChildren>),
}

#[derive(Default)]
struct WideBranchChildren {
    indices: HashMap<NodeId, usize>,
    outputs: OrdMap<usize, Arc<SceneRope>>,
}

impl BranchChildren {
    fn rebuild(
        &mut self,
        mut ids: impl Iterator<Item = NodeId>,
        mut output: impl FnMut(NodeId) -> Option<Arc<SceneRope>>,
    ) {
        let Some(first) = ids.next() else {
            *self = Self::Empty;
            return;
        };
        let Some(second) = ids.next() else {
            *self = Self::One {
                id: first,
                output: output(first),
            };
            return;
        };
        let mut many = match std::mem::take(self) {
            Self::Many(mut many) => {
                many.indices.clear();
                many.outputs.clear();
                many
            }
            _ => Box::<WideBranchChildren>::default(),
        };
        for (index, id) in [first, second].into_iter().chain(ids).enumerate() {
            many.indices.insert(id, index);
            if let Some(rope) = output(id) {
                many.outputs.insert(index, rope);
            }
        }
        *self = Self::Many(many);
    }

    fn single(&self) -> Option<NodeId> {
        match self {
            Self::One { id, .. } => Some(*id),
            _ => None,
        }
    }

    fn update_output(&mut self, id: NodeId, output: Option<&Arc<SceneRope>>) {
        match self {
            Self::One {
                id: child,
                output: previous,
            } if *child == id => {
                *previous = output.cloned();
            }
            Self::Many(many) => {
                let Some(&index) = many.indices.get(&id) else {
                    return;
                };
                match output {
                    Some(output)
                        if many
                            .outputs
                            .get(&index)
                            .is_none_or(|previous| !Arc::ptr_eq(previous, output)) =>
                    {
                        many.outputs.insert(index, Arc::clone(output));
                    }
                    None if many.outputs.contains_key(&index) => {
                        many.outputs.remove(&index);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn snapshot(&self) -> SceneChildren {
        match self {
            Self::Empty | Self::One { output: None, .. } => SceneChildren::Empty,
            Self::One {
                output: Some(rope), ..
            } => SceneChildren::One(Arc::clone(rope)),
            Self::Many(many) => match many.outputs.len() {
                0 => SceneChildren::Empty,
                1 => SceneChildren::One(Arc::clone(
                    many.outputs.values().next().expect("one output is present"),
                )),
                _ => SceneChildren::Many(many.outputs.clone()),
            },
        }
    }
}

#[derive(Default)]
struct SceneBranch {
    parent: Option<NodeId>,
    children: BranchChildren,
    draw: Option<Arc<SceneDraw>>,
    clip: Option<Arc<SceneClip>>,
    rotation: Option<RotatedTarget>,
    output: Option<Arc<SceneRope>>,
    culled: bool,
}

impl SceneBranch {
    fn transparent_child(&self) -> Option<NodeId> {
        if self.draw.is_none() && self.clip.is_none() && self.rotation.is_none() {
            self.children.single()
        } else {
            None
        }
    }
}

#[derive(Default)]
struct BranchChange {
    own: bool,
    structure: bool,
    visited: bool,
    dirty: bool,
}

impl BranchChange {
    fn affects_pixels(&self) -> bool {
        self.own || self.structure
    }
}

#[derive(Default)]
pub(super) struct FrameScene {
    branches: DenseNodeMap<SceneBranch>,
    geometry_consumers: HashSet<NodeId>,
    structure_changed: HashSet<NodeId>,
    scratch_changes: HashMap<NodeId, BranchChange>,
    scratch_candidates: Vec<NodeId>,
    scratch_ordered: Vec<(NodeId, Option<NodeId>)>,
    root: Option<Arc<SceneRope>>,
    graph: Option<RenderGraph>,
    viewport: Option<PxSize>,
    popups: Vec<NodeId>,
    popups_restacked: bool,
}

impl FrameScene {
    pub(super) fn last_graph(&self) -> RenderGraph {
        self.graph.clone().unwrap_or_default()
    }

    pub(super) fn invalidate_structure(&mut self, id: NodeId) {
        self.structure_changed.insert(id);
    }

    /// Sets the popup roots drawn above the main scene, in stacking order.
    pub(super) fn set_popups(&mut self, popups: &[NodeId]) {
        let kept = |list: &[NodeId], other: &[NodeId]| -> Vec<NodeId> {
            list.iter()
                .copied()
                .filter(|id| other.contains(id))
                .collect()
        };
        // Opening or closing a popup damages only its bounds; reordering
        // retained popups changes pixels without changing any branch.
        self.popups_restacked |= kept(&self.popups, popups) != kept(popups, &self.popups);
        self.popups.clear();
        self.popups.extend_from_slice(popups);
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn clear_structure_changes(&mut self) {
        self.structure_changed.clear();
    }

    fn output(&self, mut node_id: NodeId) -> Option<Arc<SceneRope>> {
        loop {
            let branch = self.branches.get(node_id)?;
            if branch.culled {
                return None;
            }
            // Draw-free, unclipped branches forward the current child output.
            if let Some(child) = branch.transparent_child() {
                node_id = child;
            } else {
                return branch.output.clone();
            }
        }
    }

    /// Stacks popup layers above the main scene, reusing the previous rope
    /// while every layer output is unchanged.
    fn layered_output(&self, root: NodeId) -> Option<Arc<SceneRope>> {
        let main = self.output(root);
        if self.popups.is_empty() {
            return main;
        }
        let layers: OrdMap<usize, Arc<SceneRope>> = main
            .into_iter()
            .chain(self.popups.iter().filter_map(|&popup| self.output(popup)))
            .enumerate()
            .collect();
        let children = match layers.len() {
            0 => return None,
            1 => return layers.values().next().cloned(),
            _ => SceneChildren::Many(layers),
        };
        if let Some(previous) = &self.root
            && previous.draw.is_none()
            && previous.clip.is_none()
            && previous.rotation.is_none()
            && previous.children.values().count() == children.values().count()
            && previous
                .children
                .values()
                .zip(children.values())
                .all(|(previous, next)| Arc::ptr_eq(previous, next))
        {
            return Some(Arc::clone(previous));
        }
        let (bounds, partial_redraw) =
            children
                .values()
                .fold((None, true), |(bounds, partial_redraw), child| {
                    (
                        child.bounds.map_or(bounds, |child_bounds| {
                            Some(
                                bounds.map_or(child_bounds, |bounds: PxRect| {
                                    bounds.union(&child_bounds)
                                }),
                            )
                        }),
                        partial_redraw && child.partial_redraw,
                    )
                });
        Some(Arc::new(SceneRope {
            draw: None,
            clip: None,
            rotation: None,
            rotation_layer: None,
            children,
            bounds,
            partial_redraw,
            has_platform_views: OnceLock::new(),
        }))
    }

    pub(super) fn update(
        &mut self,
        root: NodeId,
        tree: &ComponentNodeTree,
        metadata: &ComponentNodeMetaDatas,
        changed: &HashSet<NodeId>,
        removed: &HashSet<NodeId>,
        viewport: PxSize,
    ) -> (RenderGraph, u64) {
        let mut stage_timer =
            tracing::enabled!(target: "compost_ui::frame_cost", tracing::Level::DEBUG)
                .then(Instant::now);
        let mut changes = std::mem::take(&mut self.scratch_changes);
        changes.clear();
        changes.reserve(
            self.structure_changed
                .len()
                .max(metadata.paint_changed.len()),
        );
        let mut damage = None;
        for node_id in removed {
            let Some(branch) = self.branches.get(*node_id) else {
                continue;
            };
            if let Some(bounds) = branch.output.as_ref().and_then(|rope| rope.bounds) {
                damage = Some(damage.map_or(bounds, |rect: PxRect| rect.union(&bounds)));
            }
            let mut parent = branch.parent;
            if let Some(parent) = parent {
                changes.entry(parent).or_default().structure = true;
            }
            while let Some(id) = parent {
                if std::mem::replace(&mut changes.entry(id).or_default().dirty, true) {
                    break;
                }
                parent = self.branches.get(id).and_then(|branch| branch.parent);
            }
        }
        for node_id in removed {
            if self.branches.remove(*node_id).is_some() {
                self.geometry_consumers.remove(node_id);
            }
        }
        record_frame_stage(&mut stage_timer, "scene_removals");
        for &id in &metadata.paint_changed {
            if is_scene_node(root, tree, id) {
                changes.entry(id).or_default().own = true;
            }
        }
        let viewport_rect = PxRect::enclosing(PxPosition::ZERO, viewport);
        for &node_id in self
            .geometry_consumers
            .intersection(&metadata.geometry_changed)
        {
            let Some(branch) = self.branches.get(node_id) else {
                changes.entry(node_id).or_default().own = true;
                continue;
            };
            let node_metadata = metadata.get(&node_id);
            if branch.culled
                && fully_clipped(tree[node_id].get().role, node_metadata, viewport_rect)
            {
                continue;
            }
            let prepared = node_metadata.and_then(|node| node.prepared_layout);
            let has_draw = node_metadata.is_some_and(|node| !node.fragment.ops().is_empty());
            if !branch.culled
                && branch.draw.is_none()
                && branch.clip.is_none()
                && branch.rotation.is_none()
                && !has_draw
                && prepared.is_none_or(|prepared| {
                    !prepared.clips_children && !prepared.layer_transform.rotated()
                })
            {
                continue;
            }
            if branch.clip.is_none()
                && branch
                    .draw
                    .as_ref()
                    .is_some_and(|draw| !draw.visible && draw.viewport_fragment.is_none())
                && prepared.is_some_and(|prepared| {
                    !prepared.clips_children
                        && DrawGeometry::new(prepared.size, prepared.local_to_window)
                            .window_bounds()
                            .outward()
                            .is_orthogonal(&viewport_rect)
                })
            {
                continue;
            }
            changes.entry(node_id).or_default().own = true;
        }
        if self.viewport != Some(viewport) {
            for (id, branch) in self.branches.iter() {
                if branch.culled || branch.draw.is_some() || branch.rotation.is_some() {
                    changes.entry(id).or_default().own = true;
                }
            }
        }
        for id in self.structure_changed.drain() {
            changes.entry(id).or_default().structure = true;
        }
        for &node_id in changed {
            if !is_scene_node(root, tree, node_id) {
                continue;
            }
            let change = changes.entry(node_id).or_default();
            change.own = true;
            // Existing branches receive child changes through the layout journal.
            if self.branches.get(node_id).is_none() {
                change.structure = true;
                if let Some(parent) = geometry_parent(tree, node_id) {
                    changes.entry(parent).or_default().structure = true;
                }
            }
        }
        record_frame_stage(&mut stage_timer, "scene_candidates");
        let mut candidates = std::mem::take(&mut self.scratch_candidates);
        candidates.extend(
            changes.iter().filter_map(|(&id, change)| {
                (change.dirty || change.affects_pixels()).then_some(id)
            }),
        );
        let mut ordered = std::mem::take(&mut self.scratch_ordered);
        ordered.reserve(candidates.len());
        for node_id in candidates.drain(..) {
            if tree.get(node_id).is_none_or(|node| node.is_removed()) {
                continue;
            }
            let start = ordered.len();
            let mut ancestor = Some(node_id);
            while let Some(id) = ancestor {
                let change = changes.entry(id).or_default();
                if std::mem::replace(&mut change.visited, true) {
                    break;
                }
                change.dirty = change.dirty
                    || change.affects_pixels()
                    || self
                        .branches
                        .get(id)
                        .and_then(SceneBranch::transparent_child)
                        .is_none();
                ancestor = geometry_parent(tree, id);
                if change.dirty {
                    ordered.push((id, ancestor));
                }
            }
            // The visited prefix already contains any shared ancestors.
            ordered[start..].reverse();
        }
        record_frame_stage(&mut stage_timer, "scene_ancestry");
        tracing::debug!(
            target: "compost_ui::frame_cost",
            structural_nodes = changes.values().filter(|change| change.structure).count(),
            geometry_changes = metadata.geometry_changed.len(),
            own_changes = changes.values().filter(|change| change.own).count(),
            updated_branches = ordered.len(),
            "scene_update_work"
        );
        let updated = ordered.len() as u64;
        for (node_id, parent) in ordered.drain(..).rev() {
            let change = &changes[&node_id];
            let node = &tree[node_id];
            let mut branch = self
                .branches
                .get_mut(node_id)
                .map(std::mem::take)
                .unwrap_or_default();
            let affects_pixels = change.affects_pixels();
            if affects_pixels
                && let Some(bounds) = branch.output.as_ref().and_then(|rope| rope.bounds)
            {
                damage = Some(damage.map_or(bounds, |rect: PxRect| rect.union(&bounds)));
            }
            branch.parent = parent;
            if change.structure {
                branch
                    .children
                    .rebuild(stacked_children(node_id, tree).into_iter(), |child| {
                        if let Some(branch) = self.branches.get_mut(child) {
                            branch.parent = Some(node_id);
                        }
                        self.output(child)
                    });
            }
            let was_transparent = branch.transparent_child().is_some();
            if change.own {
                let fragment_changed =
                    changed.contains(&node_id) || metadata.paint_changed.contains(&node_id);
                let node_metadata = metadata.get(&node_id);
                let prepared = node_metadata.and_then(|metadata| metadata.prepared_layout);
                branch.rotation =
                    prepared
                        .filter(|node| node.layer_transform.rotated())
                        .map(|node| RotatedTarget {
                            basis: node
                                .local_to_window
                                .rotation_only()
                                .at(node.local_to_window.translation()),
                            // The renderer can allocate its viewport and every supported backend guarantees 2048.
                            max_dimension: viewport.width.0.max(viewport.height.0).max(2048),
                        });
                branch.draw = prepared.and_then(|prepared| {
                    let metadata = node_metadata?;
                    (!metadata.fragment.ops().is_empty()).then(|| {
                        let fragment = branch
                            .draw
                            .as_ref()
                            .filter(|_| !fragment_changed)
                            .map(|draw| draw.fragment.clone())
                            .unwrap_or_else(|| metadata.fragment.clone());
                        let geometry = DrawGeometry::new(prepared.size, prepared.local_to_window);
                        let viewport_fragment = fragment.uses_viewport().then(|| {
                            let resolved = branch
                                .draw
                                .as_ref()
                                .filter(|draw| {
                                    draw.geometry == geometry && draw.fragment.shares_ops(&fragment)
                                })
                                .and_then(|draw| draw.viewport_fragment.as_ref())
                                .filter(|(previous, _)| *previous == viewport)
                                .map(|(_, resolved)| resolved.clone())
                                .unwrap_or_else(|| fragment.resolve_viewport(geometry, viewport));
                            (viewport, resolved)
                        });
                        let resolved = viewport_fragment
                            .as_ref()
                            .map_or(&fragment, |(_, resolved)| resolved);
                        let bounds = fragment_bounds(resolved, geometry, viewport_rect);
                        // A shadow, a line round it or a letter shows beyond a node that is out of
                        // sight or has no size of its own.
                        let visible = bounds.is_some()
                            || viewport_fragment.is_none()
                                && geometry.local_size.width.0 > 0
                                && geometry.local_size.height.0 > 0
                                && !geometry
                                    .window_bounds()
                                    .outward()
                                    .is_orthogonal(&viewport_rect);
                        if let Some(draw) = &branch.draw
                            && draw.fragment.shares_ops(&fragment)
                            && draw
                                .viewport_fragment
                                .as_ref()
                                .map(|(viewport, _)| viewport)
                                == viewport_fragment.as_ref().map(|(viewport, _)| viewport)
                            && draw.geometry == geometry
                            && draw.opacity == prepared.cumulative_opacity
                            && draw.visible == visible
                            && draw.bounds == bounds
                        {
                            return Arc::clone(draw);
                        }
                        Arc::new(SceneDraw {
                            partial_redraw: prepared.cumulative_opacity == 1.0
                                && resolved.supports_partial_redraw(),
                            bounds,
                            fragment,
                            viewport_fragment,
                            geometry,
                            opacity: prepared.cumulative_opacity,
                            visible,
                        })
                    })
                });
                let clip = prepared
                    .filter(|prepared| {
                        prepared.clips_children
                            && !node_metadata.is_some_and(|node| {
                                node.fragment.scoped_clips && !node.fragment.retains_global_clip
                            })
                    })
                    .map(|prepared| {
                        if prepared.local_to_window.rotated() {
                            return SceneClip::Local {
                                region: node_metadata.and_then(|node| node.clip_region()).copied(),
                                geometry: DrawGeometry::new(
                                    prepared.size,
                                    prepared.local_to_window,
                                ),
                            };
                        }
                        node_metadata
                            .and_then(|metadata| metadata.prepared_clip_region())
                            .copied()
                            .map_or_else(
                                || {
                                    SceneClip::Rect(
                                        prepared
                                            .child_clip_bounds
                                            .map(crate::FloatRect::outward)
                                            .unwrap_or(PxRect::ZERO),
                                    )
                                },
                                SceneClip::Shape,
                            )
                    });
                if branch.clip.as_deref() != clip.as_ref() {
                    branch.clip = clip.map(Arc::new);
                }
            }
            if was_transparent && let Some(child) = branch.children.single() {
                // Updates can bypass a flattened wrapper. If it is reevaluated,
                // its cached child may predate the current output.
                branch
                    .children
                    .update_output(child, self.output(child).as_ref());
            }
            let shows_itself =
                branch.draw.is_some() || branch.clip.is_some() || branch.rotation.is_some();
            let hidden = fully_clipped(node.get().role, metadata.get(&node_id), viewport_rect);
            // A branch that only passes its children on isn't told when a clip above it opens, so
            // whether they show is left to them.
            branch.culled = shows_itself && hidden;
            if shows_itself || hidden {
                self.geometry_consumers.insert(node_id);
            } else {
                self.geometry_consumers.remove(&node_id);
            }
            let children = branch.children.snapshot();
            branch.output = if branch.culled
                || (branch.draw.as_ref().is_none_or(|draw| !draw.visible)
                    && matches!(children, SceneChildren::Empty))
            {
                None
            } else if branch.draw.is_none()
                && branch.clip.is_none()
                && branch.rotation.is_none()
                && let SceneChildren::One(rope) = children
            {
                Some(rope)
            } else if let Some(previous) = &branch.output
                && previous.clip == branch.clip
                && previous.rotation == branch.rotation
                && match (&previous.draw, &branch.draw) {
                    (Some(previous), Some(next)) => Arc::ptr_eq(previous, next),
                    (None, None) => true,
                    _ => false,
                }
                && previous.children.ptr_eq(&children)
            {
                Some(Arc::clone(previous))
            } else {
                let visible_draw = branch.draw.as_ref().filter(|draw| draw.visible);
                let (bounds, partial_redraw) = children.values().fold(
                    (
                        visible_draw.and_then(|draw| draw.bounds),
                        visible_draw.is_none_or(|draw| draw.partial_redraw),
                    ),
                    |(bounds, partial_redraw), child| {
                        (
                            child.bounds.map_or(bounds, |child_bounds| {
                                Some(
                                    bounds
                                        .map_or(child_bounds, |bounds| bounds.union(&child_bounds)),
                                )
                            }),
                            partial_redraw && child.partial_redraw,
                        )
                    },
                );
                let mut rope = SceneRope {
                    bounds,
                    partial_redraw: partial_redraw && branch.rotation.is_none(),
                    has_platform_views: OnceLock::new(),
                    draw: branch.draw.clone(),
                    clip: branch.clip.clone(),
                    rotation: branch.rotation,
                    rotation_layer: None,
                    children,
                };
                if let Some((rotation, bounds)) = rope.rotation.zip(rope.bounds)
                    && !rope.supports_rotation()
                {
                    rope.rotation_layer = Some(rotation.geometry(bounds));
                }
                Some(Arc::new(rope))
            };
            if affects_pixels
                && let Some(bounds) = branch.output.as_ref().and_then(|rope| rope.bounds)
            {
                damage = Some(damage.map_or(bounds, |rect: PxRect| rect.union(&bounds)));
            }
            let mut child = node_id;
            let mut parent = branch.parent;
            while let Some(id) = parent {
                if changes.get(&id).is_none_or(|change| !change.dirty) {
                    child = id;
                    parent = geometry_parent(tree, id);
                    continue;
                }
                if let Some(parent) = self.branches.get_mut(id) {
                    parent.children.update_output(child, branch.output.as_ref());
                }
                break;
            }
            self.branches.insert(node_id, branch);
        }
        if !removed.is_empty() {
            self.branches.trim_spare_capacity();
        }
        record_frame_stage(&mut stage_timer, "scene_branches");
        let next_root = self.layered_output(root);
        let same = match (&self.root, &next_root) {
            (Some(previous), Some(next)) => Arc::ptr_eq(previous, next),
            (None, None) => true,
            _ => false,
        };
        let previous_graph = self.graph.clone();
        let full = self.viewport != Some(viewport)
            || self.graph.is_none()
            || std::mem::take(&mut self.popups_restacked);
        if !same || full {
            let local_damage = damage.is_some_and(|rect| {
                i64::from(rect.width.0) * i64::from(rect.height.0)
                    < i64::from(viewport_rect.width.0) * i64::from(viewport_rect.height.0) / 2
            });
            self.graph = Some(match &next_root {
                Some(root) if !full && local_damage => {
                    RenderGraph::from_partial_scene(Arc::clone(root))
                }
                root => {
                    let capacity = self
                        .graph
                        .as_ref()
                        .and_then(RenderGraph::cached_op_count)
                        .unwrap_or(metadata.paint_changed.len());
                    let mut builder = RenderGraphBuilder::with_capacity(capacity);
                    if let Some(root) = root {
                        root.emit(&mut builder, None);
                    }
                    builder.finish_with_scene(root.as_ref().map(Arc::clone))
                }
            });
        }
        record_frame_stage(&mut stage_timer, "scene_emit");
        self.root = next_root;
        self.viewport = Some(viewport);
        let graph = self
            .graph
            .as_ref()
            .expect("frame scene is initialized")
            .clone()
            .with_damage(
                (!full).then_some(damage.unwrap_or(PxRect::ZERO)),
                previous_graph.as_ref(),
            );
        const MAX_SCRATCH_CAPACITY: usize = 65_536;
        if changes.capacity() <= MAX_SCRATCH_CAPACITY {
            self.scratch_changes = changes;
        }
        if candidates.capacity() <= MAX_SCRATCH_CAPACITY {
            self.scratch_candidates = candidates;
        }
        if ordered.capacity() <= MAX_SCRATCH_CAPACITY {
            self.scratch_ordered = ordered;
        }
        (graph, updated)
    }
}

fn fragment_bounds(
    fragment: &RenderFragment,
    geometry: DrawGeometry,
    viewport: PxRect,
) -> Option<PxRect> {
    fragment
        .ops()
        .iter()
        .filter_map(|op| {
            let geometry = op.geometry(geometry);
            let bounds = match &op.command {
                Command::Draw(command) => match command.draw_region() {
                    DrawRegion::Global => viewport,
                    DrawRegion::Absolute(rect) => rect,
                    DrawRegion::PaddedLocal(padding) => {
                        geometry.padded_window_bounds(padding).outward()
                    }
                },
                Command::Compute(_) => geometry.window_bounds().outward(),
                Command::PlatformView(_) => geometry.window_bounds().outward(),
                Command::KeepScene => geometry.window_bounds().outward(),
                Command::AlphaMaskPush(mask) => {
                    crate::render_graph::layer_output_bounds(*mask, geometry)
                }
                _ => return None,
            };
            bounds.intersection(&viewport)
        })
        .reduce(|a, b| a.union(&b))
}

fn is_scene_node(root: NodeId, tree: &ComponentNodeTree, id: NodeId) -> bool {
    tree.get(id).is_some_and(|node| {
        !node.is_removed() && (id == root || node.get().role == NodeRole::Layout)
    })
}

fn fully_clipped(
    role: NodeRole,
    metadata: Option<&ComponentNodeMetaData>,
    viewport: PxRect,
) -> bool {
    (role == NodeRole::Layout && metadata.is_none_or(|node| node.abs_position.is_none()))
        || metadata
            .and_then(|node| {
                if node.fragment.scoped_clips {
                    node.event_clip_bounds
                } else {
                    node.prepared_layout
                        .and_then(|prepared| prepared.child_clip_bounds)
                }
            })
            .is_some_and(|bounds| {
                bounds.width <= 0.0
                    || bounds.height <= 0.0
                    || bounds.outward().is_orthogonal(&viewport)
            })
}

impl SceneRope {
    fn supports_rotation(&self) -> bool {
        self.clip.is_none()
            && self.draw.as_ref().is_none_or(|draw| {
                draw.resolved_fragment().ops().iter().all(|op|
                    matches!(&op.command, Command::Draw(command) if command.supports_rotation()))
            })
            && self
                .children
                .values()
                .all(|child| child.supports_rotation())
    }

    pub(crate) fn supports_partial_redraw(&self) -> bool {
        self.partial_redraw
    }

    pub(crate) fn has_platform_views(&self) -> bool {
        !self.partial_redraw
            && *self.has_platform_views.get_or_init(|| {
                self.draw.as_ref().is_some_and(|draw| {
                    draw.visible
                        && !draw.partial_redraw
                        && draw
                            .resolved_fragment()
                            .ops()
                            .iter()
                            .any(|op| matches!(op.command, Command::PlatformView(_)))
                }) || self
                    .children
                    .values()
                    .any(|child| child.has_platform_views())
            })
    }

    pub(crate) fn permits_damage(&self, damage: PxRect) -> bool {
        self.partial_redraw
            || (self.rotation_layer.is_none_or(|layer| {
                layer
                    .window_bounds()
                    .outward()
                    .intersection(&damage)
                    .is_none()
            }) && self.draw.as_deref().is_none_or(|draw| {
                !draw.visible
                    || draw.partial_redraw
                    || (draw.opacity == 1.0
                        && draw
                            .resolved_fragment()
                            .permits_damage(draw.geometry, damage))
            }) && self
                .children
                .values()
                .all(|child| child.permits_damage(damage)))
    }

    pub(crate) fn emit(&self, builder: &mut RenderGraphBuilder, damage: Option<PxRect>) {
        self.emit_to(builder, damage, None);
    }

    fn emit_to(
        &self,
        builder: &mut RenderGraphBuilder,
        damage: Option<PxRect>,
        mut window_to_target: Option<crate::LocalToWindow>,
    ) {
        let intersects_damage = |bounds: Option<PxRect>| {
            damage.is_none_or(|damage| {
                bounds.is_some_and(|bounds| bounds.intersection(&damage).is_some())
            })
        };
        if !intersects_damage(self.bounds) {
            return;
        }
        let isolated = self.rotation_layer;
        if let Some(layer) = isolated {
            let layer_to_window = layer.local_to_window;
            let layer_to_target = window_to_target.map_or(layer_to_window, |parent| {
                parent
                    .compose(layer_to_window)
                    .expect("finite layer transform")
            });
            builder.push_rotation(DrawGeometry::new(layer.local_size, layer_to_target));
            window_to_target = Some(layer_to_window.inverse());
        }
        let geometry_in_target = |geometry: DrawGeometry| {
            window_to_target.map_or(geometry, |camera| {
                DrawGeometry::new(
                    geometry.local_size,
                    camera
                        .compose(geometry.local_to_window)
                        .expect("finite drawing transform"),
                )
            })
        };
        match self.clip.as_deref() {
            Some(SceneClip::Shape(region)) => builder.push_shape_clip_push(
                window_to_target.map_or(*region, |camera| super::map_clip_region(*region, camera)),
            ),
            Some(SceneClip::Rect(rect)) => builder.push_clip_push(
                window_to_target.map_or(*rect, |camera| camera.map_rect((*rect).into()).outward()),
            ),
            Some(SceneClip::Local { region, geometry }) => {
                let geometry = geometry_in_target(*geometry);
                if let Some(region) = region {
                    builder.push_shape_clip_push(super::map_clip_region(
                        *region,
                        geometry.local_to_window,
                    ));
                } else {
                    builder.push_clip_push(geometry.window_bounds().outward());
                }
            }
            None => {}
        }
        let draws = self
            .draw
            .as_ref()
            .filter(|draw| {
                draw.fragment.scoped_clips || (draw.visible && intersects_damage(draw.bounds))
            })
            .map(|draw| (draw, draw.resolved_fragment()));
        if let Some((draw, fragment)) = draws {
            builder.append_ops(
                fragment,
                0..fragment.content_index(),
                geometry_in_target(draw.geometry),
                draw.opacity,
            );
        }
        for child in self.children.values() {
            child.emit_to(builder, damage, window_to_target);
        }
        if let Some((draw, fragment)) = draws {
            builder.append_ops(
                fragment,
                fragment.content_index()..fragment.ops().len(),
                geometry_in_target(draw.geometry),
                draw.opacity,
            );
        }
        if self.clip.is_some() {
            builder.push_clip_pop();
        }
        if isolated.is_some() {
            builder.pop_layer();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Px, RuntimeSession,
        component_tree::{
            ComponentNode, ComponentTree, ComputedData, node::place_node, populate_layout_metadata,
        },
        render::DrawCommand,
        runtime::CompostRuntime,
    };

    #[derive(Clone)]
    struct Marker(u32);

    impl DrawCommand for Marker {
        fn supports_partial_redraw(&self) -> bool {
            true
        }

        fn apply_opacity(&mut self, _: f32) {}
    }

    fn drawing(graph: &RenderGraph) -> Vec<(u32, PxPosition)> {
        graph
            .ops()
            .iter()
            .filter_map(|op| {
                let marker = op.command.downcast_draw_ref::<Marker>()?;
                Some((marker.0, op.geometry.window_origin()))
            })
            .collect()
    }

    #[test]
    fn viewport_paint_resolves_after_placement_and_damages_both_footprints() {
        #[derive(Clone)]
        struct WindowEffect;

        impl DrawCommand for WindowEffect {
            fn supports_partial_redraw(&self) -> bool {
                true
            }

            fn uses_viewport(&self) -> bool {
                true
            }

            fn resolve_viewport(
                &mut self,
                geometry: DrawGeometry,
                viewport: PxSize,
            ) -> Option<(PxSize, PxPosition)> {
                Some((
                    PxSize::new(Px(20), Px(10)),
                    PxPosition::from_f32_xy(
                        geometry.window_origin().x / 2.0,
                        viewport.height.to_f32() / 4.0,
                    ),
                ))
            }

            fn apply_opacity(&mut self, _: f32) {}
        }

        let session = RuntimeSession::new();
        let _runtime_scope = session.enter();
        let mut tree = ComponentTree::new();
        let root = tree.add_node(ComponentNode::new("root", NodeRole::Layout));
        let child = tree.add_node(ComponentNode::new("child", NodeRole::Layout));
        tree.pop_node();
        tree.pop_node();
        for id in [root, child] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(10),
                height: Px(10),
            });
            metadata.rel_position = Some(PxPosition::ZERO);
        }
        tree.metadatas
            .entry_or_default(child)
            .fragment
            .push_draw_command(WindowEffect);

        let mut scene = FrameScene::default();
        let mut frame = |tree: &mut ComponentTree, changed: HashSet<NodeId>, height| {
            populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
            let (graph, _) = scene.update(
                root,
                &tree.tree,
                &tree.metadatas,
                &changed,
                &HashSet::default(),
                PxSize::new(Px(160), Px(height)),
            );
            tree.metadatas.geometry_changed.clear();
            graph
        };
        let initial = frame(&mut tree, [root, child].into_iter().collect(), 100);
        assert_eq!(
            initial.ops()[0].geometry.window_origin(),
            PxPosition::from_f32_xy(0.0, 25.0)
        );

        place_node(
            child,
            PxPosition::from_f32_xy(20.0, 0.0),
            0,
            &mut tree.metadatas,
        );
        let moved = frame(&mut tree, HashSet::default(), 100);
        assert_eq!(
            moved.ops()[0].geometry.window_origin(),
            PxPosition::from_f32_xy(30.0, 25.0)
        );
        assert_eq!(
            moved.damage_since(Some(&initial)),
            Some(PxRect::new(Px(0), Px(25), Px(50), Px(10))),
        );

        let resized = frame(&mut tree, HashSet::default(), 140);
        assert_eq!(
            resized.ops()[0].geometry.window_origin(),
            PxPosition::from_f32_xy(30.0, 35.0)
        );
        assert_eq!(
            resized.ops()[0].geometry.local_size,
            PxSize::new(Px(20), Px(10))
        );
        assert_eq!(
            tree.metadatas.entry_or_default(child).fragment.ops()[0].position_override,
            None,
        );
    }

    #[test]
    fn platform_view_discovery_tracks_visible_placement_without_flattening_the_scene() {
        let session = RuntimeSession::new();
        let _scope = session.enter();
        let mut tree = ComponentTree::new();
        let root = tree.add_node(ComponentNode::new("root", NodeRole::Layout));
        let child = tree.add_node(ComponentNode::new("view", NodeRole::Layout));
        tree.pop_node();
        tree.pop_node();
        for id in [root, child] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(12),
                height: Px(12),
            });
            metadata.rel_position = Some(PxPosition::ZERO);
        }
        let mut scene = FrameScene::default();
        let mut frame = |tree: &mut ComponentTree, changed: HashSet<NodeId>| {
            populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
            let (graph, _) = scene.update(
                root,
                &tree.tree,
                &tree.metadatas,
                &changed,
                &HashSet::default(),
                PxSize::new(Px(100), Px(100)),
            );
            tree.metadatas.geometry_changed.clear();
            graph
        };
        tree.metadatas
            .entry_or_default(child)
            .fragment
            .push_draw_command(Marker(1));
        assert!(!frame(&mut tree, [root, child].into_iter().collect()).has_platform_views());
        tree.metadatas
            .entry_or_default(child)
            .fragment
            .push_platform_view(7);
        let visible = frame(&mut tree, [child].into_iter().collect());
        assert!(visible.has_platform_views());
        assert_eq!(visible.cached_op_count(), None);
        assert_eq!(
            visible
                .platform_view_slices(crate::render::SceneBlendSpace::Linear)
                .views[0]
                .id,
            7
        );
        place_node(
            child,
            PxPosition::new(Px(120), Px(0)),
            0,
            &mut tree.metadatas,
        );
        assert!(!frame(&mut tree, HashSet::default()).has_platform_views());
        place_node(child, PxPosition::ZERO, 0, &mut tree.metadatas);
        assert!(frame(&mut tree, HashSet::default()).has_platform_views());
    }

    #[test]
    fn reevaluating_a_flattened_wrapper_preserves_the_updated_child_draw() {
        let session = RuntimeSession::new();
        let _runtime_scope = session.enter();
        let mut tree = ComponentTree::new();
        let root = tree.add_node(ComponentNode::new("root", NodeRole::Layout));
        let wrapper = tree.add_node(ComponentNode::new("wrapper", NodeRole::Layout));
        let icon = tree.add_node(ComponentNode::new("icon", NodeRole::Layout));
        tree.pop_node();
        tree.pop_node();
        let sibling = tree.add_node(ComponentNode::new("sibling", NodeRole::Layout));
        tree.pop_node();
        tree.pop_node();

        let zero = PxPosition::ZERO;
        let viewport = PxSize::new(Px(100), Px(100));
        for id in [root, wrapper, icon, sibling] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(24),
                height: Px(24),
            });
            metadata.rel_position = Some(zero);
        }
        tree.metadatas
            .entry_or_default(icon)
            .fragment
            .push_draw_command(Marker(1));
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let mut scene = FrameScene::default();
        let (initial, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &root.descendants(&tree.tree).collect(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(drawing(&initial), [(1, zero)]);

        tree.metadatas.geometry_changed.clear();
        let fragment = &mut tree.metadatas.entry_or_default(icon).fragment;
        fragment.clear();
        fragment.push_draw_command(Marker(2));
        tree.metadatas.paint_changed.insert(icon);
        let (repainted, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(drawing(&repainted), [(2, zero)]);

        tree.metadatas.paint_changed.clear();
        tree.metadatas.paint_changed.insert(wrapper);
        let (reevaluated, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(drawing(&reevaluated), [(2, zero)]);
    }

    #[test]
    fn content_of_a_wrapper_shows_when_a_clip_above_it_opens() {
        let session = RuntimeSession::new();
        let _runtime_scope = session.enter();
        let mut tree = ComponentTree::new();
        let root = tree.add_node(ComponentNode::new("root", NodeRole::Layout));
        let clip = tree.add_node(ComponentNode::new("clip", NodeRole::Layout));
        let wrapper = tree.add_node(ComponentNode::new("wrapper", NodeRole::Layout));
        let icon = tree.add_node(ComponentNode::new("icon", NodeRole::Layout));

        let zero = PxPosition::ZERO;
        for (id, height) in [(root, 24), (clip, 0), (wrapper, 24), (icon, 24)] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(24),
                height: Px(height),
            });
            metadata.rel_position = Some(zero);
        }
        tree.metadatas.entry_or_default(clip).clips_children = true;
        tree.metadatas
            .entry_or_default(icon)
            .fragment
            .push_draw_command(Marker(1));
        let viewport = PxSize::new(Px(100), Px(100));
        let mut scene = FrameScene::default();
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let (closed, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &root.descendants(&tree.tree).collect(),
            &HashSet::default(),
            viewport,
        );
        assert!(drawing(&closed).is_empty());

        tree.metadatas.geometry_changed.clear();
        tree.metadatas.entry_or_default(clip).computed_data = Some(ComputedData {
            width: Px(24),
            height: Px(24),
        });
        tree.metadatas.geometry_dirty.insert(clip);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let (open, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );
        assert_eq!(drawing(&open), [(1, zero)]);
    }

    #[test]
    fn local_damage_preserves_ancestor_clips_and_skips_a_distant_isolated_blur() {
        assert_local_damage(false);
    }

    #[test]
    fn a_rotated_isolated_layer_allows_partial_redraw_outside_its_window_bounds() {
        assert_local_damage(true);
    }

    fn assert_local_damage(rotated: bool) {
        let session = RuntimeSession::new();
        let _runtime_scope = session.enter();
        let mut tree = ComponentTree::new();
        let root = tree.add_node(ComponentNode::new("root", NodeRole::Layout));
        let clip = tree.add_node(ComponentNode::new("clip", NodeRole::Layout));
        let changed = tree.add_node(ComponentNode::new("changed", NodeRole::Layout));
        tree.pop_node();
        tree.pop_node();
        let mut outside = ComponentNode::new("outside", NodeRole::Layout);
        if rotated {
            #[derive(Clone, Copy, PartialEq)]
            struct QuarterTurn;
            impl crate::PlacementModifierNode for QuarterTurn {
                fn transform_position(&self, position: PxPosition) -> PxPosition {
                    position
                }
                fn transform_layer(&self, _: PxSize, _: PxPosition) -> crate::LocalToWindow {
                    crate::LocalToWindow::rotate_around(90.0, PxPosition::new(Px(8), Px(8)))
                        .unwrap()
                }
            }
            outside.modifier = crate::Modifier::new().push_placement(QuarterTurn);
        }
        let outside = tree.add_node(outside);
        tree.pop_node();
        tree.pop_node();

        let zero = PxPosition::ZERO;
        let far = PxPosition::new(Px(64), Px(64));
        for (id, size, position) in [
            (root, 100, zero),
            (clip, 16, zero),
            (changed, 16, zero),
            (outside, 16, far),
        ] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(size),
                height: Px(size),
            });
            metadata.rel_position = Some(position);
        }
        let clip_metadata = tree.metadatas.entry_or_default(clip);
        clip_metadata.clips_children = true;
        let original_clip = ClipRegion {
            position: zero,
            size: [16.0, 16.0],
            shape: crate::render::ClipShape::RoundedRectangle {
                radii: [3.0; 4],
                exponents: [2.0; 4],
            },
        };
        clip_metadata.set_clip_region(Some(original_clip));
        tree.metadatas
            .entry_or_default(changed)
            .fragment
            .push_draw_command(Marker(1));
        let isolated = &mut tree.metadatas.entry_or_default(outside).fragment;
        isolated.push_layer_boundary(Command::AlphaMaskPush(crate::render::AlphaMask::Blur {
            sigma_px: 4.0,
        }));
        isolated.push_draw_command(Marker(2));
        isolated.push_layer_boundary(Command::AlphaMaskPop);

        let viewport = PxSize::new(Px(100), Px(100));
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let mut scene = FrameScene::default();
        let (previous, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &root.descendants(&tree.tree).collect(),
            &HashSet::default(),
            viewport,
        );
        tree.metadatas.geometry_changed.clear();
        tree.metadatas.paint_changed.clear();
        let fragment = &mut tree.metadatas.entry_or_default(changed).fragment;
        fragment.clear();
        fragment.push_draw_command(Marker(3));
        tree.metadatas.paint_changed.insert(changed);
        let (graph, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );

        let damage = graph.damage_since(Some(&previous)).expect("local damage");
        let regional = graph
            .for_damage(damage)
            .expect("disjoint damage can be pruned");
        assert!(!graph.has_platform_views());
        assert_eq!(
            graph.cached_op_count(),
            None,
            "determining damage must not flatten the full scene"
        );
        let target = wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        };
        use crate::render_pass::{ClipOps, DrawOrClip, RenderPassGraph};

        let plan = RenderPassGraph::build(
            regional.ordered_ops(None),
            target,
            crate::render::SceneBlendSpace::Linear,
            Some(damage),
        );
        assert!(matches!(
            plan.draws(),
            [
                DrawOrClip::Clip(ClipOps::ShapePush { region, .. }),
                DrawOrClip::Draw(draw),
                DrawOrClip::Clip(ClipOps::Pop),
            ] if *region == original_clip
                && draw.command.downcast_ref::<Marker>().is_some_and(|marker| marker.0 == 3)
                && draw.geometry.window_origin() == zero
        ));

        let halo = PxRect::new(Px(54), Px(64), Px(1), Px(1));
        let overlapping = graph.clone().with_damage(Some(halo), Some(&previous));
        let expanded = overlapping.damage_since(Some(&previous)).unwrap();
        let blur_output = PxRect::new(Px(52), Px(52), Px(40), Px(40));
        assert_eq!(expanded.intersection(&blur_output), Some(blur_output));
        assert!(expanded.width < viewport.width && expanded.height < viewport.height);
        let source = RenderPassGraph::build(
            overlapping.ordered_ops(None),
            target,
            crate::render::SceneBlendSpace::Linear,
            Some(expanded),
        );
        assert!(source.draws().iter().any(|op| matches!(
            op,
            DrawOrClip::Draw(draw) if draw.command.downcast_ref::<Marker>().is_some_and(|marker| marker.0 == 2)
        )));
        let new_clip = ClipRegion {
            shape: crate::render::ClipShape::Ellipse,
            ..original_clip
        };
        tree.metadatas
            .entry_or_default(clip)
            .set_clip_region(Some(new_clip));
        tree.metadatas.mark_geometry_dirty(clip);
        populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
        let (updated, _) = scene.update(
            root,
            &tree.tree,
            &tree.metadatas,
            &HashSet::default(),
            &HashSet::default(),
            viewport,
        );

        assert_eq!(graph.damage_since(None), None);
        assert!(matches!(
            &graph.ops()[0].command,
            Command::ShapeClipPush(clip) if *clip == original_clip
        ));
        assert!(matches!(
            &updated.ops()[0].command,
            Command::ShapeClipPush(clip) if *clip == new_clip
        ));
        if rotated {
            assert!(graph.ops().iter().any(|op| matches!(
                op.command,
                Command::AlphaMaskPush(crate::render::AlphaMask::Transformed)
            )));
            let _ = previous.ops();
            assert_eq!(graph.damage_since(Some(&previous)), Some(damage));
            assert_eq!(overlapping.damage_since(Some(&previous)), Some(expanded));
        } else {
            assert_eq!(drawing(&graph), [(3, zero), (2, far)]);
        }
    }

    #[test]
    fn popup_layers_draw_after_later_siblings_outside_anchor_clips_and_restack() {
        let session = RuntimeSession::new();
        let _runtime_scope = session.enter();
        let mut tree = ComponentTree::new();
        let popup_node = |name, sequence| {
            let mut node = ComponentNode::new(name, NodeRole::Layout);
            node.popup = Some(Box::new(crate::popup::PopupConfig {
                position: Box::new(crate::popup::WindowOrigin),
                modal: false,
                menu: false,
                isolate_keyboard_input: false,
                preserve_focus_on_pointer_press: false,
                dismiss_on_outside_press: true,
                dismiss_on_escape: true,
                dismiss_on_back: true,
                on_dismiss_request: None,
                on_back_preview: None,
                sequence,
            }));
            node
        };
        let root = tree.add_node(ComponentNode::new("root", NodeRole::Layout));
        let anchor = tree.add_node(ComponentNode::new("anchor", NodeRole::Layout));
        let first = tree.add_node(popup_node("first", 1));
        tree.pop_node();
        let second = tree.add_node(popup_node("second", 2));
        tree.pop_node();
        tree.pop_node();
        let sibling = tree.add_node(ComponentNode::new("sibling", NodeRole::Layout));
        tree.pop_node();
        tree.pop_node();

        let zero = PxPosition::ZERO;
        let below = PxPosition::new(Px(0), Px(4));
        for (id, marker, position) in [
            (root, None, Some(zero)),
            (anchor, Some(0), Some(zero)),
            (first, Some(1), None),
            (second, Some(3), None),
            (sibling, Some(2), Some(below)),
        ] {
            let metadata = tree.metadatas.entry_or_default(id);
            metadata.computed_data = Some(ComputedData {
                width: Px(16),
                height: Px(16),
            });
            metadata.rel_position = position;
            if let Some(marker) = marker {
                metadata.fragment.push_draw_command(Marker(marker));
            }
        }
        tree.metadatas.entry_or_default(anchor).clips_children = true;
        tree.metadatas.entry_or_default(anchor).computed_data = Some(ComputedData {
            width: Px(4),
            height: Px(4),
        });
        let viewport = PxSize::new(Px(100), Px(100));
        let frame = |tree: &mut ComponentTree, popups: &[NodeId]| {
            crate::component_tree::populate_layers(
                root,
                popups,
                viewport,
                &tree.tree,
                &mut tree.metadatas,
                &mut crate::component_tree::PopupPlacementPhase::default(),
            );
            let changed = root.descendants(&tree.tree).collect();
            tree.frame_scene.set_popups(popups);
            let (graph, _) = tree.frame_scene.update(
                root,
                &tree.tree,
                &tree.metadatas,
                &changed,
                &HashSet::default(),
                viewport,
            );
            tree.metadatas.geometry_changed.clear();
            graph
        };

        let graph = frame(&mut tree, &[first, second]);
        assert_eq!(
            drawing(&graph),
            [(0, zero), (2, below), (1, zero), (3, zero)]
        );
        let clip_pop = graph
            .ops()
            .iter()
            .position(|op| matches!(op.command, Command::ClipPop))
            .expect("anchor clip");
        let popup_draw = graph
            .ops()
            .iter()
            .position(|op| {
                op.command
                    .downcast_draw_ref::<Marker>()
                    .is_some_and(|m| m.0 == 1)
            })
            .expect("popup draw");
        assert!(clip_pop < popup_draw);

        let restacked = frame(&mut tree, &[second, first]);
        assert_eq!(restacked.damage_since(Some(&graph)), None);
        assert_eq!(
            drawing(&restacked),
            [(0, zero), (2, below), (3, zero), (1, zero)]
        );
    }

    #[test]
    fn retained_scene_preserves_draw_order_and_geometry_across_child_count_changes() {
        let session = RuntimeSession::new();
        let _runtime_scope = session.enter();
        CompostRuntime::with_mut(|runtime| {
            let tree = &mut runtime.component_tree;
            let root = tree.add_node(ComponentNode::new("root", NodeRole::Layout));
            let wrapper = tree.add_node(ComponentNode::new("wrapper", NodeRole::Group));
            let first = tree.add_node(ComponentNode::new("first", NodeRole::Layout));
            tree.pop_node();
            tree.pop_node();
            let second = tree.add_node(ComponentNode::new("second", NodeRole::Layout));
            tree.pop_node();
            tree.pop_node();
            let viewport = PxSize::new(Px(100), Px(100));
            for (id, value) in [(root, 0), (first, 1), (second, 2)] {
                let metadata = tree.metadatas.entry_or_default(id);
                metadata.computed_data = Some(ComputedData {
                    width: Px(16),
                    height: Px(16),
                });
                metadata.rel_position = Some(PxPosition::ZERO);
                metadata.fragment.push_draw_command(Marker(value));
            }
            let frame = |tree: &mut ComponentTree, changed: &[NodeId], removed: &[NodeId]| {
                populate_layout_metadata(root, &tree.tree, &mut tree.metadatas);
                let (graph, _) = tree.frame_scene.update(
                    root,
                    &tree.tree,
                    &tree.metadatas,
                    &changed.iter().copied().collect(),
                    &removed.iter().copied().collect(),
                    viewport,
                );
                tree.metadatas.geometry_changed.clear();
                graph
            };

            let initial = frame(tree, &[root, wrapper, first, second], &[]);
            let previous_root = Arc::clone(
                tree.frame_scene
                    .root
                    .as_ref()
                    .expect("test fixture provides as_ref"),
            );
            let zero = PxPosition::ZERO;
            assert_eq!(drawing(&initial), [(0, zero), (1, zero), (2, zero)]);

            let translated = PxPosition::new(Px(20), Px(0));
            place_node(second, translated, 0, &mut tree.metadatas);
            let moved = frame(tree, &[], &[]);
            assert_eq!(drawing(&moved), [(0, zero), (1, zero), (2, translated)]);

            for (z, order) in [(1.0, [2, 1]), (0.0, [1, 2]), (-1.0, [1, 2]), (0.5, [2, 1])] {
                tree.tree[first].get_mut().modifier =
                    crate::modifier::ModifierCapabilityExt::push_parent_value(
                        crate::Modifier::new(),
                        crate::modifier::ZIndex(z),
                    );
                tree.refresh_stacking(first);
                let stacked = frame(tree, &[], &[]);
                let drawn: Vec<_> = drawing(&stacked).iter().map(|one| one.0).collect();
                assert_eq!(drawn[1..], order);
            }
            tree.tree[first].get_mut().modifier = crate::Modifier::new();
            tree.refresh_stacking(first);

            root.append(wrapper, &mut tree.tree);
            tree.refresh_layout_children(root);
            let reordered_wrapper = frame(tree, &[], &[]);
            assert_eq!(
                drawing(&reordered_wrapper),
                [(0, zero), (2, translated), (1, zero)]
            );

            first.detach(&mut tree.tree);
            tree.refresh_layout_children(wrapper);
            tree.refresh_layout_children(root);
            let one_child = frame(tree, &[], &[first]);
            assert_eq!(drawing(&one_child), [(0, zero), (2, translated)]);

            root.append(first, &mut tree.tree);
            tree.refresh_layout_children(root);
            let reordered = frame(tree, &[first], &[]);
            assert_eq!(drawing(&reordered), [(0, zero), (2, translated), (1, zero)]);

            let offset = PxPosition::new(Px(4), Px(0));
            tree.metadatas.entry_or_default(first).fragment.ops_mut()[0].position_override =
                Some(offset);
            let repainted = frame(tree, &[first], &[]);
            assert_eq!(
                repainted.damage_since(Some(&reordered)),
                Some(PxRect::new(Px::ZERO, Px::ZERO, Px(20), Px(16)))
            );
            assert_eq!(
                drawing(&repainted),
                [(0, zero), (2, translated), (1, offset)]
            );

            tree.metadatas.remove(&first);
            first.remove_subtree(&mut tree.tree);
            let replacement = tree
                .tree
                .new_node(ComponentNode::new("replacement", NodeRole::Layout));
            root.append(replacement, &mut tree.tree);
            tree.refresh_layout_children(root);
            let metadata = tree.metadatas.entry_or_default(replacement);
            metadata.computed_data = Some(ComputedData {
                width: Px(16),
                height: Px(16),
            });
            metadata.rel_position = Some(zero);
            metadata.fragment.push_draw_command(Marker(3));
            assert!(tree.metadatas.remove(&first).is_none());
            let recycled = frame(tree, &[replacement], &[first]);
            assert_eq!(drawing(&recycled), [(0, zero), (2, translated), (3, zero)]);

            let mut builder = RenderGraphBuilder::new();
            previous_root.emit(&mut builder, None);
            assert_eq!(
                drawing(&builder.finish()),
                [(0, zero), (1, zero), (2, zero)]
            );
        });
    }
}
