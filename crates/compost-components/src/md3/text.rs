//! Single-style text rendering.
//!
//! ## Usage
//!
//! Display labels, headings, and other text content.
use std::sync::Arc;

use compost_ui::{
    AccessibilityActionHandler, AccessibilityNode, CallbackWith, Color, ComputedData, Dp,
    LayoutResult, MeasurementError, Modifier, Px, PxPosition, SemanticsModifierNode,
    accesskit::Role,
    compost, launch,
    layout::MeasureScope,
    modifier::{CursorModifierExt as _, FocusModifierExt as _, ModifierCapabilityExt as _},
    remember, use_context,
    winit::window::CursorIcon,
    with_frame_time,
};
use parking_lot::Mutex;

use crate::{
    md3::{
        selection_container::{SelectionContext, SelectionSpan, SpanLease},
        text_edit_core::{buffer_selection_rects, push_highlight_rects},
        theme::{ContentColor, MaterialTheme, TextSelectionColors, TextStyle},
    },
    pipelines::text::{
        command::{TextCommand, TextConstraint},
        pipeline::{TextData, TextFormat, TextLineLimit, TextMeasureInfo},
        spans,
    },
};

pub use crate::pipelines::text::{
    pipeline::{TextAlign, TextLineHeightTrim, read_font_system, write_font_system},
    spans::{TextSpan, TextSpanStyle},
};

/// A glyph shadow with an offset and Gaussian standard deviation in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextShadow {
    /// Shadow ink drawn behind the glyphs.
    pub color: Color,
    /// Displacement from the text origin.
    pub offset: PxPosition,
    /// Standard deviation of the blur. Zero draws a sharp shadow.
    pub blur_sigma: f32,
}

/// Shared string content accepted by [`text`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextContent(Arc<str>);

impl TextContent {
    /// The string itself.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<T: Into<String>> From<T> for TextContent {
    fn from(value: T) -> Self {
        Self(value.into().into())
    }
}

/// How text renders when it exceeds its available space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOverflow {
    /// Clip text at the available bounds.
    #[default]
    Clip,
    /// Shape an ellipsis at the end of the last available line.
    Ellipsis,
    /// Shape an ellipsis in the middle, so both ends of a path or a file's name stay.
    MiddleEllipsis,
}

