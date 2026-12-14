//! Fonts loaded on demand when text uses their family or Unicode ranges.
//!
//! Generic text families resolve against the faces available to the renderer.
//! On Windows, the default sans-serif family is Segoe UI when available.
//! Web builds can embed additional startup faces by setting
//! `COMPOST_WEB_FONT_FILES` to a platform-separated list of font file paths
//! at build time. Embedded faces are available for the first layout.
//! Applications can also register [`Fonts`] or a [`FontStylesheet`] at their entry.

#[cfg(target_family = "wasm")]
mod web;

use std::{borrow::Cow, cell::RefCell, io, num::NonZeroUsize, rc::Rc, sync::Arc};

use compost_ui::{
    Asset, CompostPackage, Dispatcher, EntryRegistry, LoadState, Resource, asset::Bytes, on,
};
use glyphon::fontdb::{self, Database, FaceInfo};
use lru::LruCache;
use smallvec::SmallVec;

pub use compost_ui::FontAsset as Font;

use crate::pipelines::text::pipeline::write_font_system;

#[cfg(target_family = "wasm")]
use web::fetch;

/// An entry package supplying fonts on demand.
pub struct Fonts(
    /// Font sources available to this application.
    pub &'static [Font],
);

/// An entry package supplying the fonts declared by a CSS stylesheet's
/// `@font-face` rules, such as a web font CDN. Each rule's file is fetched when
/// text uses a character in its `unicode-range`.
///
/// Remote fonts are available on the web. Other platforms report the
/// stylesheet as unavailable; package fonts with [`Fonts`] instead.
pub struct FontStylesheet(
    /// Stylesheet URL.
    pub &'static str,
);

impl CompostPackage for Fonts {
    fn register(self, _: &mut EntryRegistry) {
        let registry = registry();
        let mut registry = registry.borrow_mut();
        for font in self.0 {
            let font = FontSource::from(*font);
            if !registry
                .sources
                .entries
                .iter()
                .any(|source| source.origin == font.origin)
            {
                registry.sources.push(font);
            }
        }
    }
}

impl CompostPackage for FontStylesheet {
    fn register(self, _: &mut EntryRegistry) {
        let registry = registry();
        let mut registry = registry.borrow_mut();
        if !registry.stylesheets.iter().any(|sheet| sheet.url == self.0) {
            registry.stylesheets.push(Stylesheet::new(self.0));
        }
    }
}

struct Stylesheet {
    url: &'static str,
    faces: Option<Resource<Arc<[FontFace]>>>,
}

impl Stylesheet {
    fn new(url: &'static str) -> Self {
        Self { url, faces: None }
    }
}

#[derive(Clone)]
struct FontFace {
    family: String,
    src: String,
    ranges: Vec<(u32, u32)>,
}

#[derive(Clone, PartialEq)]
enum FontOrigin {
    Asset(Asset),
    Url(Arc<str>),
}

impl FontOrigin {
    fn load(&self) -> Resource<Arc<[FaceInfo]>> {
        match self {
            Self::Asset(asset) => Resource::load(*asset, parse_font),
            Self::Url(url) => {
                let url = Arc::clone(url);
                Resource::spawn_local(async move {
                    let bytes = fetch(&url).await?;
                    on(Dispatcher::Default, async move { parse_font(bytes) }).await
                })
            }
        }
    }
}

#[derive(Clone)]
struct FontSource {
    origin: FontOrigin,
    family: Cow<'static, str>,
    fallback: Cow<'static, [(u32, u32)]>,
    coverage: Cow<'static, [(u32, u32)]>,
}

type SourceIndices = SmallVec<[usize; 4]>;

struct FontSources {
    entries: Vec<FontSource>,
    matches: LruCache<(Option<&'static str>, Option<char>), SourceIndices>,
}

impl Default for FontSources {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            matches: LruCache::sparse(NonZeroUsize::new(512).unwrap()),
        }
    }
}

impl FontSources {
    fn push(&mut self, source: FontSource) {
        self.matches.clear();
        self.entries.push(source);
    }

    fn matching(&mut self, text: &str, family: Option<&'static str>) -> SourceIndices {
        let mut selected = SourceIndices::new();
        if self.entries.is_empty() {
            return selected;
        }
        let mut include = |character| {
            let matches = self.matches.get_or_insert((family, character), || {
                self.entries
                    .iter()
                    .enumerate()
                    .filter_map(|(index, source)| {
                        source.matches(family, character).then_some(index)
                    })
                    .collect()
            });
            for &index in matches {
                if let Err(at) = selected.binary_search(&index) {
                    selected.insert(at, index);
                }
            }
        };
        if text.is_empty() {
            include(None);
        } else {
            for character in text.chars() {
                include(Some(character));
            }
        }
        selected
    }
}

