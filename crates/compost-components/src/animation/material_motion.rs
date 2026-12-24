//! Analytic scalar motion for Material components.
//!
//! ## Usage
//!
//! Preserve motion timing and velocity across interrupted state changes.

use std::time::Duration;

use compost_ui::time::Instant;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Spec {
    Spatial,
    FastSpatial,
    ButtonGroupPress,
    Effects,
    FastEffects,
    Spring {
        stiffness: f64,
        damping: f64,
        threshold: f64,
    },
    VisibilitySpring {
        threshold: f64,
    },
    Tween {
        delay: Duration,
        duration: Duration,
        easing: Easing,
    },
    Removal,
}

impl Spec {
    fn spring(self) -> (f64, f64) {
        match self {
            Self::Spatial => (380.0, 0.8),
            Self::FastSpatial => (800.0, 0.6),
            Self::ButtonGroupPress => (1400.0, 0.9),
            Self::Effects => (1600.0, 1.0),
            Self::FastEffects => (3800.0, 1.0),
            Self::Spring {
                stiffness, damping, ..
            } => (stiffness, damping),
            Self::VisibilitySpring { .. } => (400.0, 1.0),
            Self::Tween { .. } | Self::Removal => unreachable!(),
        }
    }
}

/// How a tween's progress follows its time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Easing {
    /// At an even pace.
    Linear,
    /// Starts fast and slows down, for what moves within the screen.
    #[default]
    FastOutSlowIn,
    /// Starts at full speed and slows down, for what enters.
    LinearOutSlowIn,
    /// Speeds up to the end, for what leaves.
    FastOutLinearIn,
}

