use crate::{Attrs, Font, FontMatchAttrs, HashMap, HashSet, ShapeBuffer};
use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::fmt;
use core::ops::{Deref, DerefMut};
use fontdb::{FaceInfo, Query, Style};
use skrifa::raw::{ReadError, TableProvider as _};
use skrifa::MetadataProvider;

// re-export fontdb and harfrust
pub use fontdb;
pub use harfrust;

use super::fallback::{Fallback, Fallbacks, MonospaceFallbackInfo, PlatformFallback};

// The fields are used in the derived Ord implementation for sorting fallback
// candidates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FontMatchKey {
    pub(crate) not_emoji: bool,
    pub(crate) font_weight_diff: u16,
    pub(crate) font_stretch_diff: u16,
    pub(crate) font_style_diff: u8,
    pub(crate) weight_order: u16,
    pub(crate) font_stretch: u16,
    pub(crate) id: fontdb::ID,
}

impl FontMatchKey {
    fn new(
        attrs: &Attrs,
        face: &FaceInfo,
        db: &fontdb::Database,
        weight_axes: &mut HashMap<fontdb::ID, Option<[f32; 2]>>,
        prefer_heavier: bool,
    ) -> FontMatchKey {
        // TODO: smarter way of detecting emoji
        let not_emoji = !face.post_script_name.contains("Emoji");
        let variable_weight_match = attrs.weight != face.weight
            && matches_variable_weight(attrs.weight, face.id, db, weight_axes);
        let font_weight_diff = if variable_weight_match {
            0
        } else {
            attrs.weight.0.abs_diff(face.weight.0)
        };
        // DirectWrite breaks equal distances toward heavier faces for medium and heavier requests.
        let weight_order =
            if prefer_heavier && font_weight_diff > 0 && attrs.weight.0 >= 500 {
                u16::MAX - face.weight.0
            } else {
                face.weight.0
            };
        let font_stretch_diff = attrs.stretch.to_number().abs_diff(face.stretch.to_number());
        let font_stretch = face.stretch.to_number();
        let font_style_diff = match (attrs.style, face.style) {
            (Style::Normal, Style::Normal)
            | (Style::Italic, Style::Italic)
            | (Style::Oblique, Style::Oblique) => 0,
            (Style::Italic, Style::Oblique) | (Style::Oblique, Style::Italic) => 1,
            (Style::Normal, Style::Italic)
            | (Style::Normal, Style::Oblique)
            | (Style::Italic, Style::Normal)
            | (Style::Oblique, Style::Normal) => 2,
        };
        let id = face.id;
        FontMatchKey {
            not_emoji,
            font_weight_diff,
            font_stretch_diff,
            font_style_diff,
            weight_order,
            font_stretch,
            id,
        }
    }
}

fn matches_variable_weight(
    weight: fontdb::Weight,
    id: fontdb::ID,
    db: &fontdb::Database,
    weight_axes: &mut HashMap<fontdb::ID, Option<[f32; 2]>>,
) -> bool {
    let range = match weight_axes.get(&id) {
        Some(&range) => range,
        None => {
            let Some(range) = db.with_face_data(id, |font_data, face_index| {
                let font_ref = skrifa::FontRef::from_index(font_data, face_index).ok()?;
                let axis = font_ref.axes().get_by_tag(skrifa::Tag::new(b"wght"))?;
                Some([axis.min_value(), axis.max_value()])
            }) else {
                // A failed source read may recover on a later match.
                return false;
            };
            weight_axes.insert(id, range);
            range
        }
    };
    range.is_some_and(|[minimum, maximum]| (minimum..=maximum).contains(&f32::from(weight.0)))
}

struct FontCachedCodepointSupportInfo {
    supported: Vec<u32>,
    not_supported: Vec<u32>,
}

impl FontCachedCodepointSupportInfo {
    const SUPPORTED_MAX_SZ: usize = 512;
    const NOT_SUPPORTED_MAX_SZ: usize = 1024;

    fn new() -> Self {
        Self {
            supported: Vec::with_capacity(Self::SUPPORTED_MAX_SZ),
            not_supported: Vec::with_capacity(Self::NOT_SUPPORTED_MAX_SZ),
        }
    }

