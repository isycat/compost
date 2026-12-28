//! Styles applied to ranges of a paragraph.

use std::ops::Range;

use compost_ui::{Color, Dp, Px, PxPosition, PxSize, render::RenderFragment};

use crate::pipelines::shape::command::ShapeCommand;

use super::{
    font_metrics::LineFaces,
    pipeline::{color_to_glyphon, font_family, shaping_fonts, shared_leading},
};

/// Overrides of a paragraph's own style. An absent value keeps the paragraph's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextSpanStyle {
    /// Glyph color.
    pub color: Option<Color>,
    /// Font family, named as in [`TextStyle::font_family`](crate::md3::theme::TextStyle::font_family).
    pub font_family: Option<&'static str>,
    /// Font weight.
    pub font_weight: Option<u16>,
    /// Font size. The paragraph's line height is kept.
    pub font_size: Option<Dp>,
    /// Extra space after each character.
    pub letter_spacing: Option<Dp>,
    /// Color behind the characters, as tall as the line.
    pub background: Option<Color>,
    /// Draws a line under the characters.
    pub underline: bool,
    /// Slants the characters, also where the font has no italics of its own.
    pub italic: bool,
}

impl TextSpanStyle {
    /// Overrides only the glyph color.
    pub fn color(color: Color) -> Self {
        Self {
            color: Some(color),
            ..Self::default()
        }
    }

    fn over(self, under: Self) -> Self {
        Self {
            color: self.color.or(under.color),
            font_family: self.font_family.or(under.font_family),
            font_weight: self.font_weight.or(under.font_weight),
            font_size: self.font_size.or(under.font_size),
            letter_spacing: self.letter_spacing.or(under.letter_spacing),
            background: self.background.or(under.background),
            underline: self.underline || under.underline,
            italic: self.italic || under.italic,
        }
    }

    fn paints(&self) -> bool {
        self.background.is_some() || self.underline
    }
}

/// A style over part of a text. Where spans overlap, the later one's values win.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpan {
    /// Styled part, as UTF-8 byte offsets into the text.
    pub range: Range<usize>,
    /// Style of the range.
    pub style: TextSpanStyle,
}

impl TextSpan {
    /// Styles `range` of a text.
    pub fn new(range: Range<usize>, style: TextSpanStyle) -> Self {
        Self { range, style }
    }
}

/// Loads the fonts the text of the spans is set in. Changes when more have arrived, as
/// [`prepare`](crate::fonts::prepare) does.
pub(crate) fn prepare(text: &str, family: Option<&'static str>, spans: &[TextSpan]) -> u64 {
    spans
        .iter()
        .fold(crate::fonts::prepare(text, family), |fonts, span| {
            match (span.style.font_family, text.get(span.range.clone())) {
                (Some(family), Some(text)) => fonts.max(crate::fonts::prepare(text, Some(family))),
                _ => fonts,
            }
        })
}

/// Splits overlapping spans into consecutive ranges with one style each.
fn flattened(spans: &[TextSpan]) -> Vec<TextSpan> {
    let mut edges: Vec<usize> = spans
        .iter()
        .flat_map(|span| [span.range.start, span.range.end])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    edges
        .windows(2)
        .filter_map(|edge| {
            spans
                .iter()
                .filter(|span| span.range.start <= edge[0] && span.range.end >= edge[1])
                .map(|span| span.style)
                .reduce(|under, over| over.over(under))
                .map(|style| TextSpan::new(edge[0]..edge[1], style))
        })
        .collect()
}

