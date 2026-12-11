use skrifa::raw::{tables::gasp::GaspRangeBehavior, TableProvider};

pub(crate) struct Smoothing {
    ranges: Vec<(u16, GaspRangeBehavior)>,
    hinted: bool,
}

impl Smoothing {
    pub(crate) fn new(font: &skrifa::FontRef<'_>) -> Option<Self> {
        // Keep palette/bitmap strikes and variable instances in their original scaler.
        if font.fvar().is_ok()
            || font.colr().is_ok()
            || font.cbdt().is_ok()
            || font.sbix().is_ok()
            || font.svg().is_ok()
        {
            return None;
        }
        let ranges = font
            .gasp()
            .ok()
            .filter(|table| table.version() >= 1)
            .map(|table| {
                table
                    .gasp_ranges()
                    .iter()
                    .map(|range| (range.range_max_ppem(), range.range_gasp_behavior()))
                    .collect()
            })
            .unwrap_or_default();
        let hinted = font
            .maxp()
            .ok()?
            .max_size_of_instructions()
            .unwrap_or_default()
            != 0;
        Some(Self { ranges, hinted })
    }

    pub(crate) fn symmetric(&self, size: f32) -> bool {
        self.ranges
            .iter()
            .find(|(max, _)| size.round() <= f32::from(*max))
            .map_or(size > 20.0 || !self.hinted, |(_, flags)| {
                flags.contains(GaspRangeBehavior::GASP_SYMMETRIC_SMOOTHING)
            })
    }

    #[cfg(any(target_family = "wasm", test))]
    pub(crate) fn grid_fit(&self, size: f32) -> bool {
        self.ranges
            .iter()
            .find(|(max, _)| size.round() <= f32::from(*max))
            .map_or(self.hinted, |(_, flags)| {
                flags.contains(GaspRangeBehavior::GASP_SYMMETRIC_GRIDFIT)
            })
    }
}