    #[inline(always)]
    fn unknown_has_codepoint(
        &mut self,
        font_codepoints: &[u32],
        codepoint: u32,
        supported_insert_pos: usize,
        not_supported_insert_pos: usize,
    ) -> bool {
        let ret = font_codepoints.contains(&codepoint);
        if ret {
            // don't bother inserting if we are going to truncate the entry away
            if supported_insert_pos != Self::SUPPORTED_MAX_SZ {
                self.supported.insert(supported_insert_pos, codepoint);
                self.supported.truncate(Self::SUPPORTED_MAX_SZ);
            }
        } else {
            // don't bother inserting if we are going to truncate the entry away
            if not_supported_insert_pos != Self::NOT_SUPPORTED_MAX_SZ {
                self.not_supported
                    .insert(not_supported_insert_pos, codepoint);
                self.not_supported.truncate(Self::NOT_SUPPORTED_MAX_SZ);
            }
        }
        ret
    }

    #[inline(always)]
    fn has_codepoint(&mut self, font_codepoints: &[u32], codepoint: u32) -> bool {
        match self.supported.binary_search(&codepoint) {
            Ok(_) => true,
            Err(supported_insert_pos) => match self.not_supported.binary_search(&codepoint) {
                Ok(_) => false,
                Err(not_supported_insert_pos) => self.unknown_has_codepoint(
                    font_codepoints,
                    codepoint,
                    supported_insert_pos,
                    not_supported_insert_pos,
                ),
            },
        }
    }
}

/// Access to the system fonts.
pub struct FontSystem {
    #[cfg(all(feature = "std", feature = "swash", any(target_family = "wasm", test)))]
    pub(crate) windows_masks: Option<crate::windows_mask::Masks>,
    /// The locale of the system.
    locale: String,

    /// The underlying font database.
    db: fontdb::Database,

    /// Cache for loaded fonts from the database.
    font_cache: HashMap<(fontdb::ID, fontdb::Weight), Option<Arc<Font>>>,

    /// Sorted unique ID's of all Monospace fonts in DB
    monospace_font_ids: HashSet<fontdb::ID>,

    /// Sorted unique ID's of all Monospace fonts in DB per script.
    /// A font may support multiple scripts of course, so the same ID
    /// may appear in multiple map value vecs.
    per_script_monospace_font_ids: HashMap<[u8; 4], Vec<fontdb::ID>>,

    /// Cache for font codepoint support info
    font_codepoint_support_info_cache: HashMap<fontdb::ID, FontCachedCodepointSupportInfo>,

    /// Cache for font matches.
    font_matches_cache: HashMap<FontMatchAttrs, Arc<Vec<FontMatchKey>>>,

    // Match ranks share face metadata across families, styles, and weight requests.
    weight_axes: HashMap<fontdb::ID, Option<[f32; 2]>>,
    face_unicode_ranges: HashMap<fontdb::ID, Arc<[(u32, u32)]>>,
    face_variations: HashMap<fontdb::ID, Box<[(skrifa::Tag, f32)]>>,

    /// Scratch buffer for shaping and laying out.
    pub(crate) shape_buffer: ShapeBuffer,

    /// Buffer for use in `FontFallbackIter`.
    pub(crate) monospace_fallbacks_buffer: BTreeSet<MonospaceFallbackInfo>,

    /// Cache for shaped runs
    #[cfg(feature = "shape-run-cache")]
    pub shape_run_cache: crate::ShapeRunCache,

    /// List of fallbacks
    pub(crate) dyn_fallback: Box<dyn Fallback>,

    /// List of fallbacks
    pub(crate) fallbacks: Fallbacks,
}

impl fmt::Debug for FontSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontSystem")
            .field("locale", &self.locale)
            .field("db", &self.db)
            .finish_non_exhaustive()
    }
}

impl FontSystem {
    /// Selects Windows grayscale outline rasterization for an embedded font database.
    #[cfg(all(feature = "std", feature = "swash", any(target_family = "wasm", test)))]
    pub fn with_windows_grayscale(mut self) -> Self {
        self.windows_masks = Some(crate::windows_mask::Masks::default());
        self
    }