/// # text
///
/// Renders a block of text in one style, or with parts of it styled by `spans`.
///
/// ## Usage
///
/// Display simple text content. For more complex styling or editing, see other
/// components.
///
/// ## Parameters
///
/// - `content` — required text content to display.
/// - `spans` — optional styles over parts of the content, by UTF-8 byte range.
/// - `modifier` — modifier chain applied to the text node; caller semantics
///   remain intact. The default label is the content and the default role is a
///   label, unless supplied by the modifier.
/// - `color` — optional text color override.
/// - `style` — optional text style override for typography presets.
/// - `size` — optional font size override.
/// - `line_height` — optional line height override.
/// - `line_height_trim` — optional trimming above the first line and below the last line.
/// - `text_align` — horizontal alignment of lines within the measured paragraph.
/// - `single_line` — keep text on one line and ellipsize overflow.
/// - `max_lines` — optional maximum number of displayed lines, at least one.
/// - `overflow` — optional rule for text that exceeds the available space.
/// - `strikethrough` — draws a line through the text.
/// - `on_text_layout` — is given what became of the text once it is laid out, and again when that
///   changes.
/// - `accessibility_label` — optional label override, taking precedence over
///   modifier semantics and displayed content.
/// - `accessibility_description` — optional description override, taking
///   precedence over modifier semantics.
///
/// ## Examples
///
/// ```
/// use compost_components::md3::text::text;
/// use compost_ui::{Color, Dp, compost};
///
/// #[compost]
/// fn demo() {
///     text("Hello, world!")
///         .color(Color::new(0.2, 0.5, 0.8, 1.0))
///         .style(compost_components::md3::theme::TextStyle {
///             font_size: Dp(32.0),
///             line_height: Some(Dp(40.0)),
///             ..Default::default()
///         });
/// }
///
/// ```
#[compost]
pub fn text(
    #[prop(into)] content: TextContent,
    spans: Option<Vec<TextSpan>>,
    modifier: Option<Modifier>,
    color: Option<Color>,
    style: Option<TextStyle>,
    size: Option<Dp>,
    line_height: Option<Dp>,
    line_height_trim: Option<TextLineHeightTrim>,
    text_align: Option<TextAlign>,
    shadow: Option<TextShadow>,
    single_line: Option<bool>,
    max_lines: Option<usize>,
    overflow: Option<TextOverflow>,
    on_text_layout: Option<CallbackWith<TextLayoutResult>>,
    #[prop(into)] accessibility_label: Option<String>,
    #[prop(into)] accessibility_description: Option<String>,
    strikethrough: Option<bool>,
) {
    let modifier = modifier.unwrap_or_default();
    let theme = if style.is_none() || color.is_none() {
        use_context::<MaterialTheme>()
    } else {
        None
    };
    let resolved_style = if let Some(style) = style {
        style
    } else if let Some(inherited) = use_context::<TextStyle>() {
        inherited.get()
    } else {
        theme
            .map(|theme| theme.with(|theme| theme.typography.body_large))
            .unwrap_or_default()
    };
    let color = if let Some(color) = color {
        color
    } else if let Some(inherited) = use_context::<ContentColor>() {
        inherited.get().current
    } else {
        theme
            .map(|theme| theme.with(|theme| theme.color_scheme.on_surface))
            .unwrap_or_else(|| ContentColor::default().current)
    };
    let size = size.unwrap_or(resolved_style.font_size);
    let text_align = if text_align.is_some() {
        text_align
    } else {
        use_context::<TextAlign>().map(|align| align.get())
    };
    let TextContent(content) = content;
    let semantics = TextSemantics {
        content: content.clone(),
        label: accessibility_label,
        description: accessibility_description,
    };
    let line_height = line_height
        .or(resolved_style.line_height)
        .unwrap_or(Dp(size.0 * 1.2));

    // A draw-only rebuild can reuse measurement and its glyph buffer.
    let shaped = remember(|| Arc::new(Mutex::new(None))).get();
    let probed = remember(|| Arc::new(Mutex::new(None))).get();
    let paint_revision = remember(|| 0u64);
    let (modifier, selection) = if let Some(context) = use_context::<SelectionContext>() {
        let context = context.get();
        let lease = remember(|| SpanLease::new(context));
        let span = lease.with(SpanLease::span);
        let text = content.clone();
        let shaped = shaped.clone();
        (
            modifier
                .hover_cursor_icon(CursorIcon::Text)
                .on_content_layout_coordinates(move |coordinates| {
                    span.place(text.clone(), shaped.clone(), coordinates);
                }),
            Some((span, context.colors)),
        )
    } else {
        (modifier, None)
    };
    let spans: Arc<[TextSpan]> = spans.map_or_else(|| Arc::from([]), Arc::from);
    let modifier = match on_text_layout {
        Some(on_text_layout) => {
            let last = remember(|| None::<TextLayoutResult>);
            let shaped = shaped.clone();
            let report = CallbackWith::new(move |_: compost_ui::PxSize| {
                let now = shaped.lock().as_ref().map(|cached| {
                    let (line_count, has_visual_overflow) = cached.data.outcome();
                    TextLayoutResult {
                        line_count,
                        has_visual_overflow,
                    }
                });
                if let Some(now) = now.filter(|now| last.with(|last| last.as_ref() != Some(now))) {
                    last.set(Some(now));
                    on_text_layout.call(now);
                }
            });
            // Other words can take the same room.
            let shown = (content.clone(), spans.clone(), resolved_style, max_lines);
            launch(shown, async move {
                with_frame_time(|_| ()).await;
                report.call(compost_ui::PxSize::ZERO);
            });
            modifier.on_layout_size_changed(report)
        }
        None => modifier,
    };
    compost_ui::layout::layout(TextLayout {
        text: content,
        spans,
        single_line: single_line.unwrap_or(false),
        line_limit: TextLineLimit {
            max_lines: max_lines.map(|lines| lines.max(1)),
            ellipsis: overflow.map(|mode| mode != TextOverflow::Clip),
            middle: overflow == Some(TextOverflow::MiddleEllipsis),
        },
        style: TextStyle {
            font_size: size,
            line_height: Some(line_height),
            ..resolved_style
        },
        line_height_trim: line_height_trim.unwrap_or_default(),
        text_align,
        shaped: shaped.clone(),
        probed,
        paint_revision,
    })
    .draw(TextDraw {
        color,
        stroke: resolved_style.stroke,
        strikethrough: strikethrough.unwrap_or(false),
        shaped,
        selection,
        shadow,
        paint_revision,
    })
    .modifier(modifier.push_semantics(semantics));
}

