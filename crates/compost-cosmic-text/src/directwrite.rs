use std::{mem::ManuallyDrop, sync::OnceLock};

use swash::scale::image::Image;
use windows::{
    core::{Interface, HSTRING},
    Win32::Graphics::DirectWrite::*,
};

use crate::{CacheKey, CacheKeyFlags};

fn factory() -> Option<&'static IDWriteFactory2> {
    static FACTORY: OnceLock<Option<IDWriteFactory2>> = OnceLock::new();
    FACTORY
        .get_or_init(|| unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok() })
        .as_ref()
}

/// Returns the display gamma and enhanced contrast used for text on this desktop.
pub fn system_text_rendering_parameters() -> Option<(f32, f32)> {
    let params = unsafe { factory()?.CreateRenderingParams().ok()? };
    Some(unsafe { (params.GetGamma(), params.GetEnhancedContrast()) })
}

pub(crate) struct Face {
    face: IDWriteFontFace,
    smoothing: crate::windows_smoothing::Smoothing,
}

impl Face {
    pub(crate) fn new(info: &fontdb::FaceInfo, bytes: &[u8]) -> Option<Self> {
        let font = skrifa::FontRef::from_index(bytes, info.index).ok()?;
        let smoothing = crate::windows_smoothing::Smoothing::new(&font)?;
        let factory = factory()?;
        let file = match &info.source {
            fontdb::Source::SharedFile(path, _) | fontdb::Source::File(path) => unsafe {
                factory
                    .CreateFontFileReference(&HSTRING::from(path.as_os_str()), None)
                    .ok()?
            },
            fontdb::Source::Binary(_) => {
                static LOADER: OnceLock<Option<IDWriteInMemoryFontFileLoader>> = OnceLock::new();
                let loader = LOADER
                    .get_or_init(|| unsafe {
                        let loader = factory
                            .cast::<IDWriteFactory5>()
                            .ok()?
                            .CreateInMemoryFontFileLoader()
                            .ok()?;
                        factory.RegisterFontFileLoader(&loader).ok()?;
                        Some(loader)
                    })
                    .as_ref()?;
                // With no owner object the loader takes a copy before returning.
                unsafe {
                    loader
                        .CreateInMemoryFontFileReference(
                            factory,
                            bytes.as_ptr().cast(),
                            u32::try_from(bytes.len()).ok()?,
                            None,
                        )
                        .ok()?
                }
            }
        };
        let face: IDWriteFontFace = unsafe {
            factory
                .cast::<IDWriteFactory3>()
                .ok()?
                .CreateFontFaceReference(&file, info.index, DWRITE_FONT_SIMULATIONS_NONE)
                .ok()?
                .CreateFontFace()
                .ok()?
                .cast()
                .ok()?
        };
        Some(Self { face, smoothing })
    }

    pub(crate) fn image(&self, key: CacheKey) -> Option<Image> {
        let size = f32::from_bits(key.font_size_bits);
        let symmetric = self.smoothing.symmetric(size);
        let mode = if symmetric {
            DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC
        } else {
            DWRITE_RENDERING_MODE_NATURAL
        };
        let grid = if key.flags.contains(CacheKeyFlags::DISABLE_HINTING) {
            DWRITE_GRID_FIT_MODE_DISABLED
        } else {
            DWRITE_GRID_FIT_MODE_DEFAULT
        };
        let matrix = DWRITE_MATRIX {
            m11: 1.0,
            m12: 0.0,
            m21: 0.0,
            m22: 1.0,
            dx: key.x_bin.as_float(),
            dy: key.y_bin.as_float(),
        };
        let advance = 0.0;
        let offset = DWRITE_GLYPH_OFFSET::default();
        let factory = factory()?;
        let mut run = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(Some(self.face.clone())),
            fontEmSize: size,
            glyphCount: 1,
            glyphIndices: &key.glyph_id,
            glyphAdvances: &advance,
            glyphOffsets: &offset,
            ..Default::default()
        };
        let analysis = unsafe {
            let result = factory.CreateGlyphRunAnalysis(
                &run,
                Some(&matrix),
                mode,
                DWRITE_MEASURING_MODE_NATURAL,
                grid,
                DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                0.0,
                0.0,
            );
            ManuallyDrop::drop(&mut run.fontFace);
            result.ok()?
        };
        let bounds = unsafe {
            analysis
                .GetAlphaTextureBounds(DWRITE_TEXTURE_ALIASED_1x1)
                .ok()?
        };
        let mut image = Image::new();
        if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
            return Some(image);
        }
        let width = bounds.right.checked_sub(bounds.left)? as u32;
        let height = bounds.bottom.checked_sub(bounds.top)? as u32;
        let len = width.checked_mul(height)? as usize;
        image.data.try_reserve_exact(len).ok()?;
        image.data.resize(len, 0);
        unsafe {
            analysis
                .CreateAlphaTexture(DWRITE_TEXTURE_ALIASED_1x1, &bounds, &mut image.data)
                .ok()?;
        }
        image.placement = swash::zeno::Placement {
            left: bounds.left,
            top: bounds.top.checked_neg()?,
            width,
            height,
        };
        Some(image)
    }
}