    const FONT_MATCHES_CACHE_SIZE_LIMIT: usize = 256;
    /// Create a new [`FontSystem`], that allows access to any installed system
    /// fonts
    ///
    /// # Timing
    ///
    /// This function takes some time to run. On the release build, it can take
    /// up to a second, while debug builds can take up to ten times longer.
    /// For this reason, it should only be called once, and the resulting
    /// [`FontSystem`] should be shared.
    pub fn new() -> Self {
        Self::new_with_fonts(core::iter::empty())
    }

    /// Create a new [`FontSystem`] with a pre-specified set of fonts.
    pub fn new_with_fonts(fonts: impl IntoIterator<Item = fontdb::Source>) -> Self {
        let mut db = fontdb::Database::new();
        Self::load_fonts(&mut db, fonts.into_iter());
        Self::finish_with_db(db)
    }

    /// Create a new [`FontSystem`] backed by a persistent on-disk system-font
    /// index cache at the platform's conventional cache location
    /// (e.g. `$XDG_CACHE_HOME/cosmic-text/fonts.cache`).
    ///
    /// Falls back to a normal, uncached scan if no cache directory can be
    /// determined.
    #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
    pub fn new_cached() -> Self {
        Self::new_with_fonts_and_cache(core::iter::empty())
    }

    /// Returns the default system-font cache file path used by
    /// [`FontSystem::new_cached`]
    /// and [`FontSystem::new_with_fonts_and_cache`]
    /// (`<cache-dir>/cosmic-text/fonts.cache`, following the platform's
    /// conventional cache directory).
    ///
    /// Returns `None` if no cache directory can be determined from the
    /// environment.
    #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
    pub fn default_cache_path() -> Option<std::path::PathBuf> {
        super::cache::default_cache_path()
    }

    /// Like [`FontSystem::new_with_fonts`], but reads from and writes to a
    /// persistent system-font index cache at the default platform cache
    /// location (see [`FontSystem::new_cached`]).
    ///
    /// The cache path is resolved automatically; if no cache directory can be
    /// determined this falls back to a normal, uncached scan.
    /// The user-provided `fonts` are always loaded fresh and
    /// are never persisted to the cache
    ///
    /// To cache at an explicit location instead, use
    /// [`FontSystem::new_with_fonts_and_cache_path`].
    #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
    pub fn new_with_fonts_and_cache(fonts: impl IntoIterator<Item = fontdb::Source>) -> Self {
        Self::new_with_fonts_and_cache_inner(fonts, Self::default_cache_path())
    }

    /// Like [`FontSystem::new_with_fonts_and_cache`], but uses the persistent
    /// system-font index cache at the explicitly provided `cache_path`
    /// rather than the default location.
    #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
    pub fn new_with_fonts_and_cache_path(
        fonts: impl IntoIterator<Item = fontdb::Source>,
        cache_path: std::path::PathBuf,
    ) -> Self {
        Self::new_with_fonts_and_cache_inner(fonts, Some(cache_path))
    }

    #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
    fn new_with_fonts_and_cache_inner(
        fonts: impl IntoIterator<Item = fontdb::Source>,
        cache_path: Option<std::path::PathBuf>,
    ) -> Self {
        let mut db = fontdb::Database::new();

        let now = std::time::Instant::now();

        match cache_path {
            Some(cache_path) => super::cache::load_system_fonts_cached(&mut db, &cache_path),
            None => db.load_system_fonts(),
        }
        for source in fonts {
            db.load_font_source(source);
        }

        log::debug!(
            "Loaded {} font faces in {}ms.",
            db.len(),
            now.elapsed().as_millis()
        );

        Self::finish_with_db(db)
    }

    /// Apply the default font families and finish constructing the
    /// [`FontSystem`] from a loaded font database.
    fn finish_with_db(mut db: fontdb::Database) -> Self {
        let locale = Self::get_locale();
        log::debug!("Locale: {locale}");

        //TODO: configurable default fonts
        db.set_monospace_family("Noto Sans Mono");
        db.set_sans_serif_family("Open Sans");
        db.set_serif_family("DejaVu Serif");

        Self::new_with_locale_and_db_and_fallback(locale, db, PlatformFallback)
    }