impl From<Font> for FontSource {
    fn from(font: Font) -> Self {
        Self {
            origin: FontOrigin::Asset(font.asset),
            family: font.family.into(),
            fallback: font.fallback.into(),
            coverage: font.coverage.into(),
        }
    }
}

struct FontRequest {
    font: FontSource,
    faces: Resource<Arc<[FaceInfo]>>,
    /// Revision that installed the font; zero when it failed to load.
    installed: Option<u64>,
}

#[cfg_attr(not(target_family = "wasm"), derive(Default))]
struct FontRegistry {
    sources: FontSources,
    stylesheets: Vec<Stylesheet>,
    requests: Vec<FontRequest>,
    revision: u64,
}

#[cfg(target_family = "wasm")]
impl Default for FontRegistry {
    fn default() -> Self {
        Self {
            sources: FontSources::default(),
            stylesheets: [
                "https://cdn.jsdelivr.net/npm/@fontsource-variable/roboto/index.css",
                "https://cdn.jsdelivr.net/npm/@fontsource-variable/noto-sans-sc/index.css",
            ]
            .map(Stylesheet::new)
            .into(),
            requests: Vec::new(),
            revision: 0,
        }
    }
}

fn registry() -> Rc<RefCell<FontRegistry>> {
    compost_ui::runtime_resource::<RefCell<FontRegistry>>()
}

pub(crate) fn prepare(text: &str, family: Option<&'static str>) -> u64 {
    let registry = registry();
    let mut registry = registry.borrow_mut();
    let FontRegistry {
        sources,
        stylesheets,
        requests,
        revision,
    } = &mut *registry;
    stylesheets.retain_mut(|sheet| {
        match sheet
            .faces
            .get_or_insert_with(|| {
                let url = sheet.url;
                Resource::spawn_local(async move { parse_stylesheet(fetch(url).await?) })
            })
            .get()
        {
            LoadState::Loading => return true,
            LoadState::Ready(faces) => {
                for face in faces.iter() {
                    sources.push(face.font(sheet.url));
                }
            }
            LoadState::Failed(_) => {}
        }
        false
    });
    let mut key = 0;
    for index in sources.matching(text, family) {
        let font = &sources.entries[index];
        let index = match requests
            .iter()
            .position(|request| request.font.origin == font.origin)
        {
            Some(index) => index,
            None => {
                requests.push(FontRequest {
                    font: font.clone(),
                    faces: font.origin.load(),
                    installed: None,
                });
                requests.len() - 1
            }
        };
        let installed = match requests[index].installed {
            Some(installed) => installed,
            None => match requests[index].faces.get() {
                LoadState::Loading => continue,
                LoadState::Ready(faces) => {
                    let replace = !requests.iter().any(|request| {
                        request.installed.is_some_and(|installed| installed > 0)
                            && request.font.family == font.family
                    });
                    let mut fonts = write_font_system();
                    if replace {
                        let existing = fonts
                            .db()
                            .faces()
                            .filter(|face| {
                                face.families.iter().any(|(name, _)| *name == font.family)
                            })
                            .map(|face| face.id)
                            .collect::<Vec<_>>();
                        for id in existing {
                            fonts.remove_font_face(id);
                        }
                    }
                    let ranges = matches!(font.origin, FontOrigin::Url(_))
                        .then(|| Arc::from(font.coverage.as_ref()));
                    for face in faces.iter() {
                        fonts.insert_font_face(face.clone(), ranges.clone());
                    }
                    *revision += 1;
                    *revision
                }
                LoadState::Failed(_) => 0,
            },
        };
        requests[index].installed = Some(installed);
        key = key.max(installed);
    }
    key
}

#[cfg(test)]
pub(crate) fn hold_font_load(font: Font) {
    let registry = registry();
    let mut registry = registry.borrow_mut();
    let font = FontSource::from(font);
    registry.requests.push(FontRequest {
        font: font.clone(),
        faces: Resource::spawn_local(std::future::pending()),
        installed: None,
    });
    registry.sources.push(font);
}

impl FontSource {
    fn matches(&self, family: Option<&str>, character: Option<char>) -> bool {
        let contains = |ranges: &[(u32, u32)]| {
            character.is_some_and(|c| {
                ranges
                    .iter()
                    .any(|&(start, end)| (start..=end).contains(&(c as u32)))
            })
        };
        (family == Some(&*self.family) || contains(&self.fallback))
            && (self.coverage.is_empty() || contains(&self.coverage))
    }
}

fn parse_font(bytes: Bytes) -> io::Result<Arc<[FaceInfo]>> {
    let bytes = if bytes.starts_with(b"wOF2") {
        wuff::decompress_woff2(&bytes)
            .map_err(|error| io::Error::other(format!("{error:?}")))?
            .into()
    } else {
        bytes
    };
    let mut db = Database::new();
    db.load_font_source(fontdb::Source::Binary(Arc::new(bytes)));
    let faces = db.faces().cloned().collect::<Arc<[_]>>();
    if faces.is_empty() {
        return Err(io::Error::other("font contains no supported faces"));
    }
    Ok(faces)
}

