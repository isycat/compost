use glyphon::cosmic_text::{
    Fallback, PlatformFallback,
    skrifa::prelude::{FontRef, GlyphId, MetadataProvider, Size, Tag},
};
use read_fonts::{
    FontData, FontRead,
    tables::os2::{Os2, SelectionFlags},
};
use smallvec::SmallVec;
use unicode_script::Script;

pub(super) struct LocaleFallback {
    pub(super) windows: bool,
}

impl Fallback for LocaleFallback {
    fn prefer_heavier_weight_match(&self) -> bool {
        self.windows
    }

    fn common_fallback(&self) -> &[&'static str] {
        PlatformFallback.common_fallback()
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        PlatformFallback.forbidden_fallback()
    }

    fn script_fallback(&self, script: Script, locale: &str) -> &[&'static str] {
        let korean = &["Malgun Gothic", "Noto Sans CJK KR", "Apple SD Gothic Neo"];
        if script == Script::Hangul {
            return korean;
        }
        if !matches!(script, Script::Han | Script::Hiragana | Script::Katakana) {
            return PlatformFallback.script_fallback(script, locale);
        }
        let mut subtags = locale.split(['-', '_', '.', '@']);
        let language = subtags.next().unwrap_or_default();
        if language.eq_ignore_ascii_case("ko") {
            return korean;
        }
        if language.eq_ignore_ascii_case("zh") || language.eq_ignore_ascii_case("yue") {
            let script = subtags.clone().find(|subtag| {
                subtag.eq_ignore_ascii_case("Hant") || subtag.eq_ignore_ascii_case("Hans")
            });
            let traditional = script.map_or_else(
                || {
                    language.eq_ignore_ascii_case("yue")
                        || subtags.any(|subtag| {
                            ["Hant", "HK", "TW", "MO"]
                                .iter()
                                .any(|tag| subtag.eq_ignore_ascii_case(tag))
                        })
                },
                |script| script.eq_ignore_ascii_case("Hant"),
            );
            return if traditional {
                &[
                    "Microsoft JhengHei UI",
                    "Noto Sans CJK TC",
                    "PingFang TC",
                    "PingFang HK",
                ]
            } else {
                &["Microsoft YaHei UI", "Noto Sans CJK SC", "PingFang SC"]
            };
        }
        &[
            "Yu Gothic UI",
            "Noto Sans CJK JP",
            "Hiragino Sans",
            "Yu Gothic",
        ]
    }
}

pub(crate) fn line_extents(font: &glyphon::Font) -> (f32, f32) {
    let metrics = font.metrics();
    let extents = font
        .as_swash()
        .table(u32::from_be_bytes(*b"OS/2"))
        .and_then(|bytes| Os2::read(FontData::new(bytes)).ok())
        .map(|table| {
            if table
                .fs_selection()
                .contains(SelectionFlags::USE_TYPO_METRICS)
            {
                (
                    f32::from(table.s_typo_ascender()),
                    -f32::from(table.s_typo_descender()),
                )
            } else {
                (
                    f32::from(table.us_win_ascent()),
                    f32::from(table.us_win_descent()),
                )
            }
        })
        .filter(|&(ascent, descent)| ascent >= 0.0 && descent >= 0.0 && ascent + descent > 0.0)
        .unwrap_or((metrics.ascent, -metrics.descent));
    let units = f32::from(metrics.units_per_em);
    (extents.0 / units, extents.1 / units)
}

#[derive(Default)]
pub(crate) struct LineFaces {
    extents: SmallVec<[((glyphon::fontdb::ID, glyphon::Weight), (f32, f32)); 2]>,
}

pub(super) type GlyphBoundsCache = lru::LruCache<
    (glyphon::fontdb::ID, glyphon::Weight, u16),
    Option<glyphon::cosmic_text::skrifa::metrics::BoundingBox>,
>;

pub(super) fn paragraph_paint_bounds(
    buffer: &glyphon::Buffer,
    width: u32,
    height: u32,
    fonts: &mut glyphon::FontSystem,
    glyph_bounds: &mut GlyphBoundsCache,
) -> glyphon::TextBounds {
    let (mut left, mut top) = (0.0_f32, 0.0_f32);
    let (mut right, mut bottom) = (width as f32, height as f32);
    for run in buffer.layout_runs() {
        for glyphs in run
            .glyphs
            .chunk_by(|a, b| a.font_id == b.font_id && a.font_weight == b.font_weight)
        {
            let first = &glyphs[0];
            let Some(font) = fonts.get_font(first.font_id, first.font_weight) else {
                continue;
            };
            let Some(face) = fonts.db().face(first.font_id) else {
                continue;
            };
            let Ok(reference) = FontRef::from_index(font.data(), face.index) else {
                continue;
            };
            let location = reference
                .axes()
                .location([(Tag::new(b"wght"), first.font_weight.0 as f32)]);
            let metrics = reference.glyph_metrics(Size::unscaled(), &location);
            let face_metrics = font.metrics();
            let color = [*b"COLR", *b"CBDT", *b"sbix", *b"SVG "]
                .iter()
                .any(|tag| font.as_swash().table(u32::from_be_bytes(*tag)).is_some());
            for glyph in glyphs {
                let extent = if color {
                    face_metrics.bounds
                } else {
                    *glyph_bounds.get_or_insert(
                        (glyph.font_id, glyph.font_weight, glyph.glyph_id),
                        || {
                            metrics
                                .bounds(GlyphId::new(u32::from(glyph.glyph_id)))
                                .or(face_metrics.bounds)
                        },
                    )
                };
                let Some(extent) = extent else { continue };
                let scale = glyph.font_size / f32::from(face_metrics.units_per_em);
                let x = glyph.x + glyph.font_size * glyph.x_offset;
                let y = run.line_y + glyph.y - glyph.font_size * glyph.y_offset;
                left = left.min(x + extent.x_min * scale - 1.0);
                right = right.max(x + extent.x_max * scale + 1.0);
                top = top.min(y - extent.y_max * scale - 1.0);
                bottom = bottom.max(y - extent.y_min * scale + 1.0);
            }
        }
    }
    glyphon::TextBounds {
        left: left.floor() as i32,
        top: top.floor() as i32,
        right: right.ceil() as i32,
        bottom: bottom.ceil() as i32,
    }
}

impl LineFaces {
    pub(crate) fn for_each(
        &mut self,
        line: &glyphon::cosmic_text::LayoutLine,
        fonts: &mut glyphon::FontSystem,
        visit: impl FnMut(f32, f32),
    ) -> bool {
        self.for_each_glyph(&line.glyphs, fonts, visit)
    }

    pub(crate) fn for_each_glyph(
        &mut self,
        glyphs: &[glyphon::cosmic_text::LayoutGlyph],
        fonts: &mut glyphon::FontSystem,
        mut visit: impl FnMut(f32, f32),
    ) -> bool {
        let mut previous = None;
        let mut found = false;
        for glyph in glyphs {
            let face = (glyph.font_id, glyph.font_weight);
            if previous == Some((face, glyph.font_size)) {
                continue;
            }
            previous = Some((face, glyph.font_size));
            let (ascent, descent) =
                if let Some((_, metrics)) = self.extents.iter().find(|(id, _)| *id == face) {
                    *metrics
                } else if let Some(font) = fonts.get_font(face.0, face.1) {
                    let metrics = line_extents(&font);
                    self.extents.push((face, metrics));
                    metrics
                } else {
                    continue;
                };
            visit(ascent * glyph.font_size, descent * glyph.font_size);
            found = true;
        }
        found
    }
}