    /// Create a new [`FontSystem`] with a pre-specified locale, font database
    /// and font fallback list.
    pub fn new_with_locale_and_db_and_fallback(
        locale: String,
        db: fontdb::Database,
        impl_fallback: impl Fallback + 'static,
    ) -> Self {
        let monospace_font_ids = db
            .faces()
            .filter(|face_info| {
                face_info.monospaced && !face_info.post_script_name.contains("Emoji")
            })
            .map(|face_info| face_info.id)
            .collect::<HashSet<_>>();

        let mut per_script_monospace_font_ids: HashMap<[u8; 4], BTreeSet<fontdb::ID>> =
            HashMap::default();

        if cfg!(feature = "monospace_fallback") {
            for &id in &monospace_font_ids {
                db.with_face_data(id, |font_data, face_index| {
                    let face = skrifa::FontRef::from_index(font_data, face_index)?;
                    for script in face
                        .gpos()?
                        .script_list()?
                        .script_records()
                        .iter()
                        .chain(face.gsub()?.script_list()?.script_records().iter())
                    {
                        per_script_monospace_font_ids
                            .entry(script.script_tag().into_bytes())
                            .or_default()
                            .insert(id);
                    }
                    Ok::<_, ReadError>(())
                });
            }
        }

        let per_script_monospace_font_ids = per_script_monospace_font_ids
            .into_iter()
            .map(|(k, v)| (k, Vec::from_iter(v)))
            .collect();

        let fallbacks = Fallbacks::new(&impl_fallback, &[], &locale);

        Self {
            #[cfg(all(feature = "std", feature = "swash", any(target_family = "wasm", test)))]
            windows_masks: None,
            locale,
            db,
            monospace_font_ids,
            per_script_monospace_font_ids,
            font_cache: HashMap::default(),
            font_matches_cache: HashMap::default(),
            weight_axes: HashMap::default(),
            face_unicode_ranges: HashMap::default(),
            face_variations: HashMap::default(),
            font_codepoint_support_info_cache: HashMap::default(),
            monospace_fallbacks_buffer: BTreeSet::default(),
            #[cfg(feature = "shape-run-cache")]
            shape_run_cache: crate::ShapeRunCache::default(),
            shape_buffer: ShapeBuffer::default(),
            dyn_fallback: Box::new(impl_fallback),
            fallbacks,
        }
    }

    /// Create a new [`FontSystem`] with a pre-specified locale and font
    /// database.
    pub fn new_with_locale_and_db(locale: String, db: fontdb::Database) -> Self {
        Self::new_with_locale_and_db_and_fallback(locale, db, PlatformFallback)
    }

    /// Get the locale.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Get the database.
    pub const fn db(&self) -> &fontdb::Database {
        &self.db
    }

    /// Get a mutable reference to the database.
    pub fn db_mut(&mut self) -> &mut fontdb::Database {
        self.invalidate_face_matches();
        self.face_unicode_ranges.clear();
        &mut self.db
    }

    /// Adds a face with optional inclusive Unicode ranges that restrict its glyph coverage.
    pub fn insert_font_face(
        &mut self,
        face: FaceInfo,
        unicode_ranges: Option<Arc<[(u32, u32)]>>,
    ) -> fontdb::ID {
        self.invalidate_face_matches();
        let id = self.db.push_face_info(face);
        if let Some(ranges) = unicode_ranges {
            self.face_unicode_ranges.insert(id, ranges);
        }
        id
    }

