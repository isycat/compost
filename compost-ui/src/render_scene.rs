//! Render command definitions for frame graphs

use crate::{
    px::{Px, PxRect},
    render::{ComputeCommand, DrawCommand},
};

/// Scene region a command samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SampleRegion {
    /// The command needs to sample from the entire previously rendered scene.
    /// This will cause a full-screen texture copy.
    Global,
    /// The command needs to sample from a region relative to its own bounding
    /// box.
    PaddedLocal(PaddingRect),
    /// The command needs to sample from a specific, absolute region of the
    /// screen.
    Absolute(PxRect),
}

/// Defines the drawing region for a rendering command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawRegion {
    /// The command draws to the entire surface.
    Global,
    /// The command draws to a region relative to its own bounding box.
    PaddedLocal(PaddingRect),
    /// The command draws to a specific, absolute region of the screen.
    Absolute(PxRect),
}

/// Padding values for all four sides of a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaddingRect {
    /// Padding applied to the top edge.
    pub top: Px,
    /// Padding applied to the right edge.
    pub right: Px,
    /// Padding applied to the bottom edge.
    pub bottom: Px,
    /// Padding applied to the left edge.
    pub left: Px,
}

impl PaddingRect {
    /// A zero padding rectangle that leaves the sampling region unchanged.
    pub const ZERO: Self = Self {
        top: Px::ZERO,
        right: Px::ZERO,
        bottom: Px::ZERO,
        left: Px::ZERO,
    };

    /// Creates a uniform padding rectangle with the same padding on all sides.
    #[must_use]
    pub const fn uniform(padding: Px) -> Self {
        Self {
            top: padding,
            right: padding,
            bottom: padding,
            left: padding,
        }
    }
}

impl SampleRegion {
    /// A zero-padding local barrier requirement for commands that only sample
    /// within their bounds.
    pub const ZERO_PADDING_LOCAL: Self = Self::PaddedLocal(PaddingRect::ZERO);

    /// Creates a `PaddedLocal` barrier requirement with uniform sampling
    /// padding on all sides.
    #[must_use]
    pub const fn uniform_padding_local(padding: Px) -> Self {
        Self::PaddedLocal(PaddingRect::uniform(padding))
    }
}

/// An effect applied to the composited pixels of an isolated drawing layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AlphaMask {
    /// Composites an isolated target through its draw geometry.
    #[doc(hidden)]
    Transformed,
    /// Draws the layer as it is. What [`keep_scene`](crate::render::RenderFragment::keep_scene) keeps in it
    /// is this layer alone, clear where it is. It costs nothing while nothing reads that.
    Kept,
    /// Applies the same opacity throughout the layer.
    Uniform(f32),
    /// Fades in to the first stop and out from the second stop.
    Vertical([f32; 2]),
    /// Goes between opacities down the layer: each pair is a place, as a share of the
    /// height from the top, and the opacity there. Places ascend.
    VerticalRamp([[f32; 2]; 6]),
    /// Convolves the isolated layer with a Gaussian using transparent edges.
    Blur {
        /// Gaussian standard deviation in physical pixels.
        sigma_px: f32,
    },
}

/// Unified command enum that can represent either a draw or compute operation.
pub enum Command {
    /// A graphics rendering command processed by draw pipelines.
    Draw(Box<dyn DrawCommand>),
    /// A GPU computation command processed by compute pipelines.
    Compute(Box<dyn ComputeCommand>),
    /// An embedded native view at this point in scene paint order.
    #[doc(hidden)]
    PlatformView(u64),
    /// A command to push a clipping rectangle onto the stack.
    ClipPush(PxRect),
    /// Pushes a shape clip for this subtree.
    ShapeClipPush(crate::render::ClipRegion),
    /// A command to pop the most recent clipping rectangle from the stack.
    ClipPop,
    /// Begins an isolated transparent layer.
    #[doc(hidden)]
    AlphaMaskPush(AlphaMask),
    /// Composites the most recently opened masked layer.
    #[doc(hidden)]
    AlphaMaskPop,
    /// Keeps the scene as drawn so far, for compute commands that read it from there
    /// whatever is drawn over it in the meantime.
    #[doc(hidden)]
    KeepScene,
}

impl Command {
    /// Downcasts a draw command when the caller knows its concrete type.
    pub fn downcast_draw_ref<T: DrawCommand + 'static>(&self) -> Option<&T> {
        match self {
            Self::Draw(command) => command.as_ref().downcast_ref::<T>(),
            _ => None,
        }
    }

    /// Returns the barrier requirement for this command.
    #[must_use]
    pub fn barrier(&self) -> Option<SampleRegion> {
        match self {
            Self::Draw(command) => command.sample_region(),
            // Currently, compute can only be used for after effects,
            Self::Compute(command) => Some(command.barrier()),
            Self::ClipPush(_)
            | Self::ShapeClipPush(_)
            | Self::ClipPop
            | Self::PlatformView(_)
            | Self::AlphaMaskPush(_)
            | Self::AlphaMaskPop
            | Self::KeepScene => None,
        }
    }
}

impl Clone for Command {
    fn clone(&self) -> Self {
        match self {
            Self::Draw(cmd) => Self::Draw(cmd.clone()),
            Self::Compute(cmd) => Self::Compute(cmd.clone()),
            Self::PlatformView(id) => Self::PlatformView(*id),
            Self::ClipPush(rect) => Self::ClipPush(*rect),
            Self::ShapeClipPush(region) => Self::ShapeClipPush(*region),
            Self::ClipPop => Self::ClipPop,
            Self::AlphaMaskPush(stops) => Self::AlphaMaskPush(*stops),
            Self::AlphaMaskPop => Self::AlphaMaskPop,
            Self::KeepScene => Self::KeepScene,
        }
    }
}

/// Automatic conversion from boxed draw commands to unified commands.
impl From<Box<dyn DrawCommand>> for Command {
    fn from(val: Box<dyn DrawCommand>) -> Self {
        Self::Draw(val)
    }
}

/// Automatic conversion from boxed compute commands to unified commands.
impl From<Box<dyn ComputeCommand>> for Command {
    fn from(val: Box<dyn ComputeCommand>) -> Self {
        Self::Compute(val)
    }
}