/// Applies the spans to a buffer whose text is set but not yet shaped.
pub(crate) fn apply(
    buffer: &mut glyphon::Buffer,
    spans: &[TextSpan],
    attrs: &glyphon::Attrs<'_>,
    font_size: f32,
) {
    if spans.is_empty() {
        return;
    }
    let spans = flattened(spans);
    let line_height = buffer.metrics().line_height;
    let mut start = 0;
    for line in &mut buffer.lines {
        let end = start + line.text().len();
        let mut list = line.attrs_list().clone();
        for span in &spans {
            let text = line.text();
            let from = span.range.start.clamp(start, end) - start;
            let to = span.range.end.clamp(start, end) - start;
            if from >= to || !text.is_char_boundary(from) || !text.is_char_boundary(to) {
                continue;
            }
            let style = span.style;
            let mut styled = attrs.clone();
            if let Some(color) = style.color {
                styled = styled.color(color_to_glyphon(color));
            }
            if let Some(family) = style.font_family {
                styled = styled.family(font_family(Some(family)));
            }
            if let Some(weight) = style.font_weight {
                styled = styled.weight(glyphon::Weight(weight.clamp(1, 1000)));
            }
            if style.italic {
                styled = styled.style(glyphon::Style::Italic);
            }
            let size = style
                .font_size
                .map_or(font_size, |size| size.to_pixels_f32());
            if style.font_size.is_some() {
                styled = styled.metrics(glyphon::Metrics::new(size, line_height));
            }
            if let Some(spacing) = style.letter_spacing
                && size > 0.0
            {
                styled = styled.letter_spacing(spacing.to_pixels_f32() / size);
            }
            list.add_span(from..to, &styled);
        }
        start = end + line.ending().as_str().len();
        line.set_attrs_list(list);
    }
}

struct Run {
    left: f32,
    right: f32,
    top: f32,
    height: f32,
}

fn runs(buffer: &glyphon::Buffer, range: &Range<usize>) -> Vec<Run> {
    let starts: Vec<usize> = buffer
        .lines
        .iter()
        .scan(0, |at, line| {
            let start = *at;
            *at += line.text().len() + line.ending().as_str().len();
            Some(start)
        })
        .collect();
    let scroll = buffer.scroll().horizontal;
    let mut found: Vec<Run> = Vec::new();
    for run in buffer.layout_runs() {
        let start = starts[run.line_i];
        let mut glyphs: Vec<_> = run
            .glyphs
            .iter()
            .filter(|glyph| start + glyph.start < range.end && start + glyph.end > range.start)
            .map(|glyph| (glyph.x - scroll, glyph.x + glyph.w - scroll))
            .collect();
        glyphs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let first = found.len();
        for (left, right) in glyphs {
            match found[first..].last_mut() {
                Some(last) if left <= last.right + 0.01 => last.right = last.right.max(right),
                _ => found.push(Run {
                    left,
                    right,
                    top: run.line_top,
                    height: run.line_height,
                }),
            }
        }
    }
    found
}

fn push_rect(fragment: &mut RenderFragment, color: Color, at: [f32; 2], size: PxSize) {
    let index = fragment.push_draw_command(ShapeCommand::Rect {
        color,
        corner_radii: [0.0; 4],
        corner_g2: [2.0; 4],
    });
    if let Some(op) = fragment.ops_mut().get_mut(index as usize) {
        op.position_override = Some(PxPosition::from_f32_xy(at[0], at[1]));
        op.size_override = Some(size);
    }
}

/// Draws what lies behind the glyphs of the spans.
pub(crate) fn draw_backgrounds(
    fragment: &mut RenderFragment,
    buffer: &glyphon::Buffer,
    spans: &[TextSpan],
) {
    if !spans.iter().any(|span| span.style.paints()) {
        return;
    }
    for span in flattened(spans) {
        let Some(color) = span.style.background.filter(|color| color.a > 0.0) else {
            continue;
        };
        for run in runs(buffer, &span.range) {
            push_rect(
                fragment,
                color,
                [run.left, run.top],
                PxSize::new(
                    Px((run.right - run.left).round() as i32),
                    Px(run.height.round() as i32),
                ),
            );
        }
    }
}

/// A line drawn along the letters of a text.
#[derive(Clone, Copy, PartialEq)]
enum Along {
    Under,
    Through,
}