/// What became of a [`text`] as it was laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLayoutResult {
    /// How many lines it shows.
    pub line_count: usize,
    /// Whether some of it had no room.
    pub has_visual_overflow: bool,
}

#[derive(Clone)]
struct TextSemantics {
    content: Arc<str>,
    label: Option<String>,
    description: Option<String>,
}

impl SemanticsModifierNode for TextSemantics {
    fn apply(
        &self,
        accessibility: &mut AccessibilityNode,
        _: &mut Option<AccessibilityActionHandler>,
    ) {
        if accessibility.role.is_none() {
            accessibility.role = Some(Role::Label);
        }
        if let Some(label) = &self.label {
            accessibility.label = Some(label.clone());
        } else if accessibility.label.is_none() && !self.content.is_empty() {
            accessibility.label = Some(self.content.to_string());
        }
        if let Some(description) = &self.description {
            accessibility.description = Some(description.clone());
        }
    }
}

#[derive(Clone)]
struct TextLayout {
    text: Arc<str>,
    spans: Arc<[TextSpan]>,
    single_line: bool,
    line_limit: TextLineLimit,
    style: TextStyle,
    line_height_trim: TextLineHeightTrim,
    text_align: Option<TextAlign>,
    shaped: Arc<Mutex<Option<CachedText>>>,
    /// The layout behind the last intrinsic answer, which is never drawn.
    probed: Arc<Mutex<Option<CachedText>>>,
    paint_revision: compost_ui::State<u64>,
}

#[derive(Clone)]
pub(super) struct CachedText {
    fonts: u64,
    intrinsic_width: Option<f32>,
    constraint: TextConstraint,
    line_limit: TextLineLimit,
    pub(super) data: TextData,
}

impl PartialEq for TextLayout {
    fn eq(&self, other: &Self) -> bool {
        compost_ui::LayoutPolicy::measure_eq(self, other)
    }
}

impl TextLayout {
    fn measure_text(
        &self,
        mut constraint: TextConstraint,
        min_width: Px,
        intrinsic: bool,
    ) -> TextMeasureInfo {
        let fonts = spans::prepare(&self.text, self.style.font_family, &self.spans);
        let format = TextFormat::from(self.style)
            .with_line_height_trim(self.line_height_trim)
            .with_alignment(self.text_align);
        let (slot, other) = if intrinsic {
            (&self.probed, &self.shaped)
        } else {
            (&self.shaped, &self.probed)
        };
        let mut cache = slot.lock();
        let mut adopted = false;
        if cache
            .as_ref()
            .is_none_or(|cached| !cached.data.matches_text(&self.text, format))
            && let Some(cached) = &*other.lock()
        {
            *cache = Some(cached.clone());
            adopted = true;
        }
        let mut intrinsic_width = cache
            .as_ref()
            .filter(|cached| {
                cached.fonts == fonts
                    && cached.data.matches_text(&self.text, format)
                    && *cached.data.spans() == self.spans
                    && cached.constraint.single_line == constraint.single_line
            })
            .and_then(|cached| cached.intrinsic_width);
        if self.text_align.is_some() && constraint.max_width != Some(min_width.to_f32()) {
            let natural = *intrinsic_width.get_or_insert_with(|| {
                TextData::shape_spans(
                    self.text.clone(),
                    self.spans.clone(),
                    Color::WHITE,
                    format,
                    TextConstraint {
                        single_line: constraint.single_line,
                        ..TextConstraint::default()
                    },
                    TextLineLimit::default(),
                )
                .measure_info()
                .size[0] as f32
            });
            let width = natural.max(min_width.to_f32());
            constraint.max_width = Some(constraint.max_width.map_or(width, |max| width.min(max)));
        }
        let changed = match cache.as_mut() {
            Some(cached)
                if cached.fonts == fonts
                    && cached.data.matches_text(&self.text, format)
                    && *cached.data.spans() == self.spans
                    && cached.line_limit == self.line_limit
                    && cached.constraint.single_line == constraint.single_line =>
            {
                cached.intrinsic_width = intrinsic_width;
                if cached.constraint != constraint {
                    cached
                        .data
                        .relayout_with_limit(&constraint, self.line_limit);
                    cached.constraint = constraint;
                    true
                } else {
                    false
                }
            }
            _ => {
                *cache = Some(CachedText {
                    fonts,
                    intrinsic_width,
                    constraint: constraint.clone(),
                    line_limit: self.line_limit,
                    data: TextData::shape_spans(
                        self.text.clone(),
                        self.spans.clone(),
                        Color::WHITE,
                        format,
                        constraint,
                        self.line_limit,
                    ),
                });
                true
            }
        };
        let measure = cache
            .as_ref()
            .expect("text must be shaped")
            .data
            .measure_info();
        drop(cache);
        if (changed || adopted) && !intrinsic {
            // A new face can produce different glyphs at identical node bounds.
            self.paint_revision
                .with_mut(|revision| *revision = revision.wrapping_add(1));
        }
        measure
    }
}

