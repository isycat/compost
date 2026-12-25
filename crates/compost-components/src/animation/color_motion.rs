//! Perceptual color transitions for Material controls.
//!
//! ## Usage
//!
//! Preserve color timing and velocity across changing visual states.

use compost_ui::{Color, time::Instant};

use super::material_motion::{Scalar, Spec};

pub(super) fn color_vector(color: Color) -> [f64; 4] {
    let [lightness, a, b] = color.to_oklab();
    [f64::from(color.a), lightness, a, b]
}

pub(super) fn vector_color(vector: [f64; 4]) -> Color {
    let [alpha, lightness, a, b] = vector;
    Color::from_oklab([lightness, a, b]).with_alpha(alpha.clamp(0.0, 1.0) as f32)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ColorMotion {
    channels: [Scalar; 4],
    target: Color,
}

impl ColorMotion {
    pub(crate) fn new(color: Color) -> Self {
        Self {
            channels: color_vector(color).map(Scalar::new),
            target: color,
        }
    }

    pub(crate) fn retarget(&mut self, color: Color, spec: Spec, now: Instant, snap: bool) {
        if snap {
            *self = Self::new(color);
        } else if self.target != color {
            for (channel, target) in self.channels.iter_mut().zip(color_vector(color)) {
                channel.start_to(target, spec, now);
            }
            let duration = self
                .channels
                .iter()
                .map(|channel| channel.duration)
                .max()
                .unwrap_or_default();
            for channel in &mut self.channels {
                channel.duration = duration;
            }
            self.target = color;
        }
    }

    pub(crate) fn advance(&mut self, now: Instant) {
        for channel in &mut self.channels {
            channel.advance(now);
        }
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.channels.iter().any(Scalar::is_animating)
    }

    pub(crate) fn value(&self) -> Color {
        if self.is_animating() {
            vector_color(self.channels.map(|channel| channel.value))
        } else {
            self.target
        }
    }
}

#[cfg(test)]
mod tests {
    use compost_ui::Color;

    use super::{color_vector, vector_color};

    #[test]
    fn oklab_conversions_match_independent_primary_and_neutral_values() {
        let red = color_vector(Color::RED);
        for (actual, expected) in red
            .into_iter()
            .zip([1.0, 0.62795536, 0.22486306, 0.12584630])
        {
            assert!((actual - expected).abs() < 0.000001);
        }
        let neutral = vector_color([0.25, 0.5, 0.0, 0.0]);
        for channel in [neutral.r, neutral.g, neutral.b] {
            assert!((channel - 0.125).abs() < 0.000001);
        }
        assert_eq!(neutral.a, 0.25);
    }
}