    /// Adds the fonts in `data` under the name `family`, or under their own, with their axes other than the weight set
    /// as `variations` says.
    pub fn insert_font_instance(
        &mut self,
        data: Arc<dyn AsRef<[u8]> + Send + Sync>,
        family: Option<&str>,
        variations: &[([u8; 4], f32)],
    ) {
        self.invalidate_face_matches();
        for id in self.db.load_font_source(fontdb::Source::Binary(data)) {
            let named = family.and_then(|family| {
                let mut face = self.db.face(id)?.clone();
                face.families = [(family.into(), fontdb::Language::English_UnitedStates)].into();
                Some(face)
            });
            let id = named.map_or(id, |face| {
                self.db.remove_face(id);
                self.db.push_face_info(face)
            });
            if !variations.is_empty() {
                let set = |&(tag, value): &([u8; 4], f32)| (skrifa::Tag::new(&tag), value);
                self.face_variations
                    .insert(id, variations.iter().map(set).collect());
            }
        }
    }

    /// Removes a face and its associated Unicode ranges.
    pub fn remove_font_face(&mut self, id: fontdb::ID) {
        self.invalidate_face_matches();
        self.face_unicode_ranges.remove(&id);
        self.face_variations.remove(&id);
        self.font_cache.retain(|(cached_id, _), _| *cached_id != id);
        self.font_codepoint_support_info_cache.remove(&id);
        self.db.remove_face(id);
    }

    pub(crate) fn face_unicode_ranges(&self, id: fontdb::ID) -> Option<Arc<[(u32, u32)]>> {
        self.face_unicode_ranges.get(&id).cloned()
    }

    fn invalidate_face_matches(&mut self) {
        self.font_matches_cache.clear();
        self.weight_axes.clear();
        #[cfg(feature = "shape-run-cache")]
        {
            self.shape_run_cache = crate::ShapeRunCache::default();
        }
    }

    /// Consume this [`FontSystem`] and return the locale and database.
    pub fn into_locale_and_db(self) -> (String, fontdb::Database) {
        (self.locale, self.db)
    }

    /// Get a font by its ID and weight.
    pub fn get_font(&mut self, id: fontdb::ID, weight: fontdb::Weight) -> Option<Arc<Font>> {
        self.font_cache
            .entry((id, weight))
            .or_insert_with(|| {
                #[cfg(feature = "std")]
                unsafe {
                    self.db.make_shared_face_data(id);
                }
                let variations = self.face_variations.get(&id).map_or(&[][..], |all| all);
                if let Some(font) = Font::varied(&self.db, id, weight, variations) {
                    Some(Arc::new(font))
                } else {
                    log::warn!(
                        "failed to load font '{}'",
                        self.db.face(id)?.post_script_name
                    );
                    None
                }
            })
            .clone()
    }

    pub fn is_monospace(&self, id: fontdb::ID) -> bool {
        self.monospace_font_ids.contains(&id)
    }

    pub fn get_monospace_ids_for_scripts(
        &self,
        scripts: impl Iterator<Item = [u8; 4]>,
    ) -> Vec<fontdb::ID> {
        let mut ret = scripts
            .filter_map(|script| self.per_script_monospace_font_ids.get(&script))
            .flat_map(|ids| ids.iter().copied())
            .collect::<Vec<_>>();
        ret.sort();
        ret.dedup();
        ret
    }

    #[inline(always)]
    pub fn get_font_supported_codepoints_in_word(
        &mut self,
        id: fontdb::ID,
        weight: fontdb::Weight,
        word: &str,
    ) -> Option<usize> {
        self.get_font(id, weight).map(|font| {
            let code_points = font.unicode_codepoints();
            let cache = self
                .font_codepoint_support_info_cache
                .entry(id)
                .or_insert_with(FontCachedCodepointSupportInfo::new);
            word.chars()
                .filter(|ch| cache.has_codepoint(code_points, u32::from(*ch)))
                .count()
        })
    }