#[cfg(not(target_family = "wasm"))]
async fn fetch(url: &str) -> io::Result<Bytes> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("remote font {url} requires the web platform"),
    ))
}

fn parse_stylesheet(bytes: Bytes) -> io::Result<Arc<[FontFace]>> {
    let css = std::str::from_utf8(&bytes).map_err(io::Error::other)?;
    Ok(css
        .split("@font-face")
        .skip(1)
        .filter_map(|rule| {
            let rule = &rule[rule.find('{')? + 1..rule.find('}')?];
            let property = |name: &str| {
                rule.split(';').find_map(|declaration| {
                    let (key, value) = declaration.split_once(':')?;
                    (key.trim() == name).then(|| value.trim())
                })
            };
            let src = property("src")?;
            let src = &src[src.find("url(")? + 4..];
            let src = src[..src.find(')')?].trim_matches(['"', '\'']);
            let ranges = property("unicode-range").map_or_else(
                || vec![(0, 0x10ffff)],
                |ranges| {
                    ranges
                        .split(',')
                        .filter_map(|range| {
                            let range = range.trim().strip_prefix("U+")?;
                            let (start, end) = range.split_once('-').unwrap_or((range, range));
                            let parse = |value: &str, fill| {
                                u32::from_str_radix(&value.replace('?', fill), 16).ok()
                            };
                            Some((parse(start, "0")?, parse(end, "F")?))
                        })
                        .collect()
                },
            );
            Some(FontFace {
                family: property("font-family")?
                    .trim_matches(['"', '\''])
                    .to_owned(),
                src: src.to_owned(),
                ranges,
            })
        })
        .collect())
}

impl FontFace {
    fn font(&self, stylesheet: &str) -> FontSource {
        let url = if self.src.contains("://") {
            self.src.clone()
        } else {
            let base = &stylesheet[..stylesheet.rfind('/').map_or(0, |end| end + 1)];
            format!("{base}{}", self.src.trim_start_matches("./"))
        };
        FontSource {
            origin: FontOrigin::Url(url.into()),
            family: self.family.clone().into(),
            fallback: self.ranges.clone().into(),
            coverage: self.ranges.clone().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_requests_named_and_fallback_files_in_registration_order() {
        let css = br#"
            @font-face { font-family: Latin; src: url(latin); unicode-range: U+0041-005A; }
            @font-face { font-family: CJK; src: url(cjk); unicode-range: U+732B; }
        "#;
        let faces = parse_stylesheet(Bytes::from(&css[..])).unwrap();
        let mut sources = FontSources::default();
        for face in faces.iter() {
            sources.push(face.font("test.css"));
        }
        assert_eq!(&sources.matching("猫AA猫", None)[..], &[0, 1]);
        assert!(sources.matching("a", None).is_empty());
        let mut named = faces[0].font("test.css");
        named.coverage = Cow::Borrowed(&[]);
        named.fallback = Cow::Borrowed(&[]);
        sources.push(named);
        assert_eq!(&sources.matching("a", Some("Latin"))[..], &[2]);
        assert_eq!(&sources.matching("", Some("Latin"))[..], &[2]);
        assert!(sources.matching("a", None).is_empty());
        let mut appended = faces[0].font("other.css");
        appended.fallback = Cow::Borrowed(&[(0x61, 0x7a)]);
        appended.coverage = Cow::Borrowed(&[(0x61, 0x65)]);
        sources.push(appended);
        assert_eq!(&sources.matching("a", None)[..], &[3]);
        assert!(sources.matching("z", None).is_empty());
    }

    #[test]
    fn stylesheet_rules_resolve_files_and_unicode_ranges() {
        let css = br#"
            /* latin */
            @font-face {
              font-family: 'Example Sans';
              src: url(./files/latin.woff2) format('woff2');
              unicode-range: U+0000-00FF, U+4??, U+2014;
            }
            @font-face { font-family: "Other"; src: url("https://cdn.test/other.ttf"); }
        "#;
        let fonts = parse_stylesheet(Bytes::from(&css[..]))
            .unwrap()
            .iter()
            .map(|face| face.font("https://cdn.test/sans/index.css"))
            .collect::<Vec<_>>();
        assert!(
            fonts[0].origin == FontOrigin::Url("https://cdn.test/sans/files/latin.woff2".into())
        );
        assert_eq!(fonts[0].family, "Example Sans");
        assert_eq!(
            *fonts[0].coverage,
            [(0, 0xff), (0x400, 0x4ff), (0x2014, 0x2014)]
        );
        assert!(fonts[1].origin == FontOrigin::Url("https://cdn.test/other.ttf".into()));
        assert_eq!(*fonts[1].coverage, [(0, 0x10ffff)]);
    }
}