impl compost_ui::LayoutPolicy for TextLayout {
    fn measure_eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.spans == other.spans
            && self.style == other.style
            && self.single_line == other.single_line
            && self.line_limit == other.line_limit
            && self.line_height_trim == other.line_height_trim
            && self.text_align == other.text_align
    }

    fn placement_eq(&self, other: &Self) -> bool {
        self.measure_eq(other)
    }

    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let max_width = input.parent_constraint().width().resolve_max();
        let max_height = input.parent_constraint().height().resolve_max();

        let info = self.measure_text(
            TextConstraint {
                max_width: max_width.map(|px: Px| px.to_f32()),
                max_height: max_height.map(|px: Px| px.to_f32()),
                single_line: self.single_line,
            },
            input.parent_constraint().width().min,
            input.is_intrinsic(),
        );
        let mut width = Px::from(info.size[0]);
        if input.is_min_intrinsic_width()
            && let Some(cached) = &*self.probed.lock()
        {
            width = Px::from_f32(cached.data.widest_unbroken());
        }

        Ok(LayoutResult::new(ComputedData {
            width: input.parent_constraint().width().clamp(width),
            height: input
                .parent_constraint()
                .height()
                .clamp(info.size[1].into()),
        })
        .with_text_baselines(
            Px(info.first_baseline.round() as i32),
            Px(info.last_baseline.round() as i32),
        ))
    }
}

#[derive(Clone)]
struct TextDraw {
    color: Color,
    stroke: Option<Dp>,
    strikethrough: bool,
    shadow: Option<TextShadow>,
    shaped: Arc<Mutex<Option<CachedText>>>,
    selection: Option<(SelectionSpan, TextSelectionColors)>,
    paint_revision: compost_ui::State<u64>,
}

impl PartialEq for TextDraw {
    fn eq(&self, other: &Self) -> bool {
        self.color == other.color
            && self.stroke == other.stroke
            && self.strikethrough == other.strikethrough
            && self.shadow == other.shadow
            && Arc::ptr_eq(&self.shaped, &other.shaped)
            && self.selection == other.selection
    }
}

impl TextDraw {
    fn command(&self) -> Option<TextCommand> {
        self.paint_revision.get();
        let mut data = self.shaped.lock().as_ref()?.data.clone();
        data.set_color(self.color);
        Some(TextCommand {
            data,
            offset: PxPosition::ZERO,
        })
    }
}