    pub fn get_font_matches(&mut self, attrs: &Attrs<'_>) -> Arc<Vec<FontMatchKey>> {
        // Clear the cache first if it reached the size limit
        if self.font_matches_cache.len() >= Self::FONT_MATCHES_CACHE_SIZE_LIMIT {
            log::trace!("clear font mache cache");
            self.font_matches_cache.clear();
        }

        self.font_matches_cache
            //TODO: do not create AttrsOwned unless entry does not already exist
            .entry(attrs.into())
            .or_insert_with(|| {
                #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
                let now = std::time::Instant::now();

                let prefer_heavier = self.dyn_fallback.prefer_heavier_weight_match();
                let mut key_for_face =
                    |face| FontMatchKey::new(attrs, face, &self.db, &mut self.weight_axes, prefer_heavier);
                let mut font_match_keys = self.db.faces().map(&mut key_for_face).collect::<Vec<_>>();

                // Sort so we get the keys with weight_offset=0 first
                font_match_keys.sort();

                // db.query is better than above, but returns just one font
                let query = Query {
                    families: &[attrs.family],
                    weight: attrs.weight,
                    stretch: attrs.stretch,
                    style: attrs.style,
                };

                if let Some(id) = self.db.query(&query) {
                    if let Some(i) = font_match_keys
                        .iter()
                        .enumerate()
                        .find(|(_i, key)| key.id == id)
                        .map(|(i, _)| i)
                    {
                        // if exists move to front
                        let i = if prefer_heavier {
                            let selected = font_match_keys[i];
                            let family = self.db.family_name(&attrs.family);
                            font_match_keys[..i]
                                .iter()
                                .position(|key| {
                                    key.font_weight_diff == selected.font_weight_diff
                                        && key.font_style_diff == selected.font_style_diff
                                        && key.font_stretch_diff == selected.font_stretch_diff
                                        && key.weight_order < selected.weight_order
                                        && self.db.face(key.id).is_some_and(|face| {
                                            face.families.iter().any(|(name, _)| name == family)
                                        })
                                })
                                .unwrap_or(i)
                        } else {
                            i
                        };
                        let match_key = font_match_keys.remove(i);
                        font_match_keys.insert(0, match_key);
                    } else if let Some(face) = self.db.face(id) {
                        // else insert in front
                        let match_key = key_for_face(face);
                        font_match_keys.insert(0, match_key);
                    } else {
                        log::error!("Could not get face from db, that should've been there.");
                    }
                }

                #[cfg(all(feature = "std", not(target_arch = "wasm32")))]
                {
                    let elapsed = now.elapsed();
                    log::debug!("font matches for {attrs:?} in {elapsed:?}");
                }

                Arc::new(font_match_keys)
            })
            .clone()
    }

    #[cfg(feature = "std")]
    fn get_locale() -> String {
        sys_locale::get_locale().unwrap_or_else(|| {
            log::warn!("failed to get system locale, falling back to en-US");
            String::from("en-US")
        })
    }

    #[cfg(not(feature = "std"))]
    fn get_locale() -> String {
        String::from("en-US")
    }

    #[cfg(feature = "std")]
    fn load_fonts(db: &mut fontdb::Database, fonts: impl Iterator<Item = fontdb::Source>) {
        #[cfg(not(target_arch = "wasm32"))]
        let now = std::time::Instant::now();

        db.load_system_fonts();

        for source in fonts {
            db.load_font_source(source);
        }

        #[cfg(not(target_arch = "wasm32"))]
        log::debug!(
            "Parsed {} font faces in {}ms.",
            db.len(),
            now.elapsed().as_millis()
        );
    }

    #[cfg(not(feature = "std"))]
    fn load_fonts(db: &mut fontdb::Database, fonts: impl Iterator<Item = fontdb::Source>) {
        for source in fonts {
            db.load_font_source(source);
        }
    }
}

/// A value borrowed together with an [`FontSystem`]
#[derive(Debug)]
pub struct BorrowedWithFontSystem<'a, T> {
    pub(crate) inner: &'a mut T,
    pub(crate) font_system: &'a mut FontSystem,
}

impl<T> Deref for BorrowedWithFontSystem<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.inner
    }
}

