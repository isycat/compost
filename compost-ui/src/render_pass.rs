//! Render pass planning

use std::ops::Range;

use smallvec::SmallVec;

use crate::{
    Px, PxPosition, PxRect,
    render::{Command, ComputeCommand, DrawCommand, DrawRegion, SampleRegion, SceneBlendSpace},
    render_graph::{DrawGeometry, RenderGraphOp},
};

#[derive(Default)]
pub(crate) struct RenderPassGraph<'a> {
    passes: Vec<RenderPassPlan>,
    draws: Vec<DrawOrClip<'a>>,
    computes: Vec<ComputePlanItem<'a>>,
}

impl<'a> RenderPassGraph<'a> {
    pub(crate) fn build<C: std::borrow::Borrow<Command> + 'a>(
        ops: impl IntoIterator<Item = &'a RenderGraphOp<C>>,
        mut texture_size: wgpu::Extent3d,
        blend_space: SceneBlendSpace,
        partial_damage: Option<PxRect>,
    ) -> Self {
        let whole = PxRect::new(
            Px::ZERO,
            Px::ZERO,
            Px(texture_size.width as i32),
            Px(texture_size.height as i32),
        );
        let ops = ops.into_iter();
        let mut passes = Vec::new();
        let mut draws = Vec::with_capacity(ops.size_hint().0);
        let mut computes = Vec::new();
        let mut draw_builder = DrawPassBuilder::default();
        let mut compute_start = 0usize;

        let mut hidden_layer_depth = 0usize;
        let mut target_sizes = SmallVec::<[wgpu::Extent3d; 4]>::new();
        for op in ops {
            let RenderGraphOp {
                command,
                geometry,
                type_id,
                ..
            } = op;
            let command = command.borrow();
            let (geometry, type_id) = (*geometry, *type_id);
            let window_damage = partial_damage.filter(|_| target_sizes.is_empty());

            if hidden_layer_depth > 0 {
                match command {
                    Command::AlphaMaskPush(_) => hidden_layer_depth += 1,
                    Command::AlphaMaskPop => hidden_layer_depth -= 1,
                    _ => {}
                }
                continue;
            }
            if let Command::AlphaMaskPush(mask) = command
                && (matches!(mask, crate::render::AlphaMask::Uniform(value) if *value <= 0.0)
                    || window_damage.is_some_and(|damage| {
                        crate::render_graph::layer_output_bounds(*mask, geometry)
                            .intersection(&damage)
                            .is_none()
                    }))
            {
                hidden_layer_depth = 1;
                continue;
            }

            match command {
                Command::Draw(cmd) => {
                    let draw_rect = extract_draw_rect(cmd.draw_region(), geometry, texture_size);
                    if window_damage.is_some_and(|damage| draw_rect.intersection(&damage).is_none())
                    {
                        continue;
                    }
                    flush_compute_pass(&mut passes, &computes, &mut compute_start);

                    let sampling_rect = cmd
                        .sample_region_in(blend_space)
                        .map(|region| extract_sampling_rect(Some(region), geometry, texture_size));
                    let reads_scene = sampling_rect.is_some();
                    if (draw_builder.reads_scene != reads_scene && draws.len() > draw_builder.start)
                        || should_start_new_pass(
                            draw_builder.last_draw_reads_scene,
                            sampling_rect,
                            &draw_builder.sampling_rects,
                        )
                    {
                        flush_draw_pass(&mut passes, &draws, &mut draw_builder);
                    }
                    draw_builder.reads_scene |= reads_scene;
                    draw_builder.last_draw_reads_scene = Some(reads_scene);
                    if let Some(rect) = sampling_rect {
                        draw_builder.sampling_rects.push(rect);
                    }
                    draws.push(DrawOrClip::Draw(DrawCommandWithMetadata {
                        command: cmd.as_ref(),
                        type_id,
                        geometry,
                        draw_rect,
                    }));
                }
                Command::Compute(cmd) => {
                    flush_draw_pass(&mut passes, &draws, &mut draw_builder);
                    if computes[compute_start..]
                        .last()
                        .is_some_and(|last: &ComputePlanItem<'_>| {
                            last.command.reads_kept_scene() != cmd.reads_kept_scene()
                        })
                    {
                        flush_compute_pass(&mut passes, &computes, &mut compute_start);
                    }
                    let sampling_rect =
                        extract_sampling_rect(Some(cmd.barrier()), geometry, texture_size);
                    let target_rect = extract_target_rect(geometry, texture_size);
                    computes.push(ComputePlanItem {
                        command: cmd.as_ref(),
                        geometry,
                        target_rect,
                        sampling_rect,
                    });
                }
                Command::KeepScene => {
                    flush_compute_pass(&mut passes, &computes, &mut compute_start);
                    flush_draw_pass(&mut passes, &draws, &mut draw_builder);
                    passes.push(RenderPassPlan::KeepScene);
                }
                Command::PlatformView(_) => {
                    flush_compute_pass(&mut passes, &computes, &mut compute_start);
                    flush_draw_pass(&mut passes, &draws, &mut draw_builder);
                }
                Command::AlphaMaskPush(stops) => {
                    flush_compute_pass(&mut passes, &computes, &mut compute_start);
                    flush_draw_pass(&mut passes, &draws, &mut draw_builder);
                    passes.push(RenderPassPlan::AlphaMaskPush(geometry, *stops, None));
                    target_sizes.push(texture_size);
                    if *stops == crate::render::AlphaMask::Transformed {
                        texture_size.width = geometry.local_size.width.positive().max(1);
                        texture_size.height = geometry.local_size.height.positive().max(1);
                    }
                }
                Command::AlphaMaskPop => {
                    flush_compute_pass(&mut passes, &computes, &mut compute_start);
                    flush_draw_pass(&mut passes, &draws, &mut draw_builder);
                    passes.push(RenderPassPlan::AlphaMaskPop);
                    if let Some(parent) = target_sizes.pop() {
                        texture_size = parent;
                    }
                }
                Command::ClipPush(_) | Command::ShapeClipPush(_) | Command::ClipPop => {
                    flush_compute_pass(&mut passes, &computes, &mut compute_start);
                    let clip = match command {
                        Command::ClipPush(rect) => ClipOps::Push(*rect),
                        Command::ShapeClipPush(region) => ClipOps::ShapePush {
                            region: *region,
                            index: 0,
                            viewport: [texture_size.width as f32, texture_size.height as f32],
                        },
                        Command::ClipPop => {
                            if matches!(
                                draws[draw_builder.start..].last(),
                                Some(DrawOrClip::Clip(
                                    ClipOps::Push(_) | ClipOps::ShapePush { .. }
                                ))
                            ) {
                                draws.pop();
                                continue;
                            }
                            fold_circular_clip(&mut draws[draw_builder.start..]);
                            ClipOps::Pop
                        }
                        _ => unreachable!(),
                    };
                    draws.push(DrawOrClip::Clip(clip));
                }
            }
        }

        flush_draw_pass(&mut passes, &draws, &mut draw_builder);
        flush_compute_pass(&mut passes, &computes, &mut compute_start);
        drop_unread_keeps(&mut passes, &computes);
        confine_layers(&mut passes, &mut draws, whole);

        Self {
            passes,
            draws,
            computes,
        }
    }

    #[cfg(any(test, all(feature = "profiling", not(target_arch = "wasm32"))))]
    pub(crate) fn passes(&self) -> &[RenderPassPlan] {
        &self.passes
    }

    pub(crate) fn draws(&self) -> &[DrawOrClip<'a>] {
        &self.draws
    }

    pub(crate) fn draws_mut(&mut self) -> &mut [DrawOrClip<'a>] {
        &mut self.draws
    }

    pub(crate) fn computes(&self) -> &[ComputePlanItem<'a>] {
        &self.computes
    }

    pub(crate) fn iter_passes(&self) -> impl Iterator<Item = RenderPassRef<'_, 'a>> {
        self.passes.iter().map(|pass| match pass {
            RenderPassPlan::Draw { draws, reads_scene } => RenderPassRef::Draw {
                draws: &self.draws[draws.clone()],
                reads_scene: *reads_scene,
            },
            RenderPassPlan::Compute(range) => RenderPassRef::Compute(&self.computes[range.clone()]),
            RenderPassPlan::AlphaMaskPush(geometry, stops, region) => {
                RenderPassRef::AlphaMaskPush(*geometry, *stops, *region)
            }
            RenderPassPlan::AlphaMaskPop => RenderPassRef::AlphaMaskPop,
            RenderPassPlan::KeepScene => RenderPassRef::KeepScene,
        })
    }

    #[cfg(test)]
    pub(crate) fn pass_draws(&self, draws: Range<usize>) -> &[DrawOrClip<'a>] {
        &self.draws[draws]
    }
}

