use std::{
    num::NonZeroUsize,
    sync::{
        Arc, OnceLock, Weak,
        atomic::{AtomicU32, Ordering},
    },
};

use compost_ui::{
    Color, Dp, PxPosition,
    render::{DrawContext, DrawablePipeline, FrameContext},
    wgpu,
};
use glyphon::fontdb;
use lru::LruCache;
use parking_lot::{ArcRwLockReadGuard, ArcRwLockWriteGuard, Mutex, RawRwLock, RwLock};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    command::{TextCommand, TextConstraint},
    spans::TextSpan,
};

struct TextResources {
    font_system: Arc<RwLock<glyphon::FontSystem>>,
    // Read and advanced under the font-system write lock.
    font_revision: AtomicU32,
    short_layouts: Mutex<LruCache<TextLayoutKey, Arc<ShapedText>>>,
    glyph_bounds: Mutex<super::font_metrics::GlyphBoundsCache>,
}

const SHORT_LAYOUT_CAPACITY: NonZeroUsize = NonZeroUsize::new(256).unwrap();
const SHORT_TEXT_BYTES: usize = 64;

#[derive(PartialEq, Eq, Hash)]
struct TextLayoutKey {
    text: Arc<str>,
    metrics: [u32; 3],
    weight: u16,
    family: Option<&'static str>,
    italic: bool,
    features: Option<&'static str>,
    bounds: [Option<u32>; 2],
    single_line: bool,
    line_limit: TextLineLimit,
    trim: Option<TextLineHeightTrim>,
    align: Option<TextAlign>,
}

impl TextLayoutKey {
    fn new(
        text: &Arc<str>,
        format: TextFormat,
        constraint: &TextConstraint,
        line_limit: TextLineLimit,
    ) -> Self {
        let TextFormat {
            font_size,
            line_height,
            font,
            trim,
            align,
        } = format;
        Self {
            text: Arc::clone(text),
            metrics: [font_size, line_height, font.tracking].map(f32::to_bits),
            weight: font.weight,
            family: font.family,
            italic: font.italic,
            features: font.features,
            bounds: [constraint.max_width, constraint.max_height]
                .map(|bound| bound.map(f32::to_bits)),
            single_line: constraint.single_line,
            line_limit,
            trim,
            align,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextLineLimit {
    pub(crate) max_lines: Option<usize>,
    pub(crate) ellipsis: Option<bool>,
    /// Cuts the middle out rather than the end.
    pub(crate) middle: bool,
}

impl TextLineLimit {
    fn apply(self, buffer: &mut glyphon::Buffer, constraint: &TextConstraint, one_letter: bool) {
        use glyphon::cosmic_text::{Ellipsize, EllipsizeHeightLimit};

        // There is nothing to cut from a single letter: it stands out of what room it has.
        let single_line = constraint.single_line && !one_letter;
        let ellipsis = self.ellipsis.unwrap_or(single_line) && !one_letter;
        let line_height = buffer.metrics().line_height;
        // The shaper's own height limit takes a line to be as tall as its font.
        let lines = match (self.max_lines, constraint.max_height) {
            (Some(lines), Some(height)) => Some(lines.min(lines_within(height, line_height))),
            (None, Some(height)) if ellipsis => Some(lines_within(height, line_height)),
            (lines, _) => lines,
        };
        let max_height = match (lines, constraint.max_height) {
            (Some(lines), Some(height)) => Some(height.min(line_height * lines as f32)),
            (lines, height) => lines.map(|lines| line_height * lines as f32).or(height),
        };
        buffer.set_wrap(if single_line {
            glyphon::Wrap::None
        } else {
            glyphon::Wrap::WordOrGlyph
        });
        let cut = if self.middle {
            Ellipsize::Middle
        } else {
            Ellipsize::End
        };
        buffer.set_ellipsize(match (single_line, ellipsis, lines) {
            (true, true, _) => cut(EllipsizeHeightLimit::Lines(1)),
            (false, true, Some(lines)) => cut(EllipsizeHeightLimit::Lines(lines)),
            _ => Ellipsize::None,
        });
        buffer.set_size(constraint.max_width, max_height);
    }
}

fn is_one_letter(text: &str) -> bool {
    text.graphemes(true).nth(1).is_none()
}

/// How many whole lines stand within `height`, one at the least.
fn lines_within(height: f32, line_height: f32) -> usize {
    ((height / line_height + 0.001).floor() as usize).max(1)
}

fn ellipsize_last_paragraph(
    buffer: &mut glyphon::Buffer,
    fonts: &mut glyphon::FontSystem,
    attrs: &glyphon::Attrs<'_>,
    max_lines: Option<usize>,
) {
    use glyphon::cosmic_text::{Ellipsize, EllipsizeHeightLimit};

    let mut last_paragraph = None;
    let mut remaining = 0;
    for run in buffer.layout_runs().take(max_lines.unwrap_or(usize::MAX)) {
        if last_paragraph != Some(run.line_i) {
            last_paragraph = Some(run.line_i);
            remaining = 0;
        }
        remaining += 1;
    }
    let Some(last) = last_paragraph else {
        return;
    };
    let line = &buffer.lines[last];
    let clipped_mid_paragraph = line
        .layout_opt()
        .is_some_and(|layout| layout.len() > remaining);
    if !clipped_mid_paragraph && last + 1 == buffer.lines.len() {
        return;
    }

    // The shaper's ellipsis limit is per paragraph. Reflow just the last
    // visible paragraph with the lines left in the text block's budget.
    let text = if clipped_mid_paragraph {
        std::borrow::Cow::Borrowed(line.text())
    } else {
        std::borrow::Cow::Owned(format!("{}…", line.text().trim_end()))
    };
    let mut tail = glyphon::Buffer::new_empty(buffer.metrics());
    tail.set_wrap(buffer.wrap());
    tail.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(remaining)));
    tail.set_size(buffer.size().0, None);
    tail.set_text(&text, attrs, glyphon::Shaping::Advanced, line.align());
    if let Some(tail) = tail.lines.first_mut() {
        tail.set_attrs_list(line.attrs_list().clone());
    }
    tail.shape_until_scroll(fonts, false);
    if let Some(line) = tail.lines.into_iter().next() {
        buffer.lines.truncate(last + 1);
        buffer.lines[last] = line;
    }
}

impl TextResources {
    fn cached_layout(&self, key: Option<&TextLayoutKey>) -> Option<Arc<ShapedText>> {
        key.and_then(|key| self.short_layouts.lock().get(key).cloned())
    }

