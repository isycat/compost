//! Unified painter content for vector and raster imagery.
//!
//! ## Usage
//!
//! Pass one painter value into image-like and icon-like components.
use std::{cell::RefCell, io, num::NonZeroUsize, sync::Arc, time::Duration};

use compost_ui::{Asset, LoadState, Resource, RuntimeSession, Source, asset::Bytes, time::Instant};
use lru::LruCache;

use crate::{
    image::{ImageData, decode_raster},
    image_vector::{ImageVectorData, decode_vector},
    pipelines::image_vector::command::ImageVectorVertex,
};

/// Shared visual content that can be rendered by image-like components.
///
/// Encoded SVG or raster sources are decoded off the UI thread and show
/// nothing until they are ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Painter {
    /// Content decoded from a source.
    Source(PainterSource),
    /// Vector content backed by decoded vector geometry.
    Vector(ImageVectorData),
    /// Raster content backed by decoded image pixels.
    Raster(ImageData),
}

/// A painter source that is decoded on demand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PainterSource {
    resource: Resource<Decoded>,
    encoded_bytes: usize,
}

#[derive(Clone)]
enum Decoded {
    Vector(ImageVectorData),
    Raster(ImageData),
}

const RECENT_PAINTER_BYTES: usize = 8 * 1024 * 1024;
const RECENT_PAINTER_COUNT: NonZeroUsize = NonZeroUsize::new(128).unwrap();
const RECENT_PAINTER_AGE: Duration = Duration::from_secs(30);

struct RecentPainters {
    entries: LruCache<Resource<Decoded>, (Instant, usize)>,
    bytes: usize,
}

impl Default for RecentPainters {
    fn default() -> Self {
        Self {
            entries: LruCache::sparse(RECENT_PAINTER_COUNT),
            bytes: 0,
        }
    }
}

impl RecentPainters {
    fn expire(&mut self, now: Instant) {
        while self.entries.peek_lru().is_some_and(|(_, (used, _))| {
            now.saturating_duration_since(*used) >= RECENT_PAINTER_AGE
        }) {
            self.evict();
        }
    }

    fn evict(&mut self) {
        let (_, (_, bytes)) = self.entries.pop_lru().expect("a cached painter");
        self.bytes -= bytes;
    }

    fn retain(&mut self, source: PainterSource, decoded: &Decoded, now: Instant) {
        self.expire(now);
        if let Some((used, _)) = self.entries.get_mut(&source.resource) {
            *used = now;
            return;
        }
        let decoded_bytes = match decoded {
            Decoded::Raster(image) => image.data.capacity(),
            Decoded::Vector(vector) => {
                vector.vertices.capacity() * size_of::<ImageVectorVertex>()
                    + vector.indices.capacity() * size_of::<u32>()
            }
        };
        let bytes = source.encoded_bytes.saturating_add(decoded_bytes);
        if bytes > RECENT_PAINTER_BYTES {
            return;
        }
        while self.bytes + bytes > RECENT_PAINTER_BYTES
            || self.entries.len() == self.entries.cap().get()
        {
            self.evict();
        }
        self.entries.put(source.resource, (now, bytes));
        self.bytes += bytes;
    }
}

impl PainterSource {
    fn new(source: Source) -> Self {
        if let Some(session) = RuntimeSession::current() {
            session
                .resource::<RefCell<RecentPainters>>()
                .borrow_mut()
                .expire(compost_ui::time::frame_time());
        }
        let encoded_bytes = match &source {
            Source::Memory(bytes) => bytes.len(),
            Source::Asset(_) => 0,
        };
        Self {
            resource: Resource::load(source, decode),
            encoded_bytes,
        }
    }
}

impl From<ImageVectorData> for Painter {
    fn from(data: ImageVectorData) -> Self {
        Self::Vector(data)
    }
}

impl From<ImageData> for Painter {
    fn from(data: ImageData) -> Self {
        Self::Raster(data)
    }
}

macro_rules! painter_from_source {
    ($($ty:ty),* $(,)?) => {$(
        impl From<$ty> for Painter {
            fn from(source: $ty) -> Self {
                Self::Source(PainterSource::new(source.into()))
            }
        }
    )*};
}

painter_from_source!(Source, Asset, &[u8], Vec<u8>, Arc<[u8]>);

impl Painter {
    pub(crate) fn resolve(self) -> Option<Self> {
        match self {
            Self::Source(source) => match source.resource.get() {
                LoadState::Ready(decoded) => {
                    if let Some(session) = RuntimeSession::current() {
                        session
                            .resource::<RefCell<RecentPainters>>()
                            .borrow_mut()
                            .retain(source, &decoded, compost_ui::time::frame_time());
                    }
                    Some(match decoded {
                        Decoded::Vector(data) => Self::Vector(data),
                        Decoded::Raster(data) => Self::Raster(data),
                    })
                }
                LoadState::Loading | LoadState::Failed(_) => None,
            },
            painter => Some(painter),
        }
    }
}

fn decode(bytes: Bytes) -> io::Result<Decoded> {
    decode_vector(&bytes)
        .map(Decoded::Vector)
        .or_else(|vector| {
            decode_raster(&bytes)
                .map(Decoded::Raster)
                .map_err(|raster| {
                    io::Error::other(format!("not SVG ({vector}) or raster ({raster})"))
                })
        })
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Color, Dp, Modifier, testing::UiTest};

    use crate::{boxed::boxed, image::image, modifier::ModifierExt as _, row::row};

    use super::*;

    const PNG: &[u8] = include_bytes!("../tests/fixtures/compose-image/stripes.png");
    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><path fill="#00ff00" d="M0 0h8v8H0z"/></svg>"##;

    #[test]
    #[ignore = "Requires a native GPU adapter for image uploads"]
    fn remounting_recent_encoded_images_draws_their_pixels_without_uploading_again() {
        let ui = UiTest::new()
            .viewport(16, 8)
            .rendered(crate::CompostComponents);
        let shown = ui.state(true);
        let mut ui = ui.content(move || {
            boxed()
                .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                .children(move || {
                    if shown.get() {
                        row().children(|| {
                            image()
                                .painter(PNG)
                                .modifier(Modifier::new().size(Dp(8.0), Dp(8.0)));
                            image()
                                .painter(SVG)
                                .modifier(Modifier::new().size(Dp(8.0), Dp(8.0)));
                        });
                    }
                });
        });
        ui.frames(4);
        let pixels = ui.read_pixels();
        let at = |x: usize, y: usize| &pixels[(y * 16 + x) * 4..][..4];
        assert_eq!(at(0, 4), [255, 0, 0, 255]);
        assert_eq!(at(12, 4), [0, 255, 0, 255]);
        let original = ui.graphics_work();
        let uploads = original.group("image_textures").texture_uploads;
        let buffers = original.group("vector_geometry").buffer_allocations;
        assert!(uploads > 0 && buffers > 0);
        for _ in 0..3 {
            shown.set(false);
            ui.frames(2);
            assert_eq!(ui.read_pixels(), [0, 0, 0, 255].repeat(16 * 8));
            shown.set(true);
            ui.frame();
            assert_eq!(ui.read_pixels(), pixels);
            assert_eq!(
                ui.graphics_work().group("image_textures").texture_uploads,
                uploads
            );
            assert_eq!(
                ui.graphics_work()
                    .group("vector_geometry")
                    .buffer_allocations,
                buffers
            );
        }
        shown.set(false);
        ui.frames(2);
        ui.advance(RECENT_PAINTER_AGE);
        assert!(ui.run(|| Painter::from(PNG).resolve()).is_none());
    }
}