#[derive(Clone, Copy)]
pub(crate) enum RenderPassRef<'p, 'a> {
    Draw {
        draws: &'p [DrawOrClip<'a>],
        reads_scene: bool,
    },
    Compute(&'p [ComputePlanItem<'a>]),
    AlphaMaskPush(DrawGeometry, crate::render::AlphaMask, Option<PxRect>),
    AlphaMaskPop,
    KeepScene,
}

pub(crate) enum RenderPassPlan {
    /// Draws into the scene; `reads_scene` passes sample the scene first.
    Draw {
        draws: Range<usize>,
        reads_scene: bool,
    },
    /// Filters the scene for the draws that sample it next.
    Compute(Range<usize>),
    /// Begins a layer. With a region of what it stands in, it holds only that and has its origin there.
    AlphaMaskPush(DrawGeometry, crate::render::AlphaMask, Option<PxRect>),
    AlphaMaskPop,
    /// Keeps the scene as it is for computes that read it from there.
    KeepScene,
}

/// Leaves out the keeps that no compute reads, with the layers made for them, and joins the
/// draws they parted.
fn drop_unread_keeps(passes: &mut Vec<RenderPassPlan>, computes: &[ComputePlanItem<'_>]) {
    let mut read = false;
    let mut kept = Vec::with_capacity(passes.len());
    // Where the end of each layer around stands in `kept`, and whether what is kept in it is read.
    let mut layers = Vec::new();
    for pass in passes.drain(..).rev() {
        match &pass {
            RenderPassPlan::Compute(range) => {
                read |= computes[range.clone()]
                    .iter()
                    .any(|item| item.command.reads_kept_scene());
            }
            RenderPassPlan::KeepScene => {
                if !std::mem::take(&mut read) {
                    continue;
                }
                if let Some((_, is_read)) = layers.last_mut() {
                    *is_read = true;
                }
            }
            RenderPassPlan::AlphaMaskPop => layers.push((kept.len(), false)),
            RenderPassPlan::AlphaMaskPush(_, mask, _) => {
                let layer = layers.pop();
                if let Some((end, false)) = layer
                    && *mask == crate::render::AlphaMask::Kept
                {
                    kept.remove(end);
                    continue;
                }
            }
            _ => {}
        }
        kept.push(pass);
    }
    for pass in kept.into_iter().rev() {
        if let (
            Some(RenderPassPlan::Draw {
                draws: before,
                reads_scene: false,
            }),
            RenderPassPlan::Draw {
                draws,
                reads_scene: false,
            },
        ) = (passes.last_mut(), &pass)
            && before.end == draws.start
        {
            before.end = draws.end;
            continue;
        }
        passes.push(pass);
    }
}

/// Gives each layer a space of its own that holds no more than it shows, where nothing in it samples what is drawn there.
fn confine_layers(passes: &mut [RenderPassPlan], draws: &mut [DrawOrClip<'_>], whole: PxRect) {
    let mut open = Vec::new();
    let mut samples_itself = vec![false; passes.len()];
    for (index, pass) in passes.iter().enumerate() {
        match pass {
            RenderPassPlan::AlphaMaskPush(..) => open.push(index),
            RenderPassPlan::AlphaMaskPop => {
                open.pop();
            }
            RenderPassPlan::Compute(_)
            | RenderPassPlan::KeepScene
            | RenderPassPlan::Draw {
                reads_scene: true, ..
            } => {
                for &layer in &open {
                    samples_itself[layer] = true;
                }
            }
            RenderPassPlan::Draw { .. } => {}
        }
    }
    // Each layer's own origin in the space its content was recorded in, and what it holds of its own space.
    let mut spaces = vec![(PxPosition::ZERO, whole)];
    for (pass, samples_itself) in passes.iter_mut().zip(samples_itself) {
        let &(origin, held) = spaces.last().expect("the window's own space");
        match pass {
            RenderPassPlan::AlphaMaskPush(geometry, mask, region) => {
                use crate::render::AlphaMask;
                geometry.local_to_window = geometry.local_to_window.seen_from(origin);
                let size = |width: Px, height: Px| PxRect::new(Px::ZERO, Px::ZERO, width, height);
                spaces.push(match mask {
                    AlphaMask::Transformed => {
                        let local = geometry.local_size;
                        let one = Px(1);
                        (
                            PxPosition::ZERO,
                            size(local.width.max(one), local.height.max(one)),
                        )
                    }
                    AlphaMask::Uniform(_) | AlphaMask::Vertical(_) | AlphaMask::VerticalRamp(_)
                        if !samples_itself =>
                    {
                        let shown = (geometry.window_bounds().outward().intersection(&held))
                            .filter(|shown| shown.width > Px::ZERO && shown.height > Px::ZERO)
                            .unwrap_or(size(Px(1), Px(1)));
                        *region = Some(shown);
                        let corner = PxPosition::new(shown.x, shown.y);
                        (origin + corner, size(shown.width, shown.height))
                    }
                    _ => (origin, held),
                });
            }
            RenderPassPlan::AlphaMaskPop => {
                spaces.pop();
            }
            RenderPassPlan::Draw { draws: range, .. } if spaces.len() > 1 => {
                for op in &mut draws[range.clone()] {
                    op.move_to(origin, held);
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct DrawPassBuilder {
    start: usize,
    sampling_rects: SmallVec<[PxRect; 16]>,
    reads_scene: bool,
    last_draw_reads_scene: Option<bool>,
}

pub(crate) struct ComputePlanItem<'a> {
    pub(crate) command: &'a dyn ComputeCommand,
    pub(crate) geometry: DrawGeometry,
    pub(crate) target_rect: PxRect,
    pub(crate) sampling_rect: PxRect,
}

pub(crate) struct DrawCommandWithMetadata<'a> {
    pub(crate) command: &'a dyn DrawCommand,
    pub(crate) type_id: std::any::TypeId,
    pub(crate) geometry: DrawGeometry,
    pub(crate) draw_rect: PxRect,
}

pub(crate) enum DrawOrClip<'a> {
    Draw(DrawCommandWithMetadata<'a>),
    Clip(ClipOps),
}

pub(crate) enum ClipOps {
    Push(PxRect),
    CircularPush(PxRect, crate::render::CircularClip),
    ShapePush {
        region: crate::render::ClipRegion,
        index: u32,
        viewport: [f32; 2],
    },
    Pop,
}

impl DrawOrClip<'_> {
    /// Moves this into a space of the size of `held` whose origin stands at `origin` of its own.
    fn move_to(&mut self, origin: PxPosition, held: PxRect) {
        let moved = |rect: PxRect| PxRect {
            x: rect.x - Px(origin.x as i32),
            y: rect.y - Px(origin.y as i32),
            ..rect
        };
        match self {
            Self::Draw(draw) => {
                draw.geometry.local_to_window = draw.geometry.local_to_window.seen_from(origin);
                draw.draw_rect = moved(draw.draw_rect);
            }
            Self::Clip(ClipOps::Push(rect)) => *rect = moved(*rect),
            Self::Clip(ClipOps::CircularPush(rect, clip)) => {
                *rect = moved(*rect);
                let [left, top, right, bottom] = clip.inner_rect;
                clip.inner_rect = [
                    left - origin.x,
                    top - origin.y,
                    right - origin.x,
                    bottom - origin.y,
                ];
            }
            Self::Clip(ClipOps::ShapePush {
                region, viewport, ..
            }) => {
                region.position = region.position - origin;
                *viewport = [held.width.to_f32(), held.height.to_f32()];
            }
            Self::Clip(ClipOps::Pop) => {}
        }
    }
}

fn fold_circular_clip(pass: &mut [DrawOrClip<'_>]) {
    let mut rectangles = 0;
    for (index, op) in pass.iter().enumerate().rev() {
        match op {
            DrawOrClip::Draw(_) => {}
            DrawOrClip::Clip(ClipOps::Pop) => rectangles += 1,
            DrawOrClip::Clip(ClipOps::Push(_)) if rectangles > 0 => rectangles -= 1,
            DrawOrClip::Clip(ClipOps::ShapePush { region, .. }) if rectangles == 0 => {
                let region = *region;
                let children = &pass[index + 1..];
                if let Some(clip) = region.circular_clip()
                    && !children.is_empty()
                    && children.iter().all(|op| match op {
                        DrawOrClip::Draw(d) => {
                            d.command.supports_circular_clip() || clip.fully_covers(d.draw_rect)
                        }
                        DrawOrClip::Clip(_) => true,
                    })
                {
                    pass[index] = DrawOrClip::Clip(ClipOps::CircularPush(region.bounds(), clip));
                }
                return;
            }
            DrawOrClip::Clip(_) => return,
        }
    }
}

fn clamp_rect_to_texture(rect: PxRect, texture_size: wgpu::Extent3d) -> PxRect {
    rect.intersection(&PxRect::new(
        Px::ZERO,
        Px::ZERO,
        Px(texture_size.width as i32),
        Px(texture_size.height as i32),
    ))
    .unwrap_or(PxRect::ZERO)
}

fn extract_sampling_rect(
    barrier: Option<SampleRegion>,
    geometry: DrawGeometry,
    texture_size: wgpu::Extent3d,
) -> PxRect {
    match barrier {
        Some(SampleRegion::Global) => PxRect {
            x: Px(0),
            y: Px(0),
            width: Px(texture_size.width as i32),
            height: Px(texture_size.height as i32),
        },
        Some(SampleRegion::PaddedLocal(sampling)) => clamp_rect_to_texture(
            geometry.padded_window_bounds(sampling).outward(),
            texture_size,
        ),
        Some(SampleRegion::Absolute(rect)) => clamp_rect_to_texture(rect, texture_size),
        None => extract_target_rect(geometry, texture_size),
    }
}

fn extract_draw_rect(
    region: DrawRegion,
    geometry: DrawGeometry,
    texture_size: wgpu::Extent3d,
) -> PxRect {
    match region {
        DrawRegion::Global => PxRect {
            x: Px(0),
            y: Px(0),
            width: Px(texture_size.width as i32),
            height: Px(texture_size.height as i32),
        },
        DrawRegion::PaddedLocal(padding) => clamp_rect_to_texture(
            geometry.padded_window_bounds(padding).outward(),
            texture_size,
        ),
        DrawRegion::Absolute(rect) => clamp_rect_to_texture(rect, texture_size),
    }
}

fn extract_target_rect(geometry: DrawGeometry, texture_size: wgpu::Extent3d) -> PxRect {
    clamp_rect_to_texture(geometry.window_bounds().outward(), texture_size)
}

#[cfg(test)]
mod tests {
    use crate::{PxPosition, PxSize};

    use super::*;

    #[derive(Clone)]
    struct ProbeDraw(bool);

    impl DrawCommand for ProbeDraw {
        fn sample_region(&self) -> Option<SampleRegion> {
            self.0
                .then_some(SampleRegion::PaddedLocal(crate::render::PaddingRect::ZERO))
        }
        fn apply_opacity(&mut self, _: f32) {}
    }

    fn op(command: Command, sequence_index: usize, x: i32) -> RenderGraphOp {
        RenderGraphOp {
            command,
            type_id: std::any::TypeId::of::<ProbeDraw>(),
            geometry: DrawGeometry::from_position_size(
                PxPosition::new(Px(x), Px(0)),
                PxSize::new(Px(10), Px(10)),
            ),
            opacity: 1.0,
            sequence_index,
        }
    }

    #[test]
    fn alpha_mask_boundaries_split_otherwise_batchable_draws() {
        let target = wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        };
        let ops = [
            op(Command::Draw(Box::new(ProbeDraw(false))), 0, 0),
            op(
                Command::AlphaMaskPush(crate::render::AlphaMask::Vertical([0.2, 0.9])),
                1,
                10,
            ),
            op(Command::Draw(Box::new(ProbeDraw(false))), 2, 10),
            op(Command::AlphaMaskPop, 3, 10),
            op(Command::Draw(Box::new(ProbeDraw(false))), 4, 20),
        ];
        let plan = RenderPassGraph::build(&ops, target, SceneBlendSpace::Linear, None);
        let passes = plan.passes();
        let [
            RenderPassPlan::Draw { draws: before, .. },
            RenderPassPlan::AlphaMaskPush(geometry, stops, region),
            RenderPassPlan::Draw { draws: inside, .. },
            RenderPassPlan::AlphaMaskPop,
            RenderPassPlan::Draw { draws: after, .. },
        ] = passes
        else {
            panic!("the masked subtree must have its own draw pass");
        };
        assert_eq!(
            (*geometry, *stops),
            (
                ops[1].geometry,
                crate::render::AlphaMask::Vertical([0.2, 0.9])
            )
        );
        assert_eq!([before.len(), inside.len(), after.len()], [1, 1, 1]);
        let room = geometry.window_bounds().outward();
        assert_eq!(*region, Some(room), "a layer holds no more than it shows");
        let [DrawOrClip::Draw(draw)] = plan.pass_draws(inside.clone()) else {
            panic!("one draw");
        };
        assert_eq!(draw.geometry.window_origin(), PxPosition::ZERO);
    }

    #[test]
    fn clip_state_preserves_sampled_draw_batching() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let target = wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        };
        let ops = vec![
            op(Command::Draw(Box::new(ProbeDraw(true))), 0, 0),
            op(
                Command::ClipPush(PxRect::new(Px(0), Px(0), Px(100), Px(100))),
                1,
                0,
            ),
            op(Command::Draw(Box::new(ProbeDraw(true))), 2, 50),
            op(Command::ClipPop, 3, 0),
        ];
        let plan = RenderPassGraph::build(&ops, target, SceneBlendSpace::Linear, None);
        assert_eq!(
            plan.passes().len(),
            1,
            "clip state must not split nonoverlapping scene samples"
        );
        let RenderPassPlan::Draw { draws, .. } = &plan.passes()[0] else {
            panic!("draw pass");
        };
        assert_eq!(plan.pass_draws(draws.clone()).len(), 4);
    }

    #[test]
    fn window_damage_keeps_the_complete_source_of_an_intersecting_rotated_layer() {
        let target = wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        };
        let layer = || Command::AlphaMaskPush(crate::render::AlphaMask::Transformed);
        let ops = [
            op(layer(), 0, 10),
            op(Command::Draw(Box::new(ProbeDraw(false))), 1, 0),
            op(Command::AlphaMaskPop, 2, 10),
            op(layer(), 3, 70),
            op(Command::Draw(Box::new(ProbeDraw(false))), 4, 0),
            op(Command::AlphaMaskPop, 5, 70),
        ];
        let damage = PxRect::new(Px(72), Px(0), Px(2), Px(10));
        let plan = RenderPassGraph::build(&ops, target, SceneBlendSpace::Linear, Some(damage));
        let [
            RenderPassPlan::AlphaMaskPush(geometry, ..),
            RenderPassPlan::Draw { draws, .. },
            RenderPassPlan::AlphaMaskPop,
        ] = plan.passes()
        else {
            panic!("only the intersecting layer should be replayed");
        };
        assert_eq!(geometry.window_bounds().outward().x, Px(70));
        assert!(
            matches!(plan.pass_draws(draws.clone()), [DrawOrClip::Draw(draw)] if draw.draw_rect.x == Px::ZERO)
        );
    }

    #[test]
    fn partial_damage_keeps_clip_transitions_and_only_materializes_intersecting_draws() {
        let target = wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        };
        let damage = PxRect::new(Px(48), Px(0), Px(12), Px(10));
        let ellipse = crate::render::ClipRegion {
            position: PxPosition::new(Px::ZERO, Px::ZERO),
            size: [10.0, 10.0],
            shape: crate::render::ClipShape::Ellipse,
        };
        let ops = [
            op(Command::ClipPush(damage), 0, 0),
            op(Command::ShapeClipPush(ellipse), 1, 0),
            op(Command::Draw(Box::new(ProbeDraw(false))), 2, 0),
            op(Command::ClipPop, 3, 0),
            op(Command::Draw(Box::new(ProbeDraw(false))), 4, 50),
            op(Command::ClipPop, 5, 0),
        ];
        let plan = RenderPassGraph::build(&ops, target, SceneBlendSpace::Linear, Some(damage));
        let [RenderPassPlan::Draw { draws, .. }] = plan.passes() else {
            panic!("expected one draw pass");
        };
        assert!(matches!(
            plan.pass_draws(draws.clone()),
            [DrawOrClip::Clip(ClipOps::Push(rect)), DrawOrClip::Draw(draw), DrawOrClip::Clip(ClipOps::Pop)]
            if *rect == damage && draw.draw_rect.x == Px(50)
        ));
    }

    #[test]
    fn fractional_draw_and_sample_bounds_round_outwards() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let size = PxSize::new(Px(20), Px(10));
        let position = PxPosition::from_f32_xy(10.25, 10.75);
        let geometry = DrawGeometry::from_position_size(position, size);
        let target = wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        };
        let expected = PxRect::new(Px(10), Px(10), Px(21), Px(11));
        assert_eq!(
            extract_draw_rect(
                DrawRegion::PaddedLocal(crate::render::PaddingRect::ZERO),
                geometry,
                target
            ),
            expected
        );
        assert_eq!(
            extract_sampling_rect(
                Some(SampleRegion::PaddedLocal(crate::render::PaddingRect::ZERO)),
                geometry,
                target
            ),
            expected
        );
        assert_eq!(
            extract_target_rect(DrawGeometry::from_position_size(position, size), target),
            expected
        );
    }

    #[test]
    fn scaled_draw_plan_preserves_local_geometry_and_window_sampling_under_clips() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let geometry = DrawGeometry::new(
            PxSize::new(Px(240), Px(56)),
            crate::LocalToWindow::new(0.625, PxPosition::from_f32_xy(10.25, 20.5))
                .expect("test fixture provides from_f32_xy"),
        );
        let mut draw = op(Command::Draw(Box::new(ProbeDraw(true))), 1, 0);
        draw.geometry = geometry;
        let ops = [
            op(
                Command::ClipPush(PxRect::new(Px(12), Px(24), Px(4), Px(4))),
                0,
                0,
            ),
            draw,
        ];
        let plan = RenderPassGraph::build(
            &ops,
            wgpu::Extent3d {
                width: 400,
                height: 200,
                depth_or_array_layers: 1,
            },
            SceneBlendSpace::Linear,
            None,
        );
        let draws = || {
            plan.passes().iter().flat_map(|pass| match pass {
                RenderPassPlan::Draw { draws, .. } => plan.pass_draws(draws.clone()),
                _ => &[],
            })
        };
        assert!(draws().any(|command| {
            matches!(command, DrawOrClip::Clip(ClipOps::Push(rect)) if *rect == PxRect::new(Px(12), Px(24), Px(4), Px(4)))
        }));
        let draw = draws()
            .find_map(|command| match command {
                DrawOrClip::Draw(draw) => Some(draw),
                DrawOrClip::Clip(_) => None,
            })
            .expect("missing native draw");
        assert_eq!(draw.geometry, geometry);
        assert_eq!(draw.geometry.local_size, PxSize::new(Px(240), Px(56)));
        assert_eq!(draw.draw_rect, PxRect::new(Px(10), Px(20), Px(151), Px(36)));
        assert_eq!(
            extract_sampling_rect(
                Some(SampleRegion::uniform_padding_local(Px(4))),
                draw.geometry,
                wgpu::Extent3d {
                    width: 400,
                    height: 200,
                    depth_or_array_layers: 1
                },
            ),
            PxRect::new(Px(7), Px(18), Px(156), Px(40)),
            "sampling must scale local padding and remain independent of draw clipping"
        );
        let absolute = PxRect::new(Px(30), Px(40), Px(50), Px(60));
        assert_eq!(
            extract_sampling_rect(
                Some(SampleRegion::Absolute(absolute)),
                draw.geometry,
                wgpu::Extent3d {
                    width: 400,
                    height: 200,
                    depth_or_array_layers: 1
                },
            ),
            absolute
        );
    }

    #[test]
    fn negative_bounds_do_not_extend_the_opposite_edge() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let target = wgpu::Extent3d {
            width: 100,
            height: 100,
            depth_or_array_layers: 1,
        };
        assert_eq!(
            extract_target_rect(
                DrawGeometry::from_position_size(
                    PxPosition::from_f32_xy(-3.25, -2.5),
                    PxSize::new(Px(20), Px(10))
                ),
                target
            ),
            PxRect::new(Px(0), Px(0), Px(17), Px(8))
        );
        assert_eq!(
            clamp_rect_to_texture(PxRect::new(Px(-5), Px(-2), Px(20), Px(10)), target),
            PxRect::new(Px(0), Px(0), Px(15), Px(8))
        );
    }
}

