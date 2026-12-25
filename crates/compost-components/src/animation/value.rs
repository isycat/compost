//! Values that move to where they are set.
//!
//! ## Usage
//!
//! Follow a target with [`animate_float_as_state`] and its siblings, or drive an
//! [`Animatable`] step by step from a launched task.

use std::time::Duration;

use compost_ui::{Color, Dp, State, launch, remember, time::Instant, with_frame_time};

use super::{
    color_motion::{color_vector, vector_color},
    material_motion::{Easing, Scalar, Spec},
};

/// How a value moves to its target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimationSpec {
    /// At the next frame.
    Snap,
    /// In a set time.
    Tween {
        /// How long it takes.
        duration: Duration,
        /// How long it waits first.
        delay: Duration,
        /// How it speeds up and slows down.
        easing: Easing,
    },
    /// On a spring, which keeps the speed it had where its target changes on the way.
    Spring {
        /// Below 1 it goes past its target before it rests, and at 1 it doesn't.
        damping_ratio: f64,
        /// The higher, the faster.
        stiffness: f64,
    },
}

impl AnimationSpec {
    /// The stiffness of a spring that is neither fast nor slow.
    pub const STIFFNESS_MEDIUM: f64 = 1500.0;
    /// A slower spring's stiffness.
    pub const STIFFNESS_MEDIUM_LOW: f64 = 400.0;

    /// In `millis` milliseconds along [`Easing::FastOutSlowIn`].
    pub const fn tween(millis: u64) -> Self {
        Self::Tween {
            duration: Duration::from_millis(millis),
            delay: Duration::ZERO,
            easing: Easing::FastOutSlowIn,
        }
    }

    /// On a spring.
    pub const fn spring(damping_ratio: f64, stiffness: f64) -> Self {
        Self::Spring {
            damping_ratio,
            stiffness,
        }
    }

    /// A tween along `easing`; any other is as it was.
    pub const fn easing(self, along: Easing) -> Self {
        match self {
            Self::Tween {
                duration, delay, ..
            } => Self::Tween {
                duration,
                delay,
                easing: along,
            },
            other => other,
        }
    }

    pub(crate) fn within(self, threshold: f64) -> Spec {
        match self {
            Self::Snap => Spec::Tween {
                delay: Duration::ZERO,
                duration: Duration::ZERO,
                easing: Easing::Linear,
            },
            Self::Tween {
                duration,
                delay,
                easing,
            } => Spec::Tween {
                delay,
                duration,
                easing,
            },
            Self::Spring {
                damping_ratio,
                stiffness,
            } => Spec::Spring {
                stiffness,
                damping: damping_ratio,
                threshold,
            },
        }
    }
}

/// A spring without bounce.
impl Default for AnimationSpec {
    fn default() -> Self {
        Self::spring(1.0, Self::STIFFNESS_MEDIUM)
    }
}

/// What an [`Animatable`] can move.
pub trait AnimatedValue: Copy + PartialEq + 'static {
    /// How near its target a spring counts as there.
    const THRESHOLD: f64;

    /// The numbers that move, the rest left at 0.
    fn to_vector(self) -> [f64; 4];

    /// The value that [`to_vector`](Self::to_vector) gave.
    fn from_vector(vector: [f64; 4]) -> Self;
}

impl AnimatedValue for f32 {
    const THRESHOLD: f64 = 0.01;

    fn to_vector(self) -> [f64; 4] {
        [f64::from(self), 0.0, 0.0, 0.0]
    }

    fn from_vector(vector: [f64; 4]) -> Self {
        vector[0] as f32
    }
}

impl AnimatedValue for Dp {
    const THRESHOLD: f64 = 0.1;

    fn to_vector(self) -> [f64; 4] {
        [self.0, 0.0, 0.0, 0.0]
    }

    fn from_vector(vector: [f64; 4]) -> Self {
        Self(vector[0])
    }
}

