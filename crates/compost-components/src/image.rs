//! Raster image component and decoding utilities.
//!
//! ## Usage
//!
//! Use to display images from pre-decoded data or bytes/assets loaded once.
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    AxisConstraint, Color, ComputedData, Constraint, LayoutModifier, LayoutModifierChild,
    LayoutModifierInput, LayoutResult, MeasurementError, Modifier, Px, PxPosition, compost,
    layout::MeasureScope, modifier::ModifierCapabilityExt as _,
};

use crate::{
    boxed::center_offset,
    image_vector::TintMode,
    painter::Painter,
    pipelines::{image::command::ImageCommand, image_vector::command::ImageVectorCommand},
};

pub use crate::pipelines::image::command::ImageData;

fn placeholder_image_data() -> ImageData {
    ImageData::from_rgba(vec![0, 0, 0, 0], 1, 1)
}

pub(crate) fn decode_raster(bytes: &[u8]) -> Result<ImageData, image::ImageError> {
    let format = image::guess_format(bytes)?;
    let decoded = image::load_from_memory_with_format(bytes, format)?.into_rgba8();
    let (width, height) = decoded.dimensions();
    let pixels = decoded.into_raw();
    Ok(match format {
        image::ImageFormat::WebP => ImageData::from_webp(pixels, width, height),
        _ => ImageData::from_rgba(pixels, width, height),
    })
}

impl ImageBuilder {
    /// Replaces the image content with a shared painter value.
    pub fn painter(&self, painter: impl Into<Painter>) -> Self {
        let value = Some(painter.into());
        self.props
            .configure("painter", move |props| props.painter = value);
        Self { props: self.props }
    }
}

#[derive(Clone, PartialEq)]
struct ImageLayout {
    painter: Painter,
    filter_quality: FilterQuality,
    tint: Option<Color>,
}

/// Sampling quality for raster images.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FilterQuality {
    /// Bilinear sampling from the original image.
    #[default]
    Low,
    /// Bilinear sampling from the closest available mip level when shrinking.
    Medium,
}

/// How an image fits inside its measured bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentScale {
    /// Preserve aspect ratio and show the whole image.
    #[default]
    Fit,
    /// Preserve aspect ratio and crop excess content equally on opposite sides.
    Crop,
    /// Stretch the image to both dimensions of its bounds.
    FillBounds,
}

#[derive(Clone, Copy, PartialEq)]
struct ScaleImage {
    intrinsic: ComputedData,
    mode: ContentScale,
}

impl ScaleImage {
    fn scaled(self, target: ComputedData) -> ComputedData {
        let w = self.intrinsic.width.to_f32();
        let h = self.intrinsic.height.to_f32();
        if self.mode == ContentScale::FillBounds || w == 0.0 || h == 0.0 {
            return target;
        }
        if target.width == Px::ZERO || target.height == Px::ZERO {
            return ComputedData {
                width: Px::ZERO,
                height: Px::ZERO,
            };
        }
        let sx = target.width.to_f32() / w;
        let sy = target.height.to_f32() / h;
        let scale = if self.mode == ContentScale::Crop {
            sx.max(sy)
        } else {
            sx.min(sy)
        };
        ComputedData {
            width: clamp_f32_to_px(w * scale),
            height: clamp_f32_to_px(h * scale),
        }
    }
}

impl LayoutModifier for ScaleImage {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let constraints = input.layout_input.parent_constraint();
        let constrain = |size: ComputedData| ComputedData {
            width: constraints.width().clamp(size.width),
            height: constraints.height().clamp(size.height),
        };
        let viewport = constrain(self.scaled(constrain(self.intrinsic)));
        let painted = self.scaled(viewport);
        child.measure(&Constraint::new(
            AxisConstraint::exact(painted.width),
            AxisConstraint::exact(painted.height),
        ))?;
        child.place(PxPosition::new(
            center_offset(viewport.width, painted.width),
            center_offset(viewport.height, painted.height),
        ));
        Ok(LayoutResult::new(viewport))
    }
}

impl compost_ui::LayoutPolicy for ImageLayout {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        let constraints = input.parent_constraint();
        Ok(LayoutResult::new(ComputedData {
            width: constraints.width().min,
            height: constraints.height().min,
        }))
    }

    fn measure_eq(&self, other: &Self) -> bool {
        self.painter == other.painter
    }

    fn placement_eq(&self, other: &Self) -> bool {
        self.painter == other.painter
    }
}