/// Where a line along the letters of a row stands from the top of the text, and how thick it is, as the row's first face
/// asks for it.
fn line_along(
    along: Along,
    run: &glyphon::cosmic_text::LayoutRun<'_>,
    line_height: f32,
    faces: &mut LineFaces,
    fonts: &mut glyphon::FontSystem,
) -> Option<(f32, f32)> {
    let ascent = run.line_y - run.line_top;
    let (mut below_line, mut below_face) = (0.0_f32, 0.0_f32);
    faces.for_each_glyph(run.glyphs, fonts, |above, below| {
        below_line = below_line.max(below + shared_leading(line_height, above, below));
        below_face = below_face.max(below);
    });
    // Lines are drawn from the baseline the line reports, which its rounded height moves off the glyphs' own.
    let moved = [below_line, below_face]
        .into_iter()
        .map(|below| run.line_height - ascent - below)
        .find(|moved| moved.abs() <= 0.5)
        .unwrap_or(0.0);
    let glyph = run.glyphs.first()?;
    let font = fonts.get_font(glyph.font_id, glyph.font_weight)?;
    let metrics = font.metrics();
    let scale = glyph.font_size / f32::from(metrics.units_per_em);
    let (asked, otherwise) = match along {
        Along::Under => (metrics.underline, glyph.font_size / 9.0),
        Along::Through => (
            metrics.strikeout,
            -metrics.x_height.unwrap_or(0.0) * scale / 2.0,
        ),
    };
    let (offset, thickness) = asked
        .map(|line| (-line.offset * scale, line.thickness * scale))
        .filter(|&(_, thickness)| thickness > 0.0)
        .unwrap_or((otherwise, glyph.font_size / 14.0));
    Some((run.line_y + moved + offset - thickness * 0.5, thickness))
}

/// Each row's top, and where its line `along` the letters stands and how thick it is.
fn lines_along(buffer: &glyphon::Buffer, along: Along) -> Vec<(f32, (f32, f32))> {
    let line_height = buffer.metrics().line_height;
    let fonts = &mut shaping_fonts();
    let mut faces = LineFaces::default();
    buffer
        .layout_runs()
        .filter_map(|run| {
            let line = line_along(along, &run, line_height, &mut faces, fonts)?;
            Some((run.line_top, line))
        })
        .collect()
}

/// Draws a line from `left` to `right`. A pixel row it covers in part is painted in part.
fn draw_line(
    fragment: &mut RenderFragment,
    [left, right]: [f32; 2],
    (top, thickness): (f32, f32),
    color: Color,
) {
    let bottom = top + thickness;
    for row in top.floor() as i32..bottom.ceil() as i32 {
        let covered = bottom.min(row as f32 + 1.0) - top.max(row as f32);
        if covered < 1.0 / 255.0 {
            continue;
        }
        push_rect(
            fragment,
            color.with_alpha(color.a * covered.min(1.0)),
            [left, row as f32],
            PxSize::new(Px((right - left).round() as i32), Px(1)),
        );
    }
}

/// Draws the lines under the glyphs of the spans. `color` is the paragraph's own.
pub(crate) fn draw_underlines(
    fragment: &mut RenderFragment,
    buffer: &glyphon::Buffer,
    spans: &[TextSpan],
    color: Color,
) {
    if !spans.iter().any(|span| span.style.underline) {
        return;
    }
    let lines = lines_along(buffer, Along::Under);
    for span in flattened(spans) {
        if !span.style.underline {
            continue;
        }
        let color = span.style.color.unwrap_or(color);
        for run in runs(buffer, &span.range) {
            if let Some(&(_, line)) = lines.iter().find(|(top, _)| *top == run.top) {
                draw_line(fragment, [run.left, run.right], line, color);
            }
        }
    }
}

/// Draws a line through all of the text, in `color`.
pub(crate) fn draw_strikethrough(
    fragment: &mut RenderFragment,
    buffer: &glyphon::Buffer,
    color: Color,
) {
    for (top, line) in lines_along(buffer, Along::Through) {
        let row = buffer.layout_runs().find(|run| run.line_top == top);
        let glyphs = row.map(|run| run.glyphs).unwrap_or_default();
        let left = glyphs.iter().map(|glyph| glyph.x).reduce(f32::min);
        let right = glyphs
            .iter()
            .map(|glyph| glyph.x + glyph.w)
            .reduce(f32::max);
        if let (Some(left), Some(right)) = (left, right) {
            draw_line(fragment, [left, right], line, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_spans_merge_with_the_later_values_on_top() {
        let red = TextSpanStyle::color(Color::RED);
        let bold = TextSpanStyle {
            font_weight: Some(700),
            ..TextSpanStyle::color(Color::BLUE)
        };
        let merged = flattened(&[TextSpan::new(0..6, red), TextSpan::new(4..8, bold)]);
        assert_eq!(
            merged,
            [
                TextSpan::new(0..4, red),
                TextSpan::new(4..6, bold),
                TextSpan::new(6..8, bold),
            ]
        );
    }
}
