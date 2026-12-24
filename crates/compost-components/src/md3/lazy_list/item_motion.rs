use compost_ui::{Dp, Px, PxPosition, State, time::Instant, with_frame_time};

use crate::{animation::SpringValue, lazy_shared::LazyAxis, md3::scrollable::ScrollableController};

use super::{LazyListController, ListScrollGeometry};

const SEARCH_TARGET: Dp = Dp(2500.0);
const SEARCH_BOUND: Dp = Dp(1500.0);
const MIN_SEARCH: Dp = Dp(50.0);
const TELEPORT_ITEMS: usize = 100;

#[derive(Clone, Copy)]
pub(super) struct Request {
    pub(super) index: usize,
    pub(super) offset: Dp,
    pub(super) sequence: u64,
    pub(super) viewport_revision: Option<u64>,
}

struct Motion {
    previous_frame: Option<Instant>,
    spring: SpringValue,
    visible_destination: Option<(f32, f32)>,
    segments: usize,
    searching: bool,
}

impl Motion {
    fn new() -> Self {
        Self {
            previous_frame: None,
            spring: spring(0.0),
            visible_destination: None,
            segments: 0,
            searching: false,
        }
    }

    fn start_segment(&mut self, distance: f32) {
        self.spring = spring(self.spring.velocity());
        self.spring.set_target(distance);
    }
}

fn spring(velocity: f32) -> SpringValue {
    SpringValue::spring(0.0, 1500.0_f32.sqrt(), 1.0).with_velocity(velocity)
}

pub(super) async fn animate(
    controller: State<LazyListController>,
    viewport: State<ScrollableController>,
    request: Request,
) {
    let mut motion = Motion::new();
    let mut revision = request.viewport_revision;
    loop {
        let running = with_frame_time(|now| {
            let current = viewport.with(ScrollableController::scroll_revision);
            if *revision.get_or_insert(current) != current {
                return false;
            }
            step(controller, viewport, request, &mut motion, now)
        })
        .await;
        if !running {
            break;
        }
    }
    if controller.with(|list| {
        list.item_motion
            .is_some_and(|active| active.sequence == request.sequence)
    }) {
        controller.with_mut(|list| list.item_motion = None);
    }
}

fn step(
    controller: State<LazyListController>,
    viewport: State<ScrollableController>,
    request: Request,
    motion: &mut Motion,
    now: Instant,
) -> bool {
    let Some(geometry) = controller.with(|list| {
        (list
            .item_motion
            .is_some_and(|active| active.sequence == request.sequence)
            && request.index < list.item_count())
        .then_some(list.geometry)
        .flatten()
    }) else {
        return false;
    };
    let (position, extent, viewport_span) = viewport.with(|scroll| {
        let position = scroll.child_position();
        (
            match geometry.axis {
                LazyAxis::Horizontal => -position.x,
                LazyAxis::Vertical => -position.y,
            },
            geometry.axis.main(&scroll.scroll_extent()).to_f32(),
            geometry.axis.main(&scroll.visible_size()),
        )
    });
    if viewport_span <= Px::ZERO {
        return true;
    }
    let dt = motion.previous_frame.replace(now).map_or(0.0, |previous| {
        now.saturating_duration_since(previous).as_secs_f32()
    });
    let (first, last, desired) = controller.with(|list| {
        let cache = &list.cache;
        let offset = Px(position as i32) - geometry.padding;
        let index_at = |offset: Px| {
            cache.index_for_offset(
                offset.max(Px::ZERO),
                geometry.estimated_main,
                geometry.spacing,
            )
        };
        (
            index_at(offset),
            index_at(offset + viewport_span - Px(1)),
            (item_offset(list, geometry, request.index) - request.offset.to_px())
                .to_f32()
                .clamp(0.0, extent),
        )
    });
    let distance = desired - position;
    if distance.abs() <= 0.5 {
        controller.with_mut(|list| list.scroll_to_item(request.index, request.offset));
        return false;
    }

    if (first..=last).contains(&request.index) {
        let destination = (desired, extent);
        if motion.visible_destination != Some(destination) {
            motion.start_segment(distance);
            motion.visible_destination = Some(destination);
        }
        motion.searching = false;
    } else {
        motion.visible_destination = None;
        if !motion.searching
            || motion.spring.value().abs() >= SEARCH_BOUND.to_px().to_f32()
            || motion.spring.is_idle()
            || motion.spring.target().signum() != distance.signum()
        {
            let forward = request.index > last;
            let edge = if forward { last } else { first };
            if motion.segments >= 2 && edge.abs_diff(request.index) > TELEPORT_ITEMS {
                let nearby = if forward {
                    request.index - TELEPORT_ITEMS
                } else {
                    request.index + TELEPORT_ITEMS
                };
                let next = controller.with(|list| item_offset(list, geometry, nearby).to_f32());
                set_position(viewport, geometry.axis, next.clamp(0.0, extent));
                motion.searching = false;
                motion.segments = 0;
                return true;
            }
            let estimate = controller.with(|list| {
                estimate_search_distance(list, geometry, first, last, position, request)
            });
            let travel = estimate
                .abs()
                .clamp(MIN_SEARCH.to_px().to_f32(), SEARCH_TARGET.to_px().to_f32());
            motion.start_segment(travel.copysign(distance));
            motion.searching = true;
            motion.segments += 1;
        }
    }

    let previous = motion.spring.value();
    let target = motion.spring.target();
    let segment = motion
        .spring
        .tick(dt)
        .clamp(target.min(0.0), target.max(0.0));
    let delta = segment - previous.clamp(target.min(0.0), target.max(0.0));
    let next = position + delta.clamp(distance.min(0.0), distance.max(0.0));
    set_position(viewport, geometry.axis, next.clamp(0.0, extent));
    true
}

fn item_offset(list: &LazyListController, geometry: ListScrollGeometry, index: usize) -> Px {
    list.cache
        .offset_for(index, geometry.estimated_main, geometry.spacing)
        + geometry.padding
}

fn estimate_search_distance(
    list: &LazyListController,
    geometry: ListScrollGeometry,
    first: usize,
    last: usize,
    position: f32,
    request: Request,
) -> f32 {
    let (sum, measured) = (first..=last)
        .filter_map(|index| list.cache.measurement(index))
        .fold((0_i64, 0), |(sum, count), size| {
            (sum + i64::from(size.0), count + 1)
        });
    let average = if measured == 0 {
        geometry.estimated_main.to_f32()
    } else {
        (sum / measured) as f32
    } + geometry.spacing.to_f32();
    let item_delta = request.index.abs_diff(first) as f32;
    let item_delta = if request.index < first {
        -item_delta
    } else {
        item_delta
    };
    let first_offset = position - item_offset(list, geometry, first).to_f32();
    average * item_delta - first_offset - request.offset.to_px().to_f32()
}

fn set_position(viewport: State<ScrollableController>, axis: LazyAxis, offset: f32) {
    let position = match axis {
        LazyAxis::Horizontal => PxPosition::from_f32_xy(-offset, 0.0),
        LazyAxis::Vertical => PxPosition::from_f32_xy(0.0, -offset),
    };
    if viewport.with(|scroll| scroll.child_position()) != position {
        viewport.with_mut(|scroll| scroll.set_motion_position(position));
    }
}