impl compost_ui::DrawModifierNode for ImageLayout {
    fn draw(
        &self,
        ctx: &mut compost_ui::DrawModifierContext<'_, '_>,
        content: &mut dyn compost_ui::DrawModifierContent,
    ) {
        let input = &mut *ctx.render_input;
        match &self.painter {
            Painter::Source(_) => {}
            Painter::Raster(data) => {
                let image_command = ImageCommand {
                    data: data.clone(),
                    opacity: 1.0,
                    // A bitmap painter samples a strict source rectangle. Mip texels can
                    // incorporate neighbors outside that rectangle, even at its edges.
                    filter_quality: match self.filter_quality {
                        FilterQuality::Low | FilterQuality::Medium => FilterQuality::Low,
                    },
                    tint: self.tint.map(|color| (color, TintMode::Solid)),
                };
                input
                    .metadata_mut()
                    .fragment_mut()
                    .push_draw_command(image_command);
            }
            Painter::Vector(data) => {
                let vector_command = ImageVectorCommand {
                    blur_sigma: 0.0,
                    data: data.clone(),
                    tint: self.tint.unwrap_or(Color::WHITE),
                    tint_mode: if self.tint.is_some() {
                        TintMode::Solid
                    } else {
                        TintMode::Multiply
                    },
                    rotation: 0.0,
                };
                input
                    .metadata_mut()
                    .fragment_mut()
                    .push_draw_command(vector_command);
            }
        }
        content.draw(input);
    }
}

/// # image
///
/// Renders a raster image, fitting it to the available space or its intrinsic
/// size.
///
/// ## Usage
///
/// Display a raster or vector asset using a shared painter payload.
///
/// ## Parameters
///
/// - `painter` - optional painter payload for vector or raster imagery.
/// - `content_scale` - centered scaling inside the bounds, defaulting to fit.
/// - `filter_quality` - raster sampling quality, defaulting to `Low`.
/// - `tint` - optional solid color applied through the image's alpha mask.
/// - `modifier` - node-local layout, drawing, and interaction modifiers.
///
/// ## Examples
///
/// ```
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// use compost_components::image::{ImageData, image};
///
/// let image_data = ImageData::from_rgba(vec![255, 255, 255, 255], 1, 1);
///
/// image().painter(image_data);
/// # }
/// ```
#[compost]
pub fn image(
    #[prop(skip_setter)] painter: Option<Painter>,
    content_scale: Option<ContentScale>,
    filter_quality: Option<FilterQuality>,
    tint: Option<Color>,
    modifier: Option<Modifier>,
) {
    let painter = painter
        .and_then(Painter::resolve)
        .unwrap_or_else(|| Painter::Raster(placeholder_image_data()));
    let (width, height) = match &painter {
        Painter::Source(_) => (Px::ZERO, Px::ZERO),
        Painter::Vector(v) => (
            clamp_f32_to_px(v.viewport_width),
            clamp_f32_to_px(v.viewport_height),
        ),
        Painter::Raster(r) => (
            Px(i32::try_from(r.width).unwrap_or(i32::MAX)),
            Px(i32::try_from(r.height).unwrap_or(i32::MAX)),
        ),
    };
    let mode = content_scale.unwrap_or_default();
    let mut modifier = modifier.unwrap_or_default();
    if mode == ContentScale::Crop {
        modifier = modifier.clip_to_bounds();
    }
    let modifier = modifier.push_layout(ScaleImage {
        intrinsic: ComputedData { width, height },
        mode,
    });
    let policy = ImageLayout {
        painter,
        filter_quality: filter_quality.unwrap_or_default(),
        tint,
    };
    compost_ui::layout::layout(policy.clone())
        .draw(policy)
        .modifier(modifier);
}

