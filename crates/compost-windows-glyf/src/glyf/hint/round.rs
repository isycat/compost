//! Rounding state.

use super::{super::F26Dot6, graphics::GraphicsState};

/// Rounding strategies supported by the interpreter.
#[derive(Copy, Clone, PartialEq, Eq, Default, Debug)]
pub enum RoundMode {
    /// Distances are rounded to the closest grid line.
    ///
    /// Set by `RTG` instruction.
    #[default]
    Grid,
    /// Distances are rounded to the nearest half grid line.
    ///
    /// Set by `RTHG` instruction.
    HalfGrid,
    /// Distances are rounded to the closest half or integer pixel.
    ///
    /// Set by `RTDG` instruction.
    DoubleGrid,
    /// Distances are rounded down to the closest integer grid line.
    ///
    /// Set by `RDTG` instruction.
    DownToGrid,
    /// Distances are rounded up to the closest integer pixel boundary.
    ///
    /// Set by `RUTG` instruction.
    UpToGrid,
    /// Rounding is turned off.
    ///
    /// Set by `ROFF` instruction.
    Off,
    /// Allows fine control over the effects of the round state variable by
    /// allowing you to set the values of three components of the round_state:
    /// period, phase, and threshold.
    ///
    /// More formally, maps the domain of 26.6 fixed point numbers into a set
    /// of discrete values that are separated by equal distances.
    ///
    /// Set by `SROUND` instruction.
    Super,
    /// Analogous to `Super`. The grid period is sqrt(2)/2 pixels rather than 1
    /// pixel. It is useful for measuring at a 45 degree angle with the
    /// coordinate axes.
    ///
    /// Set by `S45ROUND` instruction.
    Super45,
}

/// Graphics state that controls rounding.
///
/// See <https://developer.apple.com/fonts/TrueType-Reference-Manual/RM04/Chap4.html#round%20state>
#[derive(Copy, Clone, Debug)]
pub struct RoundState {
    pub mode: RoundMode,
    pub threshold: i32,
    pub phase: i32,
    pub period: i32,
}

impl Default for RoundState {
    fn default() -> Self {
        Self {
            mode: RoundMode::Grid,
            threshold: 0,
            phase: 0,
            period: 64,
        }
    }
}

impl RoundState {
    pub fn round(&self, distance: F26Dot6) -> F26Dot6 {
        self.round_on_grid::<1>(distance)
    }

    fn round_on_grid<const SUBDIVISIONS: i64>(&self, distance: F26Dot6) -> F26Dot6 {
        let bits = i64::from(distance.to_bits());
        let magnitude = bits.abs() * SUBDIVISIONS;
        let rounded = match self.mode {
            RoundMode::Grid => (magnitude + 32) & !63,
            RoundMode::HalfGrid => (magnitude & !63) + 32,
            RoundMode::DoubleGrid => (magnitude + 16) & !31,
            RoundMode::DownToGrid => magnitude & !63,
            RoundMode::UpToGrid => (magnitude + 63) & !63,
            RoundMode::Off => return distance,
            RoundMode::Super | RoundMode::Super45 => {
                let phase = i64::from(self.phase);
                let period = i64::from(self.period);
                let offset = magnitude + i64::from(self.threshold) - phase;
                let base = if self.mode == RoundMode::Super {
                    offset & -period
                } else {
                    offset / period * period
                };
                if base + phase < 0 {
                    phase
                } else {
                    base + phase
                }
            }
        };
        let result = (rounded + SUBDIVISIONS / 2) / SUBDIVISIONS;
        let signed = if bits < 0 { -result } else { result };
        F26Dot6::from_bits(signed.clamp(i32::MIN.into(), i32::MAX.into()) as i32)
    }
}

impl GraphicsState<'_> {
    pub fn round(&self, distance: F26Dot6) -> F26Dot6 {
        if self.is_glyph_program && self.proj_vector.y == 0 {
            self.round_state.round_on_grid::<16>(distance)
        } else {
            self.round_state.round(distance)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_stems_snap_to_sixteenths_and_vertical_stems_snap_to_pixels() {
        let mut state = GraphicsState::default();
        assert_eq!(state.round(F26Dot6::from_bits(92)).to_bits(), 64);
        state.is_glyph_program = true;
        for (input, expected) in [(31, 32), (34, 36), (-34, -36), (620, 620)] {
            assert_eq!(state.round(F26Dot6::from_bits(input)).to_bits(), expected);
        }
        state.proj_vector.y = 0x4000;
        state.proj_vector.x = 0;
        for (input, expected) in [(31, 0), (34, 64), (-34, -64), (620, 640)] {
            assert_eq!(state.round(F26Dot6::from_bits(input)).to_bits(), expected);
        }
    }
}
