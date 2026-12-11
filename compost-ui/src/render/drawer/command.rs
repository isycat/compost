//! Draw command traits and barrier requirements.

use downcast_rs::{Downcast, impl_downcast};
use dyn_clone::DynClone;

use crate::{
    px::{PxPosition, PxRect, PxSize},
    render_graph::DrawGeometry,
    render_scene::{DrawRegion, PaddingRect, SampleRegion},
};

/// Trait for graphics rendering commands that can be processed by draw
/// pipelines.
///
/// Implement this trait for structs that represent graphics operations such as
/// shape drawing, text rendering, image display, or custom visual effects.
///
/// # Example
///
/// ```
/// use compost_ui::render::DrawCommand;
///
/// #[derive(Clone, PartialEq)]
/// struct RectangleCommand {
///     color: [f32; 4],
///     corner_radius: f32,
/// }
///
/// impl DrawCommand for RectangleCommand {
///     fn apply_opacity(&mut self, opacity: f32) {
///         self.color[3] *= opacity.clamp(0.0, 1.0);
///     }
/// }
/// ```
pub trait DrawCommand: DynClone + Downcast + Send + Sync {
    /// Whether this command's pipeline applies the circular clip in its draw context.
    fn supports_circular_clip(&self) -> bool {
        false
    }

    /// Whether the pipeline maps its vertices through the full local-to-target
    /// transform, including rotation. The renderer can submit these commands
    /// directly when all drawing in a rotated subtree supports it.
    fn supports_rotation(&self) -> bool {
        false
    }

    /// Whether unchanged commands can keep their pixels between frames.
    ///
    /// Opt in only when every visual change invalidates the command's paint
    /// fragment or geometry, or a pipeline calls
    /// [`GraphicsDevice::defer_upload`](crate::render::GraphicsDevice::defer_upload)
    /// while the command's immutable source pixels are still uploading.
    /// Applying opacity must preserve the declared draw and sampling regions.
    fn supports_partial_redraw(&self) -> bool {
        false
    }

    /// Whether a sampled draw reads only the backdrop at the pixel it writes.
    /// This permits redrawing a damaged part of a stable draw independently.
    fn samples_destination_pixel_only(&self) -> bool {
        false
    }

    /// Whether this draw generates the same pixels as another draw at equal geometry.
    ///
    /// Opt in only for draws whose full pixel output is determined by the command,
    /// its geometry, and the target configuration. Draws with mutable resources,
    /// frame dependencies, or scene sampling must keep the default.
    fn has_identical_pixels(&self, _other: &dyn DrawCommand) -> bool {
        false
    }

    /// Specifies sample requirements for this draw operation.
    ///
    /// Defaults to `None` (no scene sampling).
    fn sample_region(&self) -> Option<SampleRegion> {
        None
    }

    /// Narrows the sampling requirement for a particular scene attachment.
    /// The returned region must fit inside [`Self::sample_region`].
    fn sample_region_in(&self, _space: crate::render::SceneBlendSpace) -> Option<SampleRegion> {
        self.sample_region()
    }

    /// Specifies the drawing region for this command.
    ///
    /// Defaults to the command's own bounds.
    fn draw_region(&self) -> DrawRegion {
        DrawRegion::PaddedLocal(PaddingRect::ZERO)
    }

    /// Whether this command's paint depends on its window position or viewport size.
    fn uses_viewport(&self) -> bool {
        false
    }

    /// Resolves viewport-dependent paint before its drawing and sampling regions are read.
    ///
    /// A returned size and offset replace the command size and adjust its origin in local pixels.
    fn resolve_viewport(
        &mut self,
        _geometry: DrawGeometry,
        _viewport: PxSize,
    ) -> Option<(PxSize, PxPosition)> {
        None
    }

    /// Applies an opacity multiplier to this command.
    ///
    /// In most cases you must implement this on your command to support
    /// opacity changes in the UI.
    fn apply_opacity(&mut self, opacity: f32);

    /// Returns an absolute rectangle used for ordering decisions.
    ///
    /// The default implementation returns `None`, which falls back to the draw
    /// region derived from the command size and position.
    fn ordering_rect(&self, _geometry: DrawGeometry) -> Option<PxRect> {
        None
    }
}

impl_downcast!(DrawCommand);

dyn_clone::clone_trait_object!(DrawCommand);
