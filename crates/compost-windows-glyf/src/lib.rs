//! Grayscale TrueType grid fitting for Windows-compatible text masks.

extern crate alloc;
extern crate read_fonts as raw;

mod error;
mod glyf;
mod metrics;
mod path;

use error::DrawError;
use metrics::GlyphHMetrics;
use raw::model::pen::OutlinePen;
use raw::{
    FontRef,
    types::{Fixed, GlyphId},
};

const GLYF_COMPOSITE_RECURSION_LIMIT: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hinting {
    None,
    Embedded,
}

#[derive(Clone, Copy, Debug, Default)]
struct Target {
    symmetric: bool,
}

/// Prepared font programs and scratch memory for a single face and pixel size.
pub struct WindowsHinting {
    size: f32,
    instance: glyf::HintInstance,
    scratch: Vec<u8>,
}

impl WindowsHinting {
    /// Prepares the font's grid-fitting programs for the requested size and smoothing mode.
    pub fn new(font: &FontRef<'_>, size: f32, symmetric: bool) -> Option<Self> {
        if !size.is_finite() || size <= 0.0 {
            return None;
        }
        let outlines = glyf::Outlines::new(font)?;
        let scale = outlines.compute_hinted_scale(Some(size)).to_bits();
        let ppem = ((Fixed::from_bits(scale) * Fixed::from_bits(outlines.units_per_em().into()))
            .to_bits()
            + 32)
            >> 6;
        let mut instance = glyf::HintInstance::default();
        instance
            .reconfigure(&outlines, scale, ppem, Target { symmetric }, &[])
            .ok()?;
        Some(Self {
            size,
            instance,
            scratch: Vec::new(),
        })
    }

    /// Emits the hinted outline of a glyph in the same face used at construction.
    pub fn draw(
        &mut self,
        font: &FontRef<'_>,
        glyph: GlyphId,
        pen: &mut impl OutlinePen,
    ) -> Option<()> {
        let outlines = glyf::Outlines::new(font)?;
        let outline = outlines.outline(glyph).ok()?;
        let hinting = if self.instance.is_enabled() {
            Hinting::Embedded
        } else {
            Hinting::None
        };
        outline.ensure_point_count_limit().ok()?;
        let bytes = outline.required_buffer_size(hinting);
        self.scratch.resize(bytes, 0);
        let size = Some(self.size);
        let scaler = if hinting == Hinting::Embedded {
            glyf::FreeTypeScaler::hinted(
                &outlines,
                &outline,
                &mut self.scratch,
                size,
                &[],
                &self.instance,
                false,
            )
        } else {
            glyf::FreeTypeScaler::unhinted(&outlines, &outline, &mut self.scratch, size, &[])
        }
        .ok()?;
        scaler.scale(&outline.glyph, glyph).ok()?.to_path(pen).ok()
    }
}