fn should_start_new_pass(
    last_draw_reads_scene: Option<bool>,
    next_sampling_rect: Option<PxRect>,
    sampling_rects_in_pass: &[PxRect],
) -> bool {
    let (Some(last_draw_reads_scene), Some(next_sampling_rect)) =
        (last_draw_reads_scene, next_sampling_rect)
    else {
        return false;
    };
    // A sampling draw must see earlier draws, and sampled regions in one pass
    // must not overlap.
    !last_draw_reads_scene
        || !sampling_rects_in_pass
            .iter()
            .all(|rect| rect.is_orthogonal(&next_sampling_rect))
}

fn flush_draw_pass(
    passes: &mut Vec<RenderPassPlan>,
    draws: &[DrawOrClip<'_>],
    builder: &mut DrawPassBuilder,
) {
    if draws.len() > builder.start {
        passes.push(RenderPassPlan::Draw {
            draws: builder.start..draws.len(),
            reads_scene: builder.reads_scene,
        });
        builder.start = draws.len();
    }
    builder.sampling_rects.clear();
    builder.reads_scene = false;
    builder.last_draw_reads_scene = None;
}

fn flush_compute_pass(
    passes: &mut Vec<RenderPassPlan>,
    computes: &[ComputePlanItem<'_>],
    start: &mut usize,
) {
    if computes.len() > *start {
        passes.push(RenderPassPlan::Compute(*start..computes.len()));
        *start = computes.len();
    }
}