impl compost_ui::DrawModifierNode for TextDraw {
    fn draw(
        &self,
        ctx: &mut compost_ui::DrawModifierContext<'_, '_>,
        content: &mut dyn compost_ui::DrawModifierContent,
    ) {
        let input = &mut *ctx.render_input;
        let Some(mut drawable) = self.command() else {
            content.draw(input);
            return;
        };
        if let Some(size) = input.metadata_mut().computed_data() {
            drawable.data.set_paragraph_viewport(size);
        }
        let painted = Arc::clone(drawable.data.spans());
        spans::draw_backgrounds(
            input.metadata_mut().fragment_mut(),
            drawable.data.selection_layout(),
            &painted,
        );
        if let Some((span, colors)) = self.selection
            && let Some(range) = span.range()
        {
            let buffer = drawable.data.selection_layout();
            let rects = buffer_selection_rects(buffer, range);
            push_highlight_rects(
                input.metadata_mut().fragment_mut(),
                &rects,
                colors.background,
            );
        }

        if let Some(shadow) = self.shadow.filter(|shadow| shadow.color.a > 0.0) {
            let mut glyphs = TextCommand {
                data: drawable.data.clone(),
                offset: PxPosition::ZERO,
            };
            glyphs.data.set_only_color(shadow.color);
            let start = input.metadata_mut().fragment_mut().ops().len();
            if shadow.blur_sigma >= 2.0 {
                glyphs.data.shadow_sigma = shadow.blur_sigma.min(64.0);
                glyphs.offset = shadow.offset;
                compost_ui::DrawModifierContent::draw(&mut glyphs, input);
            } else if shadow.blur_sigma > 0.0 {
                input.draw_layer(
                    compost_ui::render::AlphaMask::Blur {
                        sigma_px: shadow.blur_sigma,
                    },
                    &mut glyphs,
                );
            } else {
                compost_ui::DrawModifierContent::draw(&mut glyphs, input);
            }
            if shadow.blur_sigma < 2.0 && shadow.offset != PxPosition::ZERO {
                for op in &mut input.metadata_mut().fragment_mut().ops_mut()[start..] {
                    op.position_override = Some(shadow.offset);
                }
            }
        }
        spans::draw_underlines(
            input.metadata_mut().fragment_mut(),
            drawable.data.selection_layout(),
            &painted,
            self.color,
        );
        let struck = self.strikethrough.then(|| drawable.data.clone());
        if let Some(width) = self.stroke {
            crate::canvas::stroke_text(input, &drawable.data, width.to_pixels_f32(), self.color);
        } else {
            input
                .metadata_mut()
                .fragment_mut()
                .push_draw_command(drawable);
        }
        if let Some(data) = struck {
            spans::draw_strikethrough(
                input.metadata_mut().fragment_mut(),
                data.selection_layout(),
                self.color,
            );
        }
        if let Some((span, colors)) = self.selection {
            span.draw_handles(input.metadata_mut().fragment_mut(), colors.handle);
        }
        content.draw(input);
    }
}

#[cfg(test)]
mod tests {
    use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
    use compost_ui::{
        State, provide_context,
        testing::{TestProbe, UiTest},
    };

    use crate::{boxed::boxed, column::column, md3::theme::material_theme, row::row};

    use super::*;

    #[cfg(target_os = "windows")]
    #[test]
    fn bold_headline_keeps_its_requested_line_height_and_native_baseline_at_fractional_density() {
        let ui = UiTest::new().scale_factor(1.5);
        ui.run(|| {
            let mut style = crate::md3::theme::MaterialTypography::default().headline_medium;
            style.font_weight = 700;
            let layout = TextData::shape_prepared(
                "Settings".into(),
                Color::BLACK,
                TextFormat::from(style).with_line_height_trim(TextLineHeightTrim::None),
                TextConstraint::default(),
                TextLineLimit::default(),
            );
            let info = layout.measure_info();
            assert_eq!(info.size, [161, 54]);
            assert_eq!(info.first_baseline, 44.390625);
            assert_eq!(
                layout
                    .selection_layout()
                    .layout_runs()
                    .next()
                    .unwrap()
                    .line_y,
                44.390625
            );
        });
    }

    #[test]
    fn a_text_tells_whether_all_of_it_had_room() {
        let mut ui = UiTest::new().viewport(80, 40);
        let (words, told) = (ui.state("short"), ui.state(None::<TextLayoutResult>));
        ui = ui.content(move || {
            material_theme().child(move || {
                text(words.get())
                    .single_line(true)
                    .overflow(TextOverflow::Ellipsis)
                    .modifier(Modifier::new().width(Dp(80.0)))
                    .on_text_layout(move |now| told.set(Some(now)));
            });
        });
        for (given, cut) in [
            ("short", false),
            ("words that have no room in here", true),
            ("other", false),
        ] {
            words.set(given);
            ui.frames(4);
            assert_eq!(told.get().map(|now| now.has_visual_overflow), Some(cut));
        }
    }