impl Easing {
    /// The eased part of the way at `progress`, 0 to 1.
    pub fn transform(self, progress: f64) -> f64 {
        match self {
            Self::Linear => progress,
            Self::FastOutSlowIn => f64::from(super::cubic_bezier_easing(
                progress as f32,
                0.4,
                0.0,
                0.2,
                1.0,
            )),
            Self::FastOutLinearIn => f64::from(super::cubic_bezier_easing(
                progress as f32,
                0.4,
                0.0,
                1.0,
                1.0,
            )),
            Self::LinearOutSlowIn => f64::from(super::cubic_bezier_easing(
                progress as f32,
                0.0,
                0.0,
                0.2,
                1.0,
            )),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Scalar {
    pub value: f64,
    pub velocity: f64,
    target: f64,
    origin: f64,
    origin_velocity: f64,
    start: Option<Instant>,
    sampled: Option<Instant>,
    pub(crate) duration: Duration,
    spec: Spec,
    active: bool,
    request: Option<Request>,
}

#[derive(Clone, Copy, PartialEq)]
struct Request {
    target: f64,
    spec: Spec,
    restart: bool,
}

impl Scalar {
    pub fn new(value: f64) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            origin: value,
            origin_velocity: 0.0,
            start: None,
            sampled: None,
            duration: Duration::ZERO,
            spec: Spec::Spatial,
            active: false,
            request: None,
        }
    }

    pub fn snap(&mut self, value: f64) {
        *self = Self::new(value);
    }

    /// Retargets the motion at the next [`Self::advance`].
    ///
    /// Use it where no frame time is available, such as in input handlers.
    pub fn request_retarget(&mut self, target: f64, spec: Spec) {
        self.request = Some(Request {
            target,
            spec,
            restart: false,
        });
    }

    /// Starts toward `target` from the current value and velocity at the next
    /// [`Self::advance`].
    pub fn request_start(&mut self, target: f64, spec: Spec) {
        self.request = Some(Request {
            target,
            spec,
            restart: true,
        });
    }

    pub fn retarget(&mut self, target: f64, spec: Spec, now: Instant) {
        self.request = None;
        if self.target == target && (self.spec == spec || !self.active) {
            return;
        }
        self.start_to(target, spec, now);
    }

    pub(crate) fn start_to(&mut self, target: f64, spec: Spec, now: Instant) {
        self.request = None;
        self.advance(now);
        self.origin = self.value;
        self.origin_velocity = if spec == Spec::Removal {
            0.0
        } else {
            self.velocity
        };
        self.velocity = self.origin_velocity;
        self.target = target;
        self.spec = spec;
        let start = self.sampled.map_or(now, |sampled| now.max(sampled));
        self.start = Some(start);
        self.sampled = Some(start);
        self.duration = self.settling_duration();
        self.active = self.value != target || self.velocity != 0.0;
    }

    fn settling_duration(&self) -> Duration {
        match self.spec {
            Spec::Removal => return Duration::from_millis(100),
            Spec::Tween {
                delay, duration, ..
            } => return delay + duration,
            _ => {}
        }
        let displacement = self.origin - self.target;
        let threshold = match self.spec {
            Spec::VisibilitySpring { threshold } | Spec::Spring { threshold, .. } => threshold,
            _ => 0.01,
        };
        let (stiffness, damping) = self.spec.spring();
        let omega = stiffness.sqrt();
        let seconds = if damping != 1.0 {
            let decay = omega * damping;
            let frequency = omega * (1.0 - damping * damping).sqrt();
            let coefficient = (self.origin_velocity + decay * displacement) / frequency;
            ((displacement.hypot(coefficient) / threshold).ln() / decay).max(0.0)
        } else {
            let coefficient = self.origin_velocity + omega * displacement;
            let value = |time: f64| (displacement + coefficient * time) * (-omega * time).exp();
            let peak = if coefficient != 0.0 {
                ((coefficient - omega * displacement) / (omega * coefficient)).max(0.0)
            } else {
                0.0
            };
            let mut left = if value(peak).abs() > threshold {
                peak
            } else {
                0.0
            };
            if value(left).abs() <= threshold {
                return Duration::ZERO;
            }
            let zero = -displacement / coefficient;
            let mut right = if left == 0.0 && zero > 0.0 {
                zero
            } else {
                left + 1.0 / omega
            };
            for _ in 0..64 {
                if value(right).abs() <= threshold {
                    break;
                }
                right = right * 2.0 + 1.0 / omega;
            }
            for _ in 0..48 {
                let middle = (left + right) * 0.5;
                if value(middle).abs() > threshold {
                    left = middle;
                } else {
                    right = middle;
                }
            }
            right
        };
        Duration::from_millis((seconds * 1000.0) as u64)
    }

    pub fn advance(&mut self, now: Instant) {
        if let Some(request) = self.request.take() {
            if request.restart {
                self.start_to(request.target, request.spec, now);
            } else {
                self.retarget(request.target, request.spec, now);
            }
        }
        if !self.active {
            return;
        }
        let (Some(start), Some(sampled)) = (self.start, self.sampled) else {
            return;
        };
        let sampled = now.max(sampled);
        self.sampled = Some(sampled);
        let elapsed = sampled.saturating_duration_since(start);
        if elapsed >= self.duration {
            self.value = self.target;
            self.velocity = 0.0;
            self.active = false;
            return;
        }
        if self.spec == Spec::Removal {
            return;
        }
        if let Spec::Tween {
            delay,
            duration,
            easing,
        } = self.spec
        {
            if elapsed < delay {
                self.value = self.origin;
                self.velocity = 0.0;
            } else {
                let delta = self.target - self.origin;
                let progress = (elapsed - delay).as_secs_f64() / duration.as_secs_f64();
                self.value = self.origin + delta * easing.transform(progress);
                self.velocity = delta / duration.as_secs_f64();
            }
            return;
        }
        let (stiffness, damping) = self.spec.spring();
        let seconds = if matches!(self.spec, Spec::VisibilitySpring { .. }) {
            elapsed.as_millis() as f64 / 1000.0
        } else {
            elapsed.as_secs_f64()
        };
        let omega = stiffness.sqrt();
        let displacement = self.origin - self.target;
        let decay = omega * damping;
        let envelope = (-decay * seconds).exp();
        let (position, velocity) = if damping == 1.0 {
            let coefficient = self.origin_velocity + omega * displacement;
            let position = displacement + coefficient * seconds;
            (position, coefficient - omega * position)
        } else {
            let frequency = omega * (1.0 - damping * damping).sqrt();
            let coefficient = (self.origin_velocity + decay * displacement) / frequency;
            let (sin, cos) = (frequency * seconds).sin_cos();
            let position = displacement * cos + coefficient * sin;
            let velocity = frequency * (coefficient * cos - displacement * sin) - decay * position;
            (position, velocity)
        };
        self.value = self.target + envelope * position;
        self.velocity = envelope * velocity;
    }

    /// Returns whether the motion runs or has a pending request.
    pub fn is_animating(&self) -> bool {
        self.active || self.request.is_some()
    }
}