impl<T> DerefMut for BorrowedWithFontSystem<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_ranges_exclude_overlapping_source_glyphs_in_either_load_order() {
        let bytes: &'static [u8] = include_bytes!("../../fonts/Inter-Regular.ttf");
        let mut source = fontdb::Database::new();
        source.load_font_source(fontdb::Source::Binary(Arc::new(bytes)));
        let face = source.faces().next().unwrap().clone();
        for order in [[0, 1], [1, 0]] {
            let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), fontdb::Database::new());
            let mut ids = [fontdb::ID::dummy(); 2];
            let allowed = [[(0x61, 0x7a)], [(0x2c, 0x2c)]];
            for index in order {
                ids[index] = fonts.insert_font_face(face.clone(), Some(Arc::from(allowed[index])));
            }
            let mut buffer = crate::Buffer::new_empty(crate::Metrics::new(14., 20.));
            buffer.set_text("a,a", &Attrs::new(), crate::Shaping::Advanced, None);
            buffer.shape_until_scroll(&mut fonts, false);
            let line = buffer.layout_runs().next().unwrap();
            assert_eq!(line.glyphs.iter().map(|glyph| glyph.font_id).collect::<Vec<_>>(), [ids[0], ids[1], ids[0]]);
            assert!(line.glyphs.iter().all(|glyph| glyph.glyph_id != 0));
        }
    }

    #[test]
    fn font_matching_reads_each_weight_axis_in_a_font_collection() {
        let fonts: [&[u8]; 2] = [
            include_bytes!("../../fonts/Inter-Regular.ttf"),
            include_bytes!("../../fonts/InterVariable.ttf"),
        ];
        let mut collection = Vec::from(&b"ttcf\x00\x01\x00\x00\x00\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00\x00"[..]);
        for (face_index, font) in fonts.into_iter().enumerate() {
            let start = collection.len().next_multiple_of(4);
            collection.resize(start, 0);
            let start_offset = u32::try_from(start).unwrap();
            let header_offset = 12 + face_index * 4;
            collection[header_offset..header_offset + 4]
                .copy_from_slice(&start_offset.to_be_bytes());
            collection.extend_from_slice(font);
            let tables = u16::from_be_bytes(font[4..6].try_into().unwrap());
            for table in 0..usize::from(tables) {
                let offset = start + 12 + table * 16 + 8;
                let table_offset =
                    u32::from_be_bytes(collection[offset..offset + 4].try_into().unwrap());
                collection[offset..offset + 4]
                    .copy_from_slice(&(start_offset + table_offset).to_be_bytes());
            }
        }

        let mut db = fontdb::Database::new();
        let ids = db.load_font_source(fontdb::Source::Binary(Arc::new(collection)));
        assert_eq!(ids.len(), 2);
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        for weight in [600, 900] {
            let matches = fonts.get_font_matches(&Attrs::new().weight(fontdb::Weight(weight)));
            let difference = |id| {
                matches.iter().find(|face| face.id == id).unwrap().font_weight_diff
            };
            assert_eq!(difference(ids[0]), weight - 400);
            assert_eq!(difference(ids[1]), 0);
        }
    }

    #[test]
    fn font_matching_preserves_variable_weights_after_replacing_the_database() {
        let variable = include_bytes!("../../fonts/InterVariable.ttf");
        let regular = include_bytes!("../../fonts/Inter-Regular.ttf");
        let database = |font: &'static [u8]| {
            let mut db = fontdb::Database::new();
            let ids = db.load_font_source(fontdb::Source::Binary(Arc::new(font)));
            assert_eq!(ids.len(), 1);
            (db, ids[0])
        };
        let (db, variable_id) = database(variable);
        let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let matches = |fonts: &mut FontSystem, weight| {
            let matches = fonts.get_font_matches(&Attrs::new().weight(fontdb::Weight(weight)));
            assert_eq!(matches.len(), 1);
            (matches[0].id, matches[0].font_weight_diff)
        };
        for weight in [300, 600, 900] {
            assert_eq!(matches(&mut fonts, weight), (variable_id, 0));
        }

        let (db, regular_id) = database(regular);
        assert_eq!(regular_id, variable_id);
        *fonts.db_mut() = db;
        for (weight, difference) in [(300, 100), (600, 200), (900, 500)] {
            assert_eq!(matches(&mut fonts, weight), (regular_id, difference));
        }

        let (db, variable_id) = database(variable);
        *fonts.db_mut() = db;
        assert_eq!(matches(&mut fonts, 600), (variable_id, 0));
    }
}
