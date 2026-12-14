//! Custom GPU pipelines and renderer-owned graphics resources.
//!
//! ## Usage
//!
//! Draw or compute visual effects that built-in components do not provide.
//!
//! Implement [`DrawCommand`] and [`DrawablePipeline`] for drawing, or
//! [`ComputeCommand`] and [`ComputablePipeline`] for compute. Register the
//! pipeline through [`PipelineContext::register_draw_pipeline`] or
//! [`PipelineContext::register_compute_pipeline`] in a [`RenderModule`]. Install
//! the module with [`crate::EntryPoint::module`], or share it through a
//! [`crate::CompostPackage`] using [`crate::EntryRegistry::add_module`].
//!
//! Emit commands from a render policy through [`crate::RenderInput`], or attach
//! a draw policy to a layout. Reuse GPU resources across frames and upload through
//! [`GraphicsDevice`]. Pipeline creation resources specify the surface format and
//! sample count; use both when constructing WGPU pipelines.
//!
//! UI render pipelines require [`ui_stencil_state`]. Honor the supplied clip
//! rectangle, draw geometry and local-to-window transform. Keep measurements local
//! and apply the transform once. Declare background reads with
//! [`DrawCommand::sample_region`]; [`SampleRegion`] describes the sampled scene,
//! while [`DrawRegion`] describes the command's output. Prefer bounded sampling
//! regions when an effect does not need the whole scene.
//!
//! [`DrawablePipeline`] provides frame and pass hooks for batched uploads and
//! drawing. The renderer owns pass boundaries, clipping and submission.

pub(crate) mod compute;
pub(crate) mod drawer;

/// A synchronous renderer for targets without a graphics device.
pub trait CpuRenderer {
    /// Paints the complete scene into a physical-pixel surface.
    fn render(&mut self, graph: &RenderGraph, width: u32, height: u32) -> Result<(), String>;

    /// Returns the last completed frame as premultiplied sRGB RGBA8 rows.
    fn pixels(&self) -> &[u8];
}

/// Converts a positive physical Gaussian blur radius to standard deviation.
pub fn blur_radius_to_sigma(radius_px: f32) -> f32 {
    if radius_px.is_finite() && radius_px > 0.0 {
        radius_px * 0.57735 + 0.5
    } else {
        0.0
    }
}

pub use crate::{
    clip::{CircularClip, ClipRegion, ClipShape, ui_stencil_state},
    graphics::{
        FrameBuffer, GraphicsDevice, GraphicsWork, GraphicsWorkDiagnostics, ScratchFit,
        ScratchTexture, ScratchTextureDescriptor, TrackedBuffer,
    },
    pipeline_context::PipelineContext,
    render_graph::{DrawGeometry, RenderFragment, RenderFragmentOp, RenderGraph, RenderGraphOp},
    render_module::{RenderModule, SceneBlendSpace},
    render_scene::{AlphaMask, Command, DrawRegion, PaddingRect, SampleRegion},
    renderer::core::{OffscreenReadbackError, RenderCore, RenderResources},
};

pub use self::{
    compute::{
        ComputablePipeline, ComputeBatchItem, ComputeCommand, ComputeContext,
        ComputePipelineRegistry,
    },
    drawer::{DrawCommand, DrawContext, DrawablePipeline, FrameContext, PipelineRegistry},
};