/// A position in pixels.
impl AnimatedValue for [f32; 2] {
    const THRESHOLD: f64 = 0.5;

    fn to_vector(self) -> [f64; 4] {
        [f64::from(self[0]), f64::from(self[1]), 0.0, 0.0]
    }

    fn from_vector(vector: [f64; 4]) -> Self {
        [vector[0] as f32, vector[1] as f32]
    }
}

/// It moves through Oklab, by equal steps to the eye.
impl AnimatedValue for Color {
    const THRESHOLD: f64 = 0.01;

    fn to_vector(self) -> [f64; 4] {
        color_vector(self)
    }

    fn from_vector(vector: [f64; 4]) -> Self {
        vector_color(vector)
    }
}

struct Moving<V> {
    channels: [Scalar; 4],
    value: V,
    target: V,
    /// Tells a run that a later one has taken its place.
    run: u64,
}

impl<V: AnimatedValue> Moving<V> {
    fn rests(&mut self, at: V) {
        self.channels = at.to_vector().map(Scalar::new);
        self.value = at;
        self.target = at;
    }

    fn starts(&mut self, target: V, spec: AnimationSpec, now: Instant) {
        let to = target.to_vector();
        for (channel, to) in self.channels.iter_mut().zip(to) {
            channel.start_to(to, spec.within(V::THRESHOLD), now);
        }
        self.target = target;
    }

    /// Moves to `now`, and answers whether it is there.
    fn arrives(&mut self, now: Instant) -> bool {
        for channel in &mut self.channels {
            channel.advance(now);
        }
        let there = !self.channels.iter().any(Scalar::is_animating);
        self.value = if there {
            self.target
        } else {
            V::from_vector(self.channels.map(|channel| channel.value))
        };
        there
    }
}

/// A value that a task moves with [`animate_to`](Self::animate_to), kept by
/// [`remember_animatable`]. Reading it follows it.
pub struct Animatable<V: AnimatedValue>(State<Moving<V>>);

impl<V: AnimatedValue> Clone for Animatable<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V: AnimatedValue> Copy for Animatable<V> {}

impl<V: AnimatedValue> PartialEq for Animatable<V> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<V: AnimatedValue> Animatable<V> {
    /// Where it is now.
    pub fn value(self) -> V {
        self.0.with(|moving| moving.value)
    }

    /// Where it goes, or rests.
    pub fn target(self) -> V {
        self.0.with(|moving| moving.target)
    }

    /// Puts it at `value` at once, and ends any run.
    pub fn snap_to(self, value: V) {
        self.0.with_mut(|moving| {
            moving.run += 1;
            moving.rests(value);
        });
    }

    /// Moves it to `target`, from where it is and at the speed it has, and ends as it is
    /// there or as another run takes its place.
    pub async fn animate_to(self, target: V, spec: AnimationSpec) {
        self.animate_to_with(target, spec, |_| {}).await;
    }

    /// [`animate_to`](Self::animate_to), telling `each` of the value at every frame.
    pub async fn animate_to_with(self, target: V, spec: AnimationSpec, each: impl Fn(V)) {
        let run = self.0.with_mut(|moving| {
            moving.run += 1;
            moving.run
        });
        let mut started = false;
        loop {
            let there = with_frame_time(|now| {
                self.0.with_mut(|moving| {
                    if moving.run != run {
                        return None;
                    }
                    if !started {
                        started = true;
                        moving.starts(target, spec, now);
                    }
                    Some((moving.arrives(now), moving.value))
                })
            })
            .await;
            let Some((there, value)) = there else {
                return;
            };
            each(value);
            if there {
                return;
            }
        }
    }
}

/// Keeps an [`Animatable`] that starts at `initial`.
pub fn remember_animatable<V: AnimatedValue>(initial: V) -> Animatable<V> {
    Animatable(remember(|| Moving {
        channels: initial.to_vector().map(Scalar::new),
        value: initial,
        target: initial,
        run: 0,
    }))
}