    fn create_layout(
        &self,
        key: Option<TextLayoutKey>,
        create: impl FnOnce(&mut glyphon::FontSystem, u32) -> Arc<ShapedText>,
    ) -> Arc<ShapedText> {
        let mut fonts = self.font_system.write();
        let revision = self.font_revision.load(Ordering::Relaxed);
        let layout = create(&mut fonts, revision);
        if let Some(key) = key {
            self.short_layouts.lock().put(key, Arc::clone(&layout));
        }
        layout
    }
}

#[cfg(not(target_family = "wasm"))]
static PRELOADED_FONTS: std::sync::Mutex<Option<std::thread::JoinHandle<glyphon::FontSystem>>> =
    std::sync::Mutex::new(None);

pub(crate) fn preload_system_fonts() {
    #[cfg(not(target_family = "wasm"))]
    {
        let mut preloaded = PRELOADED_FONTS.lock().expect("font preload lock");
        if preloaded.is_none() {
            *preloaded = std::thread::Builder::new()
                .name("compost-fonts".into())
                .spawn(|| {
                    let mut fonts = system_fonts();
                    // Matching examines installed variable-font axes. Prepare common UI
                    // weights while the renderer initializes instead of on first layout.
                    for weight in [
                        fontdb::Weight::NORMAL,
                        fontdb::Weight::MEDIUM,
                        fontdb::Weight::BOLD,
                    ] {
                        fonts.get_font_matches(&glyphon::Attrs::new().weight(weight));
                    }
                    fonts
                })
                .ok();
        }
    }
}

fn system_fonts() -> glyphon::FontSystem {
    use glyphon::cosmic_text::{Fallback, PlatformFallback};

    let mut db = glyphon::fontdb::Database::new();
    db.load_system_fonts();
    #[cfg(target_family = "wasm")]
    {
        let files: &[&'static [u8]] = include!(concat!(env!("OUT_DIR"), "/web_fonts.rs"));
        for &face in
            std::iter::once(&include_bytes!("../../../assets/Roboto-Regular.ttf").as_slice())
                .chain(files)
        {
            db.load_font_source(fontdb::Source::Binary(Arc::new(face)));
        }
    }
    let fallback = PlatformFallback.common_fallback().first().copied();
    #[cfg(target_os = "android")]
    db.load_fonts_dir("/system/fonts");
    #[cfg(target_os = "android")]
    let fallback = fallback.or(Some("Roboto"));
    #[cfg(target_os = "ios")]
    let fallback = [".SF UI", ".SF NS", "Helvetica Neue", "Helvetica", "Arial"]
        .into_iter()
        .find(|name| {
            db.query(&fontdb::Query {
                families: &[fontdb::Family::Name(name)],
                ..Default::default()
            })
            .is_some()
        })
        .or(fallback);
    if let Some(family) = fallback {
        db.set_sans_serif_family(family);
    }
    #[cfg(target_family = "wasm")]
    let platform = web_sys::window()
        .and_then(|window| window.navigator().user_agent().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    #[cfg(not(target_family = "wasm"))]
    let platform = std::env::consts::OS;
    configure_generic_fonts(&mut db, &platform);
    let system = glyphon::FontSystem::new_with_locale_and_db_and_fallback(
        sys_locale::get_locale().unwrap_or_else(|| "en-US".to_owned()),
        db,
        super::font_metrics::LocaleFallback {
            windows: platform.contains("windows"),
        },
    );
    #[cfg(target_family = "wasm")]
    if platform.contains("windows") {
        return system.with_windows_grayscale();
    }
    system
}

fn configure_generic_fonts(db: &mut fontdb::Database, platform: &str) {
    let families: [&[&str]; 3] = if platform.contains("windows") {
        [&["Segoe UI", "Arial"], &["Times New Roman"], &["Consolas"]]
    } else if platform.contains("android") {
        [
            &["Roboto", "Noto Sans"],
            &["Roboto Serif", "Noto Serif"],
            &["Roboto Mono", "Noto Sans Mono"],
        ]
    } else if platform.contains("mac") || platform.contains("ios") {
        [
            &[
                ".AppleSystemUIFont",
                ".SF UI",
                "Helvetica Neue",
                "Helvetica",
            ],
            &["Times", "Times New Roman"],
            &[".AppleSystemUIFontMonospaced", "Menlo", "Courier"],
        ]
    } else {
        [
            &["Noto Sans", "DejaVu Sans", "Arial"],
            &["Noto Serif", "DejaVu Serif", "Times New Roman"],
            &["Noto Sans Mono", "DejaVu Sans Mono", "Consolas"],
        ]
    };
    let [sans, serif, mono] = families.map(|names| {
        names.iter().copied().find(|name| {
            db.query(&fontdb::Query {
                families: &[fontdb::Family::Name(name)],
                ..Default::default()
            })
            .is_some()
        })
    });
    if let Some(name) = sans {
        db.set_sans_serif_family(name);
    } else if cfg!(target_family = "wasm") {
        db.set_sans_serif_family("Roboto");
    }
    if let Some(name) = serif {
        db.set_serif_family(name);
    }
    if let Some(name) = mono {
        db.set_monospace_family(name);
    }
}

impl Default for TextResources {
    fn default() -> Self {
        #[cfg(not(target_family = "wasm"))]
        let preloaded = PRELOADED_FONTS
            .lock()
            .expect("font preload lock")
            .take()
            .and_then(|scan| scan.join().ok());
        #[cfg(target_family = "wasm")]
        let preloaded = None;
        Self {
            font_system: Arc::new(RwLock::new(preloaded.unwrap_or_else(system_fonts))),
            font_revision: AtomicU32::new(1),
            glyph_bounds: Mutex::new(LruCache::sparse(NonZeroUsize::new(1024).unwrap())),
            short_layouts: Mutex::new(LruCache::sparse(SHORT_LAYOUT_CAPACITY)),
        }
    }
}

pub(crate) fn color_to_glyphon(color: Color) -> glyphon::Color {
    let [r, g, b, a] = color.to_srgba8();
    glyphon::Color::rgba(r, g, b, a)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TextFont {
    weight: u16,
    tracking: f32,
    family: Option<&'static str>,
    italic: bool,
    features: Option<&'static str>,
}

impl TextFont {
    fn slant(self) -> glyphon::Style {
        if self.italic {
            glyphon::Style::Italic
        } else {
            glyphon::Style::Normal
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextFormat {
    font_size: f32,
    line_height: f32,
    font: TextFont,
    trim: Option<TextLineHeightTrim>,
    align: Option<TextAlign>,
}

/// Horizontal placement of lines within their paragraph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// Align to the leading edge for the paragraph's writing direction.
    #[default]
    Start,
    /// Align to the trailing edge for the paragraph's writing direction.
    End,
    /// Center each line in the paragraph.
    Center,
    /// Align to the physical left edge.
    Left,
    /// Align to the physical right edge.
    Right,
    /// Distribute word spacing to fill wrapped lines.
    Justify,
}

impl TextAlign {
    fn shaping_alignment(self) -> Option<glyphon::cosmic_text::Align> {
        use glyphon::cosmic_text::Align;
        match self {
            Self::Start => None,
            Self::End => Some(Align::End),
            Self::Center => Some(Align::Center),
            Self::Left => Some(Align::Left),
            Self::Right => Some(Align::Right),
            Self::Justify => Some(Align::Justified),
        }
    }
}

/// Whether to trim line-height spacing at the top and bottom of a text block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextLineHeightTrim {
    /// Keep the requested outer spacing and leave room for the first and last glyphs.
    #[default]
    None,
    /// Use the natural font metrics above the first line and below the last line.
    Both,
}

impl TextFormat {
    pub(crate) fn new(
        font_size: Dp,
        line_height: Dp,
        weight: u16,
        letter_spacing: Dp,
        family: Option<&'static str>,
    ) -> Self {
        let font_size = font_size.to_pixels_f32();
        Self {
            font_size,
            line_height: line_height.to_pixels_f32(),
            trim: None,
            align: None,
            font: TextFont {
                weight: weight.clamp(1, 1000),
                tracking: if font_size > 0.0 {
                    letter_spacing.to_pixels_f32() / font_size
                } else {
                    0.0
                },
                family,
                italic: false,
                features: None,
            },
        }
    }

    pub(crate) fn with_features(mut self, features: Option<&'static str>) -> Self {
        self.font.features = features;
        self
    }

    pub(crate) fn with_italic(mut self, italic: bool) -> Self {
        self.font.italic = italic;
        self
    }

    pub(crate) fn with_line_height_trim(mut self, trim: TextLineHeightTrim) -> Self {
        self.trim = Some(trim);
        self
    }

    pub(crate) fn with_alignment(mut self, align: Option<TextAlign>) -> Self {
        self.align = align;
        self
    }

    pub(crate) fn family(&self) -> Option<&'static str> {
        self.font.family
    }

    pub(crate) fn empty_line_bottom(&self) -> f32 {
        let mut fonts = shaping_fonts();
        let Some((ascent, descent)) = self.natural_font_extents(&mut fonts) else {
            return self.line_height;
        };
        // The face stands in the middle of the line, its height a whole number of pixels, and the leading and the
        // face's descent can reach below it.
        let natural_height = (ascent + descent).round().max(1.0);
        let baseline = ascent + (self.line_height - natural_height) * 0.5;
        (baseline + descent + (self.line_height - self.font_size) * 0.5).floor()
    }

    fn natural_font_extents(&self, fonts: &mut glyphon::FontSystem) -> Option<(f32, f32)> {
        let attrs = glyphon::Attrs::new()
            .family(font_family(self.font.family))
            .weight(glyphon::Weight(self.font.weight))
            .style(self.font.slant());
        let matches = fonts.get_font_matches(&attrs);
        let face = glyphon::cosmic_text::fallback::FontFallbackIter::new(
            fonts,
            &matches,
            &[&attrs.family],
            &[],
            "",
            attrs.weight,
        )
        .next()?;
        let (ascent, descent) = super::font_metrics::line_extents(&face);
        Some((ascent * self.font_size, descent * self.font_size))
    }
}

/// Borrows the font system owned by the active runtime session.
pub fn read_font_system() -> ArcRwLockReadGuard<RawRwLock, glyphon::FontSystem> {
    compost_ui::runtime_resource::<TextResources>()
        .font_system
        .read_arc()
}

/// Mutably borrows the font system owned by the active runtime session.
pub fn write_font_system() -> ArcRwLockWriteGuard<RawRwLock, glyphon::FontSystem> {
    let resources = compost_ui::runtime_resource::<TextResources>();
    let fonts = resources.font_system.write_arc();
    let revision = resources.font_revision.load(Ordering::Relaxed);
    resources.font_revision.store(
        revision.checked_add(1).expect("font revision exhausted"),
        Ordering::Relaxed,
    );
    resources.short_layouts.lock().clear();
    resources.glyph_bounds.lock().clear();
    fonts
}

pub(crate) fn shaping_fonts() -> ArcRwLockWriteGuard<RawRwLock, glyphon::FontSystem> {
    compost_ui::runtime_resource::<TextResources>()
        .font_system
        .write_arc()
}

pub(crate) fn font_revision() -> u32 {
    compost_ui::runtime_resource::<TextResources>()
        .font_revision
        .load(Ordering::Relaxed)
}

/// Renders shaped text with a shared glyph atlas.
pub struct GlyphonTextRender {
    atlas: glyphon::TextAtlas,
    cache: glyphon::Cache,
    swash_cache: glyphon::SwashCache,
    msaa: wgpu::MultisampleState,
    renderers: Vec<TextBatch>,
    next_renderer: usize,
    viewports: Vec<glyphon::Viewport>,
    active_viewports: usize,
}

struct TextBatch {
    renderer: glyphon::TextRenderer,
    areas: Vec<PreparedArea>,
    resolution: Option<glyphon::Resolution>,
}

struct PreparedArea {
    layout: Weak<ShapedText>,
    paragraph_bounds: Option<glyphon::TextBounds>,
    origin: PxPosition,
    scale: f32,
    color: Color,
    shadow_sigma: f32,
}

impl GlyphonTextRender {
    /// Creates a text pipeline for the target format and sample count.
    pub fn new(
        gpu: &wgpu::Device,
        queue: &wgpu::Queue,
        config: &wgpu::SurfaceConfiguration,
        sample_count: u32,
        space: compost_ui::render::SceneBlendSpace,
    ) -> Self {
        let cache = glyphon::Cache::new(gpu);
        let mode = if space == compost_ui::render::SceneBlendSpace::Srgb {
            glyphon::ColorMode::Web
        } else {
            glyphon::ColorMode::Accurate
        };
        let atlas = glyphon::TextAtlas::with_color_mode(gpu, queue, &cache, config.format, mode);
        let swash_cache = glyphon::SwashCache::new();
        let msaa = wgpu::MultisampleState {
            count: sample_count,
            mask: !0,
            alpha_to_coverage_enabled: false,
        };
        let mut pipeline = Self {
            atlas,
            cache,
            swash_cache,
            msaa,
            renderers: Vec::new(),
            next_renderer: 0,
            viewports: Vec::new(),
            active_viewports: 0,
        };
        // Compiles the text render pipeline now rather than on the first text draw.
        pipeline.push_renderer(gpu);
        pipeline
    }

    fn push_renderer(&mut self, device: &wgpu::Device) {
        self.renderers.push(TextBatch {
            renderer: glyphon::TextRenderer::new(
                &mut self.atlas,
                device,
                self.msaa,
                compost_ui::render::ui_stencil_state(),
            ),
            areas: Vec::new(),
            resolution: None,
        });
    }
}

impl DrawablePipeline<TextCommand> for GlyphonTextRender {
    fn begin_frame(&mut self, _context: &FrameContext<'_>) {
        self.next_renderer = 0;
        self.active_viewports = 0;
        self.atlas.trim();
    }

    fn draw(&mut self, context: &mut DrawContext<TextCommand>) {
        if context.commands.is_empty() {
            return;
        }

        let areas = context.commands.iter().map(|(command, geometry)| {
            let origin = geometry.local_to_window.map_point(command.offset);
            (&command.data, origin, geometry.local_to_window.scale())
        });

        // Batches in one submission need distinct buffers because queued
        // uploads precede all of its draw commands. Reuse them across frames.
        if self.next_renderer == self.renderers.len() {
            self.push_renderer(context.device);
        }
        let batch = &mut self.renderers[self.next_renderer];
        self.next_renderer += 1;
        let resolution = glyphon::Resolution {
            width: context.target_size.width.positive(),
            height: context.target_size.height.positive(),
        };
        // Uniforms referenced by earlier draws must keep their resolution until submission.
        let viewport_index = self.viewports[..self.active_viewports]
            .iter()
            .position(|viewport| viewport.resolution() == resolution)
            .unwrap_or_else(|| {
                let index = self.active_viewports;
                if index == self.viewports.len() {
                    self.viewports
                        .push(glyphon::Viewport::new(context.device, &self.cache));
                }
                self.viewports[index].update(context.queue, resolution);
                self.active_viewports += 1;
                index
            });
        let viewport = &self.viewports[viewport_index];
        let unchanged = batch.resolution == Some(resolution)
            && batch.areas.len() == areas.len()
            && batch
                .areas
                .iter()
                .zip(areas.clone())
                .all(|(old, (data, origin, scale))| {
                    old.layout.as_ptr() == Arc::as_ptr(&data.layout)
                        && old.paragraph_bounds == data.paragraph_bounds
                        && old.origin == origin
                        && old.scale == scale
                        && old.color == data.current_color
                        && old.shadow_sigma == data.shadow_sigma
                });
        if !unchanged || !batch.renderer.reuse_prepared(&mut self.atlas) {
            batch.areas.clear();
            let text_areas = areas.map(|(data, origin, scale)| {
                batch.areas.push(PreparedArea {
                    layout: Arc::downgrade(&data.layout),
                    paragraph_bounds: data.paragraph_bounds,
                    origin,
                    scale,
                    color: data.current_color,
                    shadow_sigma: data.shadow_sigma,
                });
                (data.text_area(origin, scale), data.shadow_sigma * scale)
            });
            let mut font_system = shaping_fonts();
            batch
                .renderer
                .prepare_with_shadows(
                    context.device,
                    context.queue,
                    &mut font_system,
                    &mut self.atlas,
                    viewport,
                    text_areas,
                    &mut self.swash_cache,
                )
                .expect("glyphon prepare failed");
            batch.resolution = Some(resolution);
        }

        batch
            .renderer
            .render(&self.atlas, viewport, context.render_pass)
            .expect("glyphon render failed");
    }
}

/// Text data for rendering, including buffer and size.
#[derive(Debug, Clone)]
pub struct TextData {
    layout: Arc<ShapedText>,
    paragraph_bounds: Option<glyphon::TextBounds>,
    base_color: Color,
    current_color: Color,
    text: Arc<str>,
    format: TextFormat,
    is_buffer_backed: bool,
    base_span_colors: SpanColors,
    span_opacity: f32,
    pub(crate) shadow_sigma: f32,
    spans: Arc<[TextSpan]>,
}

#[derive(Debug, Clone)]
struct ShapedText {
    buffer: glyphon::Buffer,
    ink_bounds: OnceLock<glyphon::TextBounds>,
    measure: TextMeasureInfo,
    font_revision: u32,
    block_format: Option<TextFormat>,
    /// Where an editor's first line ends, which is how tall it stands with a single line.
    line_bottom: Option<f32>,
}

/// What stands above and below a face in a line of `line_height`. A face that rounds down shares out the height it gave
/// up as well.
pub(crate) fn shared_leading(line_height: f32, above: f32, below: f32) -> f32 {
    let natural = (above + below).min((above + below).round());
    (line_height - natural) * 0.5
}

impl ShapedText {
    fn new(buffer: glyphon::Buffer, font_revision: u32) -> Self {
        let measure = TextMeasureInfo::from_buffer(&buffer);
        Self {
            buffer,
            ink_bounds: OnceLock::new(),
            measure,
            font_revision,
            block_format: None,
            line_bottom: None,
        }
    }

    fn reshape(&mut self, fonts: &mut glyphon::FontSystem) {
        self.ink_bounds.take();
        self.buffer.shape_until_scroll(fonts, false);
        self.measure = TextMeasureInfo::from_buffer(&self.buffer);
        self.apply_line_metrics(fonts);
    }

    fn apply_line_metrics(&mut self, fonts: &mut glyphon::FontSystem) {
        let Some(format) = self.block_format else {
            return;
        };
        if format.align.is_some()
            && let Some(width) = self.buffer.size().0
        {
            self.measure.size[0] = width.ceil() as u32;
        }
        let Some(trim) = format.trim else {
            return;
        };
        let line_height = self.buffer.metrics().line_height;
        let trim_outer = trim == TextLineHeightTrim::Both || line_height <= format.font_size;
        let empty = self.buffer.lines.len() == 1 && self.buffer.lines[0].text().is_empty();
        let count = self.measure.line_count;
        let mut faces = super::font_metrics::LineFaces::default();
        let mut default_extents = None;
        let mut index = 0;
        let mut top = 0.0;
        for paragraph in &mut self.buffer.lines {
            if index >= count {
                break;
            }
            paragraph.set_layout_line_metrics(|line| {
                if index >= count {
                    return None;
                }
                let mut ascent = f32::NEG_INFINITY;
                let mut descent = f32::NEG_INFINITY;
                let mut include = |above: f32, below: f32| {
                    let leading = shared_leading(line_height, above, below);
                    ascent = ascent.max(if trim_outer && index == 0 {
                        above
                    } else {
                        above + leading
                    });
                    descent = descent.max(if trim_outer && index + 1 == count {
                        below
                    } else {
                        below + leading
                    });
                };
                if !faces.for_each(line, fonts, &mut include) {
                    let (above, below) = *default_extents.get_or_insert_with(|| {
                        format
                            .natural_font_extents(fonts)
                            .unwrap_or((format.font_size, 0.0))
                    });
                    include(above, below);
                }
                let (height, baseline, drawn) = if empty {
                    let (above, below) = default_extents.unwrap_or((format.font_size, 0.0));
                    let natural = (above + below).round().max(1.0);
                    let height = if trim_outer {
                        natural
                    } else {
                        natural.max(line_height)
                    };
                    let baseline = above + (height - natural) * 0.5;
                    (height, baseline, baseline)
                } else {
                    // The line's rounded height moves the baseline it reports, not where its glyphs stand.
                    let height = (ascent + descent).round().max(0.0);
                    (height, height - descent, ascent)
                };
                if index == 0 {
                    self.measure.first_baseline = baseline;
                }
                self.measure.last_baseline = top + baseline;
                top += height;
                index += 1;
                Some((
                    height,
                    drawn,
                    if empty {
                        0.0
                    } else {
                        height - (ascent + descent)
                    },
                ))
            });
        }
        self.measure.size[1] = top.ceil() as u32;
    }

    fn resize(
        &mut self,
        constraint: &TextConstraint,
        line_limit: TextLineLimit,
        fonts: &mut glyphon::FontSystem,
    ) {
        let one_letter = self.buffer.lines.len() == 1 && is_one_letter(self.buffer.lines[0].text());
        line_limit.apply(&mut self.buffer, constraint, one_letter);
        self.reshape(fonts);
    }
}

/// Measurements of the visible glyph layout.
#[derive(Debug, Clone, PartialEq, Copy)]
#[allow(dead_code)]
pub struct TextMeasureInfo {
    /// The computed size of the text area.
    pub size: [u32; 2],
    /// Baseline offset of the first visible line.
    pub first_baseline: f32,
    /// Baseline offset of the last visible line.
    pub last_baseline: f32,
    /// Number of visible layout lines.
    pub line_count: u32,
}

impl TextMeasureInfo {
    fn from_buffer(buffer: &glyphon::Buffer) -> Self {
        let mut width = 0.0_f32;
        let mut first_baseline = 0.0;
        let mut last_baseline = 0.0;
        let mut line_count = 0;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            if line_count == 0 {
                first_baseline = run.line_y;
            }
            last_baseline = run.line_y;
            line_count += 1;
        }
        if buffer.lines.iter().any(|line| {
            line.layout_opt().is_some_and(|runs| runs.len() > 1)
                || matches!(
                    line.align(),
                    Some(
                        glyphon::cosmic_text::Align::Center
                            | glyphon::cosmic_text::Align::Right
                            | glyphon::cosmic_text::Align::End
                    )
                )
        }) || cut_short(buffer)
        {
            width = buffer.size().0.unwrap_or(width);
        }
        // A letter wider than the lines are allowed to be sticks out of them, and is still drawn whole.
        if buffer.wrap() != glyphon::Wrap::None {
            width = buffer.size().0.map_or(width, |most| width.min(most));
        }
        Self {
            size: [
                width.ceil() as u32,
                (line_count as f32 * buffer.metrics().line_height).ceil() as u32,
            ],
            first_baseline,
            last_baseline,
            line_count,
        }
    }
}

/// Whether an ellipsis stands for words that had no room.
fn cut_short(buffer: &glyphon::Buffer) -> bool {
    let (Some(room), size) = (buffer.size().0, buffer.metrics().font_size) else {
        return false;
    };
    buffer.ellipsize() != glyphon::cosmic_text::Ellipsize::None
        && buffer.lines.iter().any(|line| {
            let spans = line.shape_opt().map(|line| &line.spans);
            let words = spans.into_iter().flatten().flat_map(|span| &span.words);
            words.map(|word| word.width(size)).sum::<f32>() > room
        })
}

type SpanColors = Option<Arc<Vec<Option<glyphon::Color>>>>;

/// The color of each glyph, when any has one of its own.
fn span_colors(buffer: &glyphon::Buffer) -> SpanColors {
    let colors: Vec<_> = buffer
        .lines
        .iter()
        .flat_map(|line| line.layout_opt().into_iter().flatten())
        .flat_map(|line| line.glyphs.iter().map(|glyph| glyph.color_opt))
        .collect();
    colors.iter().any(Option::is_some).then(|| Arc::new(colors))
}

fn buffer_lines_eq(lhs: &[glyphon::BufferLine], rhs: &[glyphon::BufferLine]) -> bool {
    lhs.len() == rhs.len()
        && lhs.iter().zip(rhs.iter()).all(|(a, b)| {
            a.text() == b.text()
                && a.attrs_list() == b.attrs_list()
                && a.align() == b.align()
                && a.layout_opt().map(Vec::as_slice).unwrap_or(&[])
                    == b.layout_opt().map(Vec::as_slice).unwrap_or(&[])
        })
}

impl PartialEq for TextData {
    fn eq(&self, other: &Self) -> bool {
        if self.base_color != other.base_color
            || self.paragraph_bounds != other.paragraph_bounds
            || self.current_color != other.current_color
            || self.is_buffer_backed != other.is_buffer_backed
            || self.span_opacity != other.span_opacity
            || self.shadow_sigma != other.shadow_sigma
            || self.format != other.format
            || self.text != other.text
            || self.spans != other.spans
        {
            return false;
        }
        if Arc::ptr_eq(&self.layout, &other.layout) {
            return true;
        }
        self.layout.measure == other.layout.measure
            && self.layout.buffer.wrap() == other.layout.buffer.wrap()
            && self.layout.buffer.ellipsize() == other.layout.buffer.ellipsize()
            && self.layout.buffer.scroll() == other.layout.buffer.scroll()
            && (!self.is_buffer_backed
                || buffer_lines_eq(&self.layout.buffer.lines, &other.layout.buffer.lines))
    }
}

impl TextData {
    pub(crate) fn shares_layout(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.layout, &other.layout)
    }

    pub(crate) fn selection_layout(&self) -> &glyphon::Buffer {
        &self.layout.buffer
    }

    /// How many lines show, and whether there was more than had room.
    pub(crate) fn outcome(&self) -> (usize, bool) {
        let buffer = &self.layout.buffer;
        let (mut count, mut last, mut widest) = (0, 0, 0.0_f32);
        for run in buffer.layout_runs() {
            count += 1;
            last = run.line_i;
            widest = widest.max(run.line_w);
        }
        let cut = if buffer.wrap() == glyphon::Wrap::None {
            cut_short(buffer) || buffer.size().0.is_some_and(|room| widest > room)
        } else {
            last + 1 < buffer.lines.len()
        };
        (count, cut)
    }

    pub(crate) fn natural_font_extents(
        &self,
        fonts: &mut glyphon::FontSystem,
    ) -> Option<(f32, f32)> {
        self.format.natural_font_extents(fonts)
    }

    pub(crate) fn shape(
        text: String,
        color: Color,
        format: impl Into<TextFormat>,
        constraint: TextConstraint,
    ) -> Self {
        let format = format.into();
        crate::fonts::prepare(&text, format.family());
        Self::shape_prepared(
            text.into(),
            color,
            format,
            constraint,
            TextLineLimit::default(),
        )
    }

    pub(crate) fn shape_prepared(
        text: Arc<str>,
        color: Color,
        format: TextFormat,
        constraint: TextConstraint,
        line_limit: TextLineLimit,
    ) -> Self {
        Self::shape_spans(text, Arc::from([]), color, format, constraint, line_limit)
    }

    pub(crate) fn shape_spans(
        text: Arc<str>,
        spans: Arc<[TextSpan]>,
        color: Color,
        format: TextFormat,
        constraint: TextConstraint,
        line_limit: TextLineLimit,
    ) -> Self {
        let resources = compost_ui::runtime_resource::<TextResources>();
        let key = (text.len() <= SHORT_TEXT_BYTES && spans.is_empty())
            .then(|| TextLayoutKey::new(&text, format, &constraint, line_limit));
        let layout = resources.cached_layout(key.as_ref()).unwrap_or_else(|| {
            resources.create_layout(key, |fonts, revision| {
                Self::build_layout(
                    fonts,
                    revision,
                    &text,
                    &spans,
                    format,
                    &constraint,
                    line_limit,
                )
            })
        });
        let base_span_colors = (!spans.is_empty())
            .then(|| span_colors(&layout.buffer))
            .flatten();
        Self {
            layout,
            paragraph_bounds: None,
            base_color: color,
            current_color: color,
            text,
            format,
            is_buffer_backed: false,
            base_span_colors,
            span_opacity: 1.0,
            shadow_sigma: 0.0,
            spans,
        }
    }

    pub(crate) fn matches_text(&self, text: &str, format: TextFormat) -> bool {
        self.text.as_ref() == text && self.format == format
    }

    pub(crate) fn relayout_with_limit(
        &mut self,
        constraint: &TextConstraint,
        line_limit: TextLineLimit,
    ) {
        let resources = compost_ui::runtime_resource::<TextResources>();
        let key = (self.text.len() <= SHORT_TEXT_BYTES && self.spans.is_empty())
            .then(|| TextLayoutKey::new(&self.text, self.format, constraint, line_limit));
        self.layout = resources.cached_layout(key.as_ref()).unwrap_or_else(|| {
            resources.create_layout(key, |fonts, revision| {
                if self.layout.font_revision == revision
                    && !(line_limit.ellipsis == Some(true) && !constraint.single_line)
                {
                    Arc::make_mut(&mut self.layout).resize(constraint, line_limit, fonts);
                    Arc::clone(&self.layout)
                } else {
                    Self::build_layout(
                        fonts,
                        revision,
                        &self.text,
                        &self.spans,
                        self.format,
                        constraint,
                        line_limit,
                    )
                }
            })
        });
        if !self.spans.is_empty() {
            self.base_span_colors = span_colors(&self.layout.buffer);
            self.span_opacity = 1.0;
        }
    }

    pub(crate) fn spans(&self) -> &Arc<[TextSpan]> {
        &self.spans
    }

    /// An editor's text, its lines standing as they do in a paragraph of the same height.
    pub(crate) fn from_editor_buffer(
        mut text_buffer: glyphon::Buffer,
        fonts: &mut glyphon::FontSystem,
    ) -> Self {
        let line_height = text_buffer.metrics().line_height;
        let mut faces = super::font_metrics::LineFaces::default();
        let mut line_bottom = None;
        for paragraph in &mut text_buffer.lines {
            paragraph.set_layout_line_metrics(|line| {
                let (mut ascent, mut descent) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
                let mut reach = f32::NEG_INFINITY;
                if !faces.for_each(line, fonts, |above, below| {
                    let leading = shared_leading(line_height, above, below);
                    ascent = ascent.max(above + leading);
                    descent = descent.max(below + leading);
                    // The line ends where the face's own height puts it, not the height it rounds down to.
                    reach = reach.max(below + (line_height - above - below) * 0.5);
                }) {
                    line_bottom.get_or_insert(line_height);
                    return None;
                }
                let height = (ascent + descent).round();
                line_bottom.get_or_insert((height - descent + reach.min(descent)).floor());
                Some((height, ascent, height - (ascent + descent)))
            });
        }
        let mut data = Self::from_buffer(text_buffer);
        Arc::make_mut(&mut data.layout).line_bottom = line_bottom;
        data
    }

    /// Builds [`TextData`] directly from a pre-shaped glyphon buffer.
    pub fn from_buffer(text_buffer: glyphon::Buffer) -> Self {
        let base_span_colors = span_colors(&text_buffer);
        let metrics = text_buffer.metrics();
        Self {
            layout: Arc::new(ShapedText::new(text_buffer, 0)),
            paragraph_bounds: None,
            base_color: Color::WHITE,
            current_color: Color::WHITE,
            text: Arc::from(""),
            format: TextFormat {
                font_size: metrics.font_size,
                line_height: metrics.line_height,
                trim: None,
                align: None,
                font: TextFont {
                    weight: 400,
                    tracking: 0.0,
                    family: None,
                    italic: false,
                    features: None,
                },
            },
            is_buffer_backed: true,
            base_span_colors,
            span_opacity: 1.0,
            shadow_sigma: 0.0,
            spans: Arc::from([]),
        }
    }

    pub(crate) fn paint_bounds(&self) -> glyphon::TextBounds {
        let [width, height] = self.layout.measure.size;
        self.paragraph_bounds.unwrap_or(glyphon::TextBounds {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        })
    }

    pub(crate) fn set_paragraph_viewport(&mut self, size: compost_ui::ComputedData) {
        let [width, height] = self.layout.measure.size;
        let overflow = width > size.width.positive()
            || height > size.height.positive()
            || cut_short(&self.layout.buffer);
        let bounds = if overflow {
            glyphon::TextBounds {
                left: 0,
                top: 0,
                right: size.width.0,
                bottom: size.height.0,
            }
        } else {
            *self.layout.ink_bounds.get_or_init(|| {
                let resources = compost_ui::runtime_resource::<TextResources>();
                let mut fonts = resources.font_system.write();
                let mut glyph_bounds = resources.glyph_bounds.lock();
                super::font_metrics::paragraph_paint_bounds(
                    &self.layout.buffer,
                    width,
                    height,
                    &mut fonts,
                    &mut glyph_bounds,
                )
            })
        };
        self.paragraph_bounds = Some(bounds);
    }

    pub(crate) fn text_area(&'_ self, start_pos: PxPosition, scale: f32) -> glyphon::TextArea<'_> {
        let local = self.paint_bounds();
        let pad = (3.0 * self.shadow_sigma * scale).ceil();
        let bounds = glyphon::TextBounds {
            left: (start_pos.x + local.left as f32 * scale - pad).floor() as i32,
            top: (start_pos.y + local.top as f32 * scale - pad).floor() as i32,
            right: (start_pos.x + local.right as f32 * scale + pad).ceil() as i32,
            bottom: (start_pos.y + local.bottom as f32 * scale + pad).ceil() as i32,
        };
        glyphon::TextArea {
            buffer: &self.layout.buffer,
            left: start_pos.x - self.layout.buffer.scroll().horizontal * scale,
            top: start_pos.y,
            scale,
            bounds,
            default_color: color_to_glyphon(self.current_color),
            custom_glyphs: &[],
        }
    }

    pub(crate) fn set_scroll(&mut self, scroll: glyphon::cosmic_text::Scroll) {
        if self.layout.buffer.scroll() == scroll {
            return;
        }
        let layout = Arc::make_mut(&mut self.layout);
        layout.buffer.set_scroll(scroll);
        layout.reshape(&mut shaping_fonts());
    }

    fn build_layout(
        font_system: &mut glyphon::FontSystem,
        font_revision: u32,
        text: &str,
        spans: &[TextSpan],
        format: TextFormat,
        constraint: &TextConstraint,
        line_limit: TextLineLimit,
    ) -> Arc<ShapedText> {
        let TextFormat {
            font_size,
            line_height,
            font,
            ..
        } = format;
        let mut text_buffer =
            glyphon::Buffer::new_empty(glyphon::Metrics::new(font_size, line_height));
        line_limit.apply(&mut text_buffer, constraint, is_one_letter(text));
        let single_line = (constraint.single_line && text.contains(['\r', '\n']))
            .then(|| text.replace(['\r', '\n'], " "));
        let attrs = glyphon::Attrs::new()
            .family(font_family(font.family))
            .weight(glyphon::Weight(font.weight))
            .style(font.slant())
            .font_features(font_features(font.features))
            .letter_spacing(font.tracking);
        text_buffer.set_text(
            single_line.as_deref().unwrap_or(text),
            &attrs,
            glyphon::Shaping::Advanced,
            format.align.and_then(TextAlign::shaping_alignment),
        );
        super::spans::apply(&mut text_buffer, spans, &attrs, font_size);
        text_buffer.shape_until_scroll(font_system, false);
        if line_limit.ellipsis == Some(true) && !constraint.single_line {
            ellipsize_last_paragraph(&mut text_buffer, font_system, &attrs, line_limit.max_lines);
        }
        let mut layout = ShapedText::new(text_buffer, font_revision);
        layout.block_format = (format.trim.is_some() || format.align.is_some()).then_some(format);
        if layout.block_format.is_some() {
            layout.apply_line_metrics(font_system);
        }
        Arc::new(layout)
    }

    pub(crate) fn set_color(&mut self, color: Color) {
        self.base_color = color;
        self.current_color = color;
    }

    /// Draws every glyph in `color`, also those of a span with a color of its own.
    pub(crate) fn set_only_color(&mut self, color: Color) {
        self.set_color(color);
        if self.base_span_colors.take().is_some() {
            for line in &mut Arc::make_mut(&mut self.layout).buffer.lines {
                line.map_layout_glyph_colors(|_| None);
            }
        }
    }

    /// How tall an editor of this text stands. With a single line it ends where that line does, as Compose has it.
    pub(crate) fn editor_height(&self, format: TextFormat, single_line: bool) -> u32 {
        let height = self.layout.measure.size[1];
        if !single_line {
            return height;
        }
        let empty =
            self.layout.buffer.lines.len() == 1 && self.layout.buffer.lines[0].text().is_empty();
        let bottom = if empty {
            Some(format.empty_line_bottom())
        } else {
            self.layout.line_bottom
        };
        bottom.map_or(height, |bottom| bottom.max(0.0) as u32)
    }

    /// How wide the widest part of this text is that a line may not break within.
    pub(crate) fn widest_unbroken(&self) -> f32 {
        let lines = self.layout.buffer.lines.iter();
        let size = self.layout.buffer.metrics().font_size;
        lines
            .filter_map(|line| line.shape_opt())
            .flat_map(|line| &line.spans)
            .flat_map(|span| &span.words)
            .map(|word| word.width(size))
            .fold(0.0, f32::max)
            .ceil()
    }

    pub(crate) fn measure_info(&self) -> TextMeasureInfo {
        self.layout.measure
    }

    pub(crate) fn apply_opacity(&mut self, opacity: f32) {
        let opacity = opacity.clamp(0.0, 1.0);
        let target_alpha = (self.base_color.a * opacity).clamp(0.0, 1.0);
        let target_color = self.base_color.with_alpha(target_alpha);
        if (target_color.a - self.current_color.a).abs() <= f32::EPSILON
            && (target_color.r - self.current_color.r).abs() <= f32::EPSILON
            && (target_color.g - self.current_color.g).abs() <= f32::EPSILON
            && (target_color.b - self.current_color.b).abs() <= f32::EPSILON
            && self.span_opacity == opacity
        {
            return;
        }

        self.current_color = target_color;
        if let Some(colors) = &self.base_span_colors {
            let mut colors = colors.iter();
            for line in &mut Arc::make_mut(&mut self.layout).buffer.lines {
                line.map_layout_glyph_colors(|_| {
                    colors.next().copied().flatten().map(|color| {
                        glyphon::Color::rgba(
                            color.r(),
                            color.g(),
                            color.b(),
                            (f32::from(color.a()) * opacity).round() as u8,
                        )
                    })
                });
            }
        }
        self.span_opacity = opacity;
    }
}

/// The features named in `settings`, in the way of CSS without its quotes.
pub(crate) fn font_features(settings: Option<&str>) -> glyphon::cosmic_text::FontFeatures {
    let mut features = glyphon::cosmic_text::FontFeatures::new();
    for setting in settings.unwrap_or_default().split(',') {
        let mut words = setting.split_whitespace();
        let tag = words
            .next()
            .and_then(|tag| <&[u8; 4]>::try_from(tag.as_bytes()).ok());
        if let Some(tag) = tag {
            let value = words
                .next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(1);
            features.set(glyphon::cosmic_text::FeatureTag::new(tag), value);
        }
    }
    features
}

pub(super) fn font_family(name: Option<&str>) -> fontdb::Family<'_> {
    match name {
        None | Some("sans-serif") => fontdb::Family::SansSerif,
        Some("serif") => fontdb::Family::Serif,
        Some("monospace") => fontdb::Family::Monospace,
        Some("cursive") => fontdb::Family::Cursive,
        Some("fantasy") => fontdb::Family::Fantasy,
        Some(name) => fontdb::Family::Name(name),
    }
}

#[cfg(test)]
mod tests {
    use compost_ui::Color;

    use crate::md3::theme::MaterialTypography;

    use super::{TextConstraint, TextData, TextLineHeightTrim, TextLineLimit};

    #[test]
    fn features_are_read_with_the_value_after_them() {
        let read: Vec<_> = super::font_features(Some("tnum, ss01 0,long1, zero"))
            .iter()
            .map(|feature| (feature.tag, feature.value))
            .collect();
        let tag = |tag| glyphon::cosmic_text::FeatureTag::new(tag);
        assert_eq!(
            read,
            [(tag(b"ss01"), 0), (tag(b"tnum"), 1), (tag(b"zero"), 1)]
        );
    }

    #[test]
    fn constrained_paragraph_clips_glyphs_at_the_viewport_edge() {
        use compost_ui::{ComputedData, Px, PxPosition};

        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let mut data = TextData::shape(
            "The paragraph extends beyond its viewport".into(),
            Color::BLACK,
            MaterialTypography::default().body_large,
            TextConstraint::default(),
        );
        let measure = data.measure_info();
        assert!(measure.size[0] > 40);
        let viewport = ComputedData {
            width: Px(40),
            height: Px(measure.size[1] as i32),
        };
        data.set_paragraph_viewport(viewport);
        let area = data.text_area(PxPosition { x: 10.0, y: 20.0 }, 1.5);
        assert_eq!(area.bounds.left, 10);
        assert_eq!(area.bounds.right, 70);
        assert_eq!(area.bounds.top, 20);
        assert_eq!(data.measure_info(), measure);
    }

    #[test]
    fn fitting_paragraph_keeps_ink_from_stacked_combining_marks() {
        use compost_ui::{ComputedData, Dp, Px, PxPosition};

        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        super::write_font_system()
            .db_mut()
            .load_font_data(include_bytes!("../../../assets/Roboto-Regular.ttf").to_vec());
        let mut style = MaterialTypography::default().body_large;
        style.font_family = Some("Roboto");
        style.font_size = Dp(32.0);
        style.line_height = Some(Dp(32.0));
        let mut data = TextData::shape(
            "a\u{0302}\u{0302}\u{0302}\u{0302}".into(),
            Color::BLACK,
            style,
            TextConstraint::default(),
        );
        let [width, height] = data.measure_info().size;
        data.set_paragraph_viewport(ComputedData {
            width: Px(width as i32),
            height: Px(height as i32),
        });
        let bounds = data.text_area(PxPosition::ZERO, 1.0).bounds;
        let mut buffer = data.selection_layout().clone();
        let mut overhang = false;
        buffer.draw(
            &mut super::shaping_fonts(),
            &mut glyphon::SwashCache::new(),
            glyphon::Color::rgb(0, 0, 0),
            |x, y, w, h, color| {
                if color.a() > 0 {
                    overhang |= x < 0
                        || y < 0
                        || x + w as i32 > width as i32
                        || y + h as i32 > height as i32;
                    assert!(x >= bounds.left && y >= bounds.top);
                    assert!(x + w as i32 <= bounds.right && y + h as i32 <= bounds.bottom);
                }
            },
        );
        assert!(
            overhang,
            "the stacked marks must extend beyond the line box"
        );
    }

    #[test]
    fn medium_text_resolves_equal_weight_distances_using_the_host_policy() {
        use glyphon::{Attrs, Family, FontSystem, Weight, cosmic_text::fallback::FontFallbackIter};

        for (windows, expected) in [(true, Weight::SEMIBOLD), (false, Weight::NORMAL)] {
            let mut db = glyphon::fontdb::Database::new();
            db.load_font_data(include_bytes!("../../../assets/Roboto-Regular.ttf").to_vec());
            let mut semibold = db.faces().next().unwrap().clone();
            semibold.weight = Weight::SEMIBOLD;
            db.push_face_info(semibold);
            db.set_sans_serif_family("Roboto");
            let policy = crate::pipelines::text::font_metrics::LocaleFallback { windows };
            let mut fonts =
                FontSystem::new_with_locale_and_db_and_fallback("en-US".into(), db, policy);
            let attrs = Attrs::new()
                .family(Family::SansSerif)
                .weight(Weight::MEDIUM);
            let matches = fonts.get_font_matches(&attrs);
            let face = FontFallbackIter::new(
                &mut fonts,
                &matches,
                &[&attrs.family],
                &[],
                "",
                attrs.weight,
            )
            .next()
            .unwrap();
            assert_eq!(fonts.db().face(face.id()).unwrap().weight, expected);
        }
    }

    #[test]
    fn paragraph_alignment_places_each_line_within_its_own_text_bounds() {
        let mut db = glyphon::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../../assets/Roboto-Regular.ttf").to_vec());
        db.set_sans_serif_family("Roboto");
        let mut fonts = glyphon::FontSystem::new_with_locale_and_db("en-US".into(), db);
        let style = MaterialTypography::default().body_large;
        let width = 100.0;
        for (align, fraction) in [
            (super::TextAlign::Start, 0.0),
            (super::TextAlign::Center, 0.5),
            (super::TextAlign::End, 1.0),
        ] {
            let layout = TextData::build_layout(
                &mut fonts,
                0,
                "MMMM\nM",
                &[],
                super::TextFormat::from(style).with_alignment(Some(align)),
                &TextConstraint {
                    max_width: Some(width),
                    ..Default::default()
                },
                TextLineLimit::default(),
            );
            assert_eq!(layout.measure.size[0], 100);
            let runs: Vec<_> = layout.buffer.layout_runs().collect();
            assert_eq!(runs.len(), 2);
            assert!(runs[0].line_w > runs[1].line_w);
            for run in runs {
                let expected_x = (width - run.line_w) * fraction;
                let x = run.glyphs[0].x;
                assert!(
                    (x - expected_x).abs() < 0.01,
                    "{align:?}: {x} vs {expected_x}"
                );
            }
        }
    }

    #[test]
    fn short_line_height_preserves_outer_glyph_extents_and_inner_baseline_spacing() {
        let mut db = glyphon::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../../assets/Roboto-Regular.ttf").to_vec());
        let mut fonts = glyphon::FontSystem::new_with_locale_and_db("en-US".into(), db);
        let mut style = MaterialTypography::default().body_large;
        style.font_family = Some("Roboto");
        style.line_height = Some(compost_ui::Dp(8.0));
        let format = super::TextFormat::from(style).with_line_height_trim(TextLineHeightTrim::None);
        let shape = |fonts: &mut glyphon::FontSystem, text| {
            TextData::build_layout(
                fonts,
                0,
                text,
                &[],
                format,
                &TextConstraint::default(),
                TextLineLimit::default(),
            )
            .measure
        };
        let single = shape(&mut fonts, "FIRE");
        assert_eq!(single.size[1], 19);
        assert_eq!(single.first_baseline, 15.0);
        assert_eq!(single.first_baseline, single.last_baseline);
        let empty = shape(&mut fonts, "");
        assert_eq!(empty.size[1], single.size[1]);
        assert_eq!(empty.first_baseline, 15.203125);
        let two = shape(&mut fonts, "FIRE\nWATER");
        assert_eq!(two.size[1], 28);
        assert_eq!(two.first_baseline, 15.5);
        assert_eq!(two.last_baseline, 24.0);
    }

    #[test]
    fn trim_both_uses_the_natural_font_extents_at_the_paragraph_edges() {
        let mut db = glyphon::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../../assets/Roboto-Regular.ttf").to_vec());
        db.set_sans_serif_family("Roboto");
        let mut fonts = glyphon::FontSystem::new_with_locale_and_db("en-US".into(), db);
        let style = MaterialTypography::default().body_large;
        let format = super::TextFormat::from(style).with_line_height_trim(TextLineHeightTrim::Both);
        let layout = TextData::build_layout(
            &mut fonts,
            0,
            "FIRE\nWATER",
            &[],
            format,
            &TextConstraint::default(),
            TextLineLimit::default(),
        );
        assert_eq!(layout.measure.size[1], 44);
        assert_eq!(layout.measure.first_baseline, 15.5);
        assert_eq!(layout.measure.last_baseline, 40.0);
        let runs: Vec<_> = layout.buffer.layout_runs().collect();
        assert_eq!((runs[0].line_y, runs[1].line_y), (15.203125, 39.703125));
        assert_eq!((runs[0].line_height, runs[1].line_height), (22.0, 22.0));
    }

    #[test]
    fn missing_font_families_use_the_shaped_fallback_for_line_metrics() {
        let mut db = glyphon::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../../assets/Roboto-Regular.ttf").to_vec());
        db.set_sans_serif_family("Unavailable Sans");
        let mut fonts = glyphon::FontSystem::new_with_locale_and_db("en-US".into(), db);
        for family in [None, Some("Unavailable Face")] {
            let mut style = MaterialTypography::default().body_large;
            style.font_family = family;
            let format = super::TextFormat::from(style);
            assert_eq!(
                format.natural_font_extents(&mut fonts),
                Some((15.203125, 4.0))
            );
        }
    }

    #[test]
    fn generic_monospace_shapes_with_the_font_system_monospace_face() {
        let mut db = glyphon::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../../assets/Roboto-Regular.ttf").to_vec());
        db.load_font_data(
            include_bytes!("../../../../compost-cosmic-text/fonts/FiraMono-Medium.ttf").to_vec(),
        );
        db.set_sans_serif_family("Roboto");
        db.set_monospace_family("Fira Mono");
        let monospace = db
            .faces()
            .find(|face| face.monospaced)
            .expect("fixture monospace face")
            .id;
        let mut fonts = glyphon::FontSystem::new_with_locale_and_db("en-US".into(), db);
        let mut style = MaterialTypography::default().body_small;
        style.font_family = Some("monospace");
        let layout = TextData::build_layout(
            &mut fonts,
            0,
            "Wi",
            &[],
            style.into(),
            &TextConstraint::default(),
            TextLineLimit::default(),
        );
        let run = layout.buffer.layout_runs().next().expect("text layout");
        assert_eq!(run.glyphs.len(), 2);
        assert!(run.glyphs.iter().all(|glyph| glyph.font_id == monospace));
    }

    #[test]
    fn line_limited_text_shapes_an_ellipsis_at_the_last_visible_paragraph() {
        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let style = MaterialTypography::default().body_large;
        let original = "First\nSecond\nThird";
        crate::fonts::prepare(original, style.font_family);
        let limit = TextLineLimit {
            max_lines: Some(2),
            ellipsis: Some(true),
            middle: false,
        };
        let narrow = TextConstraint {
            max_width: Some(240.0),
            ..Default::default()
        };
        let mut data = TextData::shape_prepared(
            original.into(),
            Color::BLACK,
            style.into(),
            narrow.clone(),
            limit,
        );
        let runs: Vec<_> = data.layout.buffer.layout_runs().collect();
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].text, "First");
        assert_eq!(runs[1].text, "Second…");
        assert_eq!(
            runs[1].glyphs.last().map(|glyph| glyph.end),
            Some("Second…".len())
        );

        data.relayout_with_limit(
            &narrow,
            TextLineLimit {
                max_lines: Some(3),
                ..limit
            },
        );
        let runs: Vec<_> = data.layout.buffer.layout_runs().collect();
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[2].text, "Third");
    }

    #[test]
    fn cut_text_takes_its_room_and_shows_only_whole_lines() {
        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let mut style = MaterialTypography::default().body_large;
        style.line_height = Some(compost_ui::Dp(20.0));
        let words = "Several words that are far too long for the room they get here";
        crate::fonts::prepare(words, style.font_family);
        let limit = TextLineLimit {
            max_lines: Some(4),
            ellipsis: Some(true),
            middle: false,
        };
        let measured = |words: &str, max_height| {
            let room = TextConstraint {
                max_width: Some(120.0),
                max_height,
                ..Default::default()
            };
            TextData::shape_prepared(words.into(), Color::BLACK, style.into(), room, limit)
                .measure_info()
                .size
        };
        assert_eq!(measured(words, Some(30.0)), [120, 20]);
        assert_eq!(measured(words, Some(45.0)), [120, 40]);
        assert!(measured("Some", Some(30.0))[0] < 120);
    }

    #[test]
    fn independent_short_text_layouts_measure_consistently_across_constraints() {
        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let style = MaterialTypography::default().body_large;
        let shape = |color, max_width| {
            TextData::shape(
                "Shared label".into(),
                color,
                style,
                TextConstraint {
                    max_width,
                    ..Default::default()
                },
            )
        };
        let original = shape(Color::BLACK, None);
        let other_color = shape(Color::WHITE, None);
        assert_eq!(original.measure_info(), other_color.measure_info());
        let origin = compost_ui::PxPosition::ZERO;
        assert_ne!(
            original.text_area(origin, 1.0).default_color,
            other_color.text_area(origin, 1.0).default_color
        );

        let mut resized = original.clone();
        let narrow = TextConstraint {
            max_width: Some(10.0),
            ..Default::default()
        };
        resized.relayout_with_limit(&narrow, TextLineLimit::default());
        let narrower = shape(Color::BLACK, Some(10.0));
        assert_eq!(resized.measure_info(), narrower.measure_info());
    }

    #[test]
    fn retained_text_copies_isolate_scroll_and_opacity() {
        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let shaped = TextData::shape(
            "Shared shaped glyphs".into(),
            Color::BLACK,
            MaterialTypography::default().body_large,
            TextConstraint::default(),
        );
        let origin = compost_ui::PxPosition::from_f32_xy(20.0, 30.0);
        let mut buffer = (*shaped.text_area(origin, 1.0).buffer).clone();
        for line in &mut buffer.lines {
            line.map_layout_glyph_colors(|_| Some(glyphon::Color::rgba(120, 80, 40, 255)));
        }
        let original = TextData::from_buffer(buffer);
        let mut faded = original.clone();
        let mut scrolled = original.clone();
        let mut scroll = scrolled.text_area(origin, 1.0).buffer.scroll();
        scroll.horizontal = 13.5;
        scrolled.set_scroll(scroll);
        assert_eq!(scrolled.text_area(origin, 1.0).left, 6.5);
        assert_eq!(original.text_area(origin, 1.0).left, 20.0);
        faded.apply_opacity(0.5);
        let alpha = |data: &TextData| {
            data.text_area(origin, 1.0)
                .buffer
                .layout_runs()
                .next()
                .unwrap()
                .glyphs[0]
                .color_opt
                .unwrap()
                .a()
        };
        assert_eq!(alpha(&faded), 128);
        assert_eq!(alpha(&original), 255);
        faded.apply_opacity(0.25);
        assert_eq!(alpha(&faded), 64);
        assert_eq!(alpha(&original), 255);
        assert_eq!(alpha(&scrolled), 255);
    }

    #[test]
    fn horizontal_buffer_scroll_moves_glyph_origin_without_moving_clip_bounds() {
        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let shaped = TextData::shape(
            "Scrollable editor text".into(),
            Color::BLACK,
            MaterialTypography::default().body_large,
            TextConstraint {
                max_width: Some(60.0),
                max_height: Some(24.0),
                ..Default::default()
            },
        );
        let before = TextData::from_buffer(shaped.layout.buffer.clone());
        let mut buffer = shaped.layout.buffer.clone();
        let mut scroll = buffer.scroll();
        scroll.horizontal = 13.5;
        buffer.set_scroll(scroll);
        let after = TextData::from_buffer(buffer);
        let origin = compost_ui::PxPosition::from_f32_xy(80.25, 50.5);
        let original_area = before.text_area(origin, 1.5);
        let scrolled_area = after.text_area(origin, 1.5);
        assert_eq!(scrolled_area.left, 60.0);
        assert_eq!(scrolled_area.top, 50.5);
        assert_eq!(scrolled_area.bounds, original_area.bounds);
        assert_ne!(
            before, after,
            "scroll changes must invalidate retained text draws"
        );
    }

    #[test]
    fn wrapping_keeps_words_intact_relays_out_like_fresh_shaping_and_breaks_long_words() {
        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let style = MaterialTypography::default().body_medium;
        let alpha = TextData::shape(
            "alpha ".to_string(),
            Color::BLACK,
            style,
            TextConstraint::default(),
        );
        let beta = TextData::shape(
            "beta".to_string(),
            Color::BLACK,
            style,
            TextConstraint::default(),
        );
        let width = alpha.measure_info().size[0] as f32 + beta.measure_info().size[0] as f32 / 2.0;
        let narrow = TextConstraint {
            max_width: Some(width),
            ..Default::default()
        };
        let phrase = TextData::shape("alpha beta".into(), Color::BLACK, style, narrow.clone());
        let runs: Vec<_> = phrase.layout.buffer.layout_runs().collect();
        assert_eq!(runs.len(), 2);
        assert_eq!(phrase.measure_info().size[0], width.ceil() as u32);
        let short_lines = TextData::shape("a\nb".into(), Color::BLACK, style, narrow.clone());
        assert!(short_lines.measure_info().size[0] < width as u32);
        assert!(runs[0].glyphs.iter().all(|glyph| glyph.end <= 6));
        assert_eq!(runs[1].glyphs[0].start, 6);
        let unconstrained = TextData::shape(
            "alpha beta".to_string(),
            Color::BLACK,
            style,
            TextConstraint::default(),
        );
        let mut relaid = unconstrained.clone();
        relaid.relayout_with_limit(&narrow, TextLineLimit::default());
        assert_eq!(
            relaid.measure_info(),
            phrase.measure_info(),
            "relayout must wrap like a fresh shape"
        );
        relaid.relayout_with_limit(&TextConstraint::default(), TextLineLimit::default());
        assert_eq!(relaid.measure_info(), unconstrained.measure_info());
        let long = TextData::shape(
            "supercalifragilisticexpialidocious".to_string(),
            Color::BLACK,
            style,
            TextConstraint {
                max_width: Some(width),
                max_height: None,
                ..Default::default()
            },
        );
        let runs: Vec<_> = long.layout.buffer.layout_runs().collect();
        assert!(runs.len() > 1);
        assert!(runs.iter().all(|run| run.line_w <= width + 1.0));
    }
}