pub(crate) fn clamp_f32_to_px(value: f32) -> Px {
    let clamped = value.max(0.0).min(i32::MAX as f32);
    Px(clamped.round() as i32)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use compost_ui::{Dp, testing::UiTest};

    use super::*;

    #[test]
    #[ignore = "Requires a native GPU adapter for image sampling"]
    fn a_reduced_bitmap_painter_samples_between_the_central_source_texels() {
        let stripes = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
        ];
        let pixels = ImageData::from_rgba(stripes.repeat(4).concat(), 4, 4);
        let mut ui = UiTest::new()
            .viewport(1, 1)
            .rendered(crate::CompostComponents)
            .content(move || {
                image()
                    .painter(pixels.clone())
                    .filter_quality(FilterQuality::Medium)
                    .modifier(Modifier::new().fill_max_size());
            });
        ui.frames(3);
        assert_eq!(ui.read_pixels(), [0, 255, 0, 255]);
    }

    #[test]
    #[ignore = "Requires a native GPU adapter for image uploads"]
    fn a_static_image_finishes_uploading_across_frames_without_an_input_event() {
        let pixels = [0, 255, 0, 255].repeat(1024 * 1025);
        let painter = ImageData::from_rgba(pixels, 1024, 1025);
        let mut ui = UiTest::new()
            .viewport(16, 16)
            .rendered(crate::CompostComponents)
            .content(move || {
                image()
                    .painter(painter.clone())
                    .content_scale(ContentScale::FillBounds)
                    .filter_quality(FilterQuality::Low)
                    .modifier(Modifier::new().fill_max_size());
            });
        for _ in 0..3 {
            ui.frame();
        }
        assert_eq!(ui.read_pixels(), [0, 255, 0, 255].repeat(16 * 16));
    }

    #[test]
    #[ignore = "Requires a native GPU adapter for image sampling"]
    fn image_and_icon_tints_filter_coverage_without_changing_shared_pixels() {
        use crate::md3::{icon::icon, theme::ContentColor};
        use crate::modifier::ModifierExt as _;

        let pixels = ImageData::from_rgba(vec![255, 0, 255, 128], 1, 1);
        let cyan = Color::from_srgba8(0, 255, 255, 128);
        for (case, expected) in [
            ("image", [128, 0, 128]),
            ("solid image", [0, 64, 64]),
            ("inherited icon", [0, 64, 64]),
            ("explicit icon", [0, 0, 64]),
            ("multiply icon", [0, 0, 64]),
        ] {
            let pixels = pixels.clone();
            let mut ui = UiTest::new()
                .viewport(16, 16)
                .rendered(crate::CompostComponents)
                .content(move || {
                    let pixels = pixels.clone();
                    crate::boxed::boxed()
                        .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                        .children(move || {
                            let pixels = pixels.clone();
                            compost_ui::provide_context(
                                ContentColor { current: cyan },
                                move || match case {
                                    "image" => {
                                        image()
                                            .painter(pixels)
                                            .modifier(Modifier::new().size(Dp(16.0), Dp(16.0)));
                                    }
                                    "solid image" => {
                                        image()
                                            .painter(pixels)
                                            .tint(cyan)
                                            .modifier(Modifier::new().size(Dp(16.0), Dp(16.0)));
                                    }
                                    _ => {
                                        let view = icon().painter(pixels).size(Dp(16.0));
                                        if case == "explicit icon" {
                                            view.tint(Color::from_srgba8(0, 0, 255, 128));
                                        } else if case == "multiply icon" {
                                            view.tint(cyan).tint_mode(TintMode::Multiply);
                                        }
                                    }
                                },
                            );
                        });
                });
            ui.frames(3);
            let rgba = ui.read_pixels();
            let center = &rgba[(8 * 16 + 8) * 4..][..4];
            for (channel, expected) in center.iter().zip(expected) {
                assert!(channel.abs_diff(expected) <= 1, "{case}: {center:?}");
            }
            assert_eq!(center[3], 255, "{case}: {center:?}");
        }
    }

    #[test]
    #[ignore = "Requires a native GPU adapter for image sampling"]
    fn image_pixels_match_compose_at_integer_and_fractional_density() {
        use crate::modifier::ModifierExt as _;

        let stripes = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
        ];
        let data = ImageData::from_rgba(stripes.repeat(2).concat(), 4, 2);
        let fixtures =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/compose-image");
        let decoded = decode_raster(&std::fs::read(fixtures.join("stripes.png")).unwrap()).unwrap();
        let swatch = decode_raster(&std::fs::read(fixtures.join("swatch.png")).unwrap()).unwrap();
        for (name, mode, bitmap) in [
            ("fit", None, &data),
            ("crop", Some(ContentScale::Crop), &data),
            ("fill", Some(ContentScale::FillBounds), &data),
            ("decoded", Some(ContentScale::FillBounds), &decoded),
            ("swatch", Some(ContentScale::FillBounds), &swatch),
        ] {
            for extent in [16_u32, 24] {
                let painter = bitmap.clone();
                let mut renderer = UiTest::new()
                    .viewport(extent, extent)
                    .scale_factor(f64::from(extent) / 16.0)
                    .rendered(crate::CompostComponents)
                    .content(move || {
                        let painter = painter.clone();
                        crate::boxed::boxed()
                            .modifier(Modifier::new().fill_max_size().background(Color::BLACK))
                            .children(move || {
                                let view = image()
                                    .painter(painter.clone())
                                    .modifier(Modifier::new().size(Dp(16.0), Dp(16.0)));
                                if let Some(mode) = mode {
                                    view.content_scale(mode);
                                }
                            });
                    });
                renderer.frames(3);
                let expected =
                    ::image::open(fixtures.join(format!("kotlin-gpu-{name}-{extent}.png")))
                        .unwrap()
                        .to_rgba8();
                // Sampled values that fall between two steps are rounded by the graphics driver.
                let pixels = renderer.read_pixels();
                assert_eq!(pixels.len(), expected.as_raw().len());
                for (index, (actual, expected)) in pixels.iter().zip(expected.as_raw()).enumerate()
                {
                    assert!(
                        actual.abs_diff(*expected) <= 1,
                        "{name} at {extent} px, byte {index}: {actual} != {expected}"
                    );
                }
            }
        }
    }
}