fn animate_as_state<V: AnimatedValue>(target: V, spec: AnimationSpec) -> Animatable<V> {
    let value = remember_animatable(target);
    launch(target.to_vector(), async move {
        if value.target() != target {
            value.animate_to(target, spec).await;
        }
    });
    value
}

/// A number that moves to `target` wherever that changes.
pub fn animate_float_as_state(target: f32, spec: AnimationSpec) -> Animatable<f32> {
    animate_as_state(target, spec)
}

/// A length that moves to `target` wherever that changes.
pub fn animate_dp_as_state(target: Dp, spec: AnimationSpec) -> Animatable<Dp> {
    animate_as_state(target, spec)
}

/// A color that moves to `target` wherever that changes, through Oklab.
pub fn animate_color_as_state(target: Color, spec: AnimationSpec) -> Animatable<Color> {
    animate_as_state(target, spec)
}

/// Motions that never end while they are shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfiniteTransition(());

/// Starts motions that never end.
pub fn remember_infinite_transition() -> InfiniteTransition {
    InfiniteTransition(())
}

impl InfiniteTransition {
    /// A number that goes from `from` to `to` by the tween `each`, over and over.
    /// With any other spec it stays at `to`.
    pub fn animate_float(self, from: f32, to: f32, each: AnimationSpec) -> State<f32> {
        let value = remember(|| from);
        launch((from, to, each), async move {
            let AnimationSpec::Tween {
                duration,
                delay,
                easing,
            } = each
            else {
                value.set_if_changed(to);
                return;
            };
            let whole = (delay + duration).as_secs_f64();
            if whole <= 0.0 {
                value.set_if_changed(to);
                return;
            }
            let started = with_frame_time(|now| now).await;
            loop {
                with_frame_time(|now| {
                    let gone = now.saturating_duration_since(started).as_secs_f64() % whole;
                    let progress = (gone - delay.as_secs_f64()).max(0.0) / duration.as_secs_f64();
                    let part = easing.transform(progress.min(1.0)) as f32;
                    value.set_if_changed(from + (to - from) * part);
                })
                .await;
            }
        });
        value
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_instant;
    use super::*;

    fn moving(from: f32) -> Moving<f32> {
        Moving {
            channels: from.to_vector().map(Scalar::new),
            value: from,
            target: from,
            run: 0,
        }
    }

    const MILLI: u64 = 1_000_000;

    #[test]
    fn a_loose_spring_goes_past_its_target_and_rests_on_it() {
        let mut value = moving(0.0);
        let spec = AnimationSpec::spring(0.6, AnimationSpec::STIFFNESS_MEDIUM_LOW);
        value.starts(1.0, spec, test_instant(0));
        let mut most = 0.0_f32;
        let mut there = false;
        for frame in 0..120 {
            there = value.arrives(test_instant(frame * 16 * MILLI));
            most = most.max(value.value);
        }
        assert!(most > 1.05, "{most}");
        assert!(there);
        assert_eq!(value.value, 1.0);
    }

    #[test]
    fn a_tween_takes_its_time_along_its_easing_and_a_snap_none() {
        let mut value = moving(10.0);
        value.starts(20.0, AnimationSpec::tween(200), test_instant(0));
        assert!(!value.arrives(test_instant(100 * MILLI)));
        assert!((value.value - 17.755).abs() < 0.01, "{}", value.value);
        assert!(value.arrives(test_instant(200 * MILLI)));
        value.starts(0.0, AnimationSpec::Snap, test_instant(300 * MILLI));
        assert!(value.arrives(test_instant(300 * MILLI)));
        assert_eq!(value.value, 0.0);
    }

    #[test]
    fn a_color_half_way_is_half_way_to_the_eye() {
        let half = Color::BLACK.lerp_oklab(Color::WHITE, 0.5);
        assert!((half.to_oklab()[0] - 0.5).abs() < 0.001);
        assert!((half.luminance() - 0.125).abs() < 0.001);
    }
}