    #[test]
    fn pending_font_keeps_fallback_glyphs_drawable() {
        let ui = UiTest::new();
        let paint_revision = ui.state(0);
        ui.run(|| {
            let bytes = include_bytes!("../../assets/Roboto-Regular.ttf");
            {
                let mut fonts = write_font_system();
                fonts.db_mut().load_font_data(bytes.to_vec());
                fonts.db_mut().set_sans_serif_family("Roboto");
            }
            crate::fonts::hold_font_load(crate::fonts::Font {
                asset: compost_ui::Asset::embedded("fonts/pending-fallback-test.ttf", bytes),
                family: "Pending fallback test",
                fallback: &[],
                coverage: &[],
            });
            let shaped = Arc::new(Mutex::new(None));
            let mut style = TextStyle::default();
            style.font_family = Some("Pending fallback test");
            let layout = TextLayout {
                text: Arc::from("Fallback remains visible"),
                spans: Arc::from([]),
                single_line: false,
                line_limit: TextLineLimit::default(),
                style,
                line_height_trim: TextLineHeightTrim::None,
                text_align: None,
                shaped: shaped.clone(),
                probed: Arc::default(),
                paint_revision,
            };
            let measured = layout.measure_text(TextConstraint::default(), Px::ZERO, false);
            assert!(measured.size[0] > 0);
            let draw = TextDraw {
                stroke: None,
                strikethrough: false,
                color: Color::WHITE,
                shadow: None,
                shaped,
                selection: None,
                paint_revision,
            };
            let command = draw.command().expect("pending fonts still draw");
            let glyphs = command.data.selection_layout();
            assert!(glyphs.layout_runs().any(|line| !line.glyphs.is_empty()));
            assert_eq!(command.data.measure_info(), measured);
        });
    }

    #[test]
    fn asking_how_wide_a_text_would_be_leaves_its_drawn_lines_alone() {
        let ui = UiTest::new();
        let paint_revision = ui.state(0);
        ui.run(|| {
            let shaped = Arc::default();
            let layout = TextLayout {
                text: Arc::from("words that take more than one line"),
                spans: Arc::from([]),
                single_line: false,
                line_limit: TextLineLimit::default(),
                style: TextStyle::default(),
                line_height_trim: TextLineHeightTrim::None,
                text_align: None,
                shaped: Arc::clone(&shaped),
                probed: Arc::default(),
                paint_revision,
            };
            let narrow = TextConstraint {
                max_width: Some(80.0),
                ..TextConstraint::default()
            };
            let placed = layout.measure_text(narrow, Px::ZERO, false);
            let wide = layout.measure_text(TextConstraint::default(), Px::ZERO, true);
            assert!(wide.size[0] > placed.size[0] && wide.size[1] < placed.size[1]);
            let drawn = shaped
                .lock()
                .as_ref()
                .map(|text: &CachedText| text.data.measure_info());
            assert_eq!(drawn, Some(placed));
        });
    }

    #[compost]
    fn weighted_labels_fixture() {
        boxed().children(|| {
            row()
                .modifier(Modifier::new().width(Dp(300.0)))
                .children(|| {
                    for index in 0..3 {
                        text("Cell").modifier(Modifier::new().weight(1.0).semantics(
                            SemanticsArgs {
                                test_tag: Some(format!("weighted-label-{index}")),
                                ..SemanticsArgs::clear()
                            },
                        ));
                    }
                });
        });
    }

    #[test]
    fn weighted_text_respects_allocated_column_width() {
        let runtime = compost_ui::RuntimeSession::new();
        let _scope = runtime.enter();
        crate::test_utils::run_isolated_test(
            "md3::text::tests::weighted_text_respects_allocated_column_width",
            || {
                compost_ui::dp::set_scale_factor(1.0);
                let snapshot = UiTest::new()
                    .content(weighted_labels_fixture)
                    .viewport(400, 100)
                    .frame();
                for index in 0..3 {
                    let bounds = snapshot.node(&format!("weighted-label-{index}")).bounds();
                    assert_eq!(bounds.width, Px(100));
                    assert_eq!(bounds.x, Px(index * 100));
                }
            },
        );
    }

    #[compost]
    fn reflow_fixture(observed: TestProbe<Option<State<Dp>>>) {
        let width = remember(|| Dp(120.0));
        observed.set(Some(width));
        material_theme().child(move || {
            column().children(move || {
                boxed()
                    .modifier(Modifier::new().width(width.get()).semantics(SemanticsArgs {
                        test_tag: Some("wrapped-text".into()),
                        ..SemanticsArgs::clear()
                    }))
                    .children(|| {
                        text("Material labels stay readable when their containers resize.");
                    });
            });
        });
    }

    #[test]
    fn density_changes_remeasure_retained_content_without_state_writes() {
        let runtime = compost_ui::RuntimeSession::new();
        let _scope = runtime.enter();
        crate::test_utils::run_isolated_test(
            "md3::text::tests::density_changes_remeasure_retained_content_without_state_writes",
            || {
                compost_ui::dp::set_scale_factor(1.0);
                let observed = TestProbe::default();
                let mut session = UiTest::new()
                    .content(|| reflow_fixture(observed.clone()))
                    .viewport(500, 400);
                let original = session.frame().node("wrapped-text").bounds();
                let width = observed.get().expect("fixture state");
                compost_ui::dp::set_scale_factor(1.5);
                let scaled = session.frames(1).node("wrapped-text").bounds();
                assert_eq!(scaled.width, Px::new(180));
                assert!(scaled.height > original.height);
                assert_eq!(width.get(), Dp(120.0));
                compost_ui::dp::set_scale_factor(1.0);
                let restored = session
                    .advance(std::time::Duration::from_nanos(16_666_666))
                    .node("wrapped-text")
                    .bounds();
                assert_eq!(restored, original);
            },
        );
    }

    #[compost]
    fn color_fixture(observed: TestProbe<Option<State<compost_ui::Color>>>) {
        let color = remember(|| compost_ui::Color::BLACK);
        observed.set(Some(color));
        boxed()
            .modifier(Modifier::new().semantics(SemanticsArgs {
                test_tag: Some("color-text".into()),
                ..SemanticsArgs::clear()
            }))
            .children(move || {
                text("Accent label").color(color.get());
            });
    }

    #[test]
    fn text_color_updates_preserve_window_geometry() {
        let observed = TestProbe::default();
        let mut session = UiTest::new()
            .content(|| color_fixture(observed.clone()))
            .viewport(240, 100);
        let original = session.frame().node("color-text").bounds();
        observed.get().unwrap().set(compost_ui::Color::WHITE);
        let changed = session.frames(1).node("color-text").bounds();
        assert_eq!(changed, original);
    }

    #[compost]
    fn text_style_fixture(observed: TestProbe<Option<State<TextStyle>>>) {
        let style = remember(TextStyle::default);
        observed.set(Some(style));
        provide_context(style.get(), move || {
            column().children(|| {
                text("Title").modifier(Modifier::new().semantics(SemanticsArgs {
                    test_tag: Some("inherited-style".into()),
                    ..SemanticsArgs::clear()
                }));
                text("Title")
                    .style(TextStyle::default())
                    .modifier(Modifier::new().semantics(SemanticsArgs {
                        test_tag: Some("explicit-style".into()),
                        ..SemanticsArgs::clear()
                    }));
            });
        });
    }

    #[test]
    fn inherited_font_size_updates_only_text_without_an_explicit_style() {
        let observed = TestProbe::default();
        let mut session = UiTest::new()
            .content(|| text_style_fixture(observed.clone()))
            .viewport(240, 120);
        let initial = session.frame();
        let initial_height = initial.node("inherited-style").bounds().height;
        initial.node("explicit-style").height(initial_height.0);
        let style = observed.get().unwrap();
        style.with_mut(|style| {
            style.font_size = Dp(30.0);
            style.line_height = Some(Dp(36.0));
        });
        let updated = session.frames(1);
        assert!(updated.node("inherited-style").bounds().height > initial_height);
        updated.node("explicit-style").height(initial_height.0);
    }

    #[test]
    fn retained_text_reflows_when_its_parent_changes_width() {
        let observed = TestProbe::default();
        let mut session = UiTest::new()
            .content(|| reflow_fixture(observed.clone()))
            .viewport(500, 400);
        let narrow = session.frame().node("wrapped-text").bounds();
        observed.get().expect("fixture state").set(Dp(280.0));
        let wide = session.frames(1).node("wrapped-text").bounds();
        assert_eq!(narrow.width, Px::new(120));
        assert_eq!(wide.width, Px::new(280));
        assert!(wide.height < narrow.height);
        observed.get().expect("fixture state").set(Dp(120.0));
        let restored = session
            .advance(std::time::Duration::from_nanos(16_666_666))
            .node("wrapped-text")
            .bounds();
        assert_eq!(restored.height, narrow.height);
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "text/drawing_tests.rs"]
mod drawing_tests;

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "text/semantics_tests.rs"]
mod semantics_tests;
