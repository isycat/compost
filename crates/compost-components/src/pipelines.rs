//! Render and compute pipelines backing the basic components.
//!
//! ## Usage
//!
//! Register pipelines during renderer initialization before rendering
//! components.

pub(crate) mod blur;
pub(crate) mod checkmark;
pub(crate) mod contrast;
pub mod cpu;
pub(crate) mod divider;
pub(crate) mod fluid_glass;
pub(crate) mod image;
pub(crate) mod image_vector;
pub(crate) mod linear_wave;
pub(crate) mod loading_shape;
pub(crate) mod path_mask;
pub(crate) mod path_stroke;
pub(crate) mod progress_arc;
pub(crate) mod shape;
pub(crate) mod simple_rect;
pub(crate) mod text;

mod compute;
mod draw;
mod instanced;

/// Register all draw and compute pipelines required by this crate.
pub fn register_pipelines(context: &mut compost_ui::render::PipelineContext<'_>) {
    // Independent renderer instances can reuse backend device identifiers.
    SharedQuad::clear();
    draw::register(context);
    compute::register(context);
}

use std::{cell::RefCell, sync::Arc};

use compost_ui::wgpu::{self, util::DeviceExt};

fn scene_shader(
    device: &wgpu::Device,
    mut descriptor: wgpu::ShaderModuleDescriptor<'_>,
) -> wgpu::ShaderModule {
    if let wgpu::ShaderSource::Wgsl(source) = &descriptor.source {
        descriptor.source = wgpu::ShaderSource::Wgsl(
            format!("{}\n{}", include_str!("pipelines/scene_blend.wgsl"), source).into(),
        );
    }
    device.create_shader_module(descriptor)
}

fn scene_shader_constants(space: compost_ui::render::SceneBlendSpace) -> [(&'static str, f64); 1] {
    [(
        "compost_srgb_blend",
        if space == compost_ui::render::SceneBlendSpace::Srgb {
            1.0
        } else {
            0.0
        },
    )]
}

fn scene_blend_state(space: compost_ui::render::SceneBlendSpace) -> wgpu::BlendState {
    match space {
        compost_ui::render::SceneBlendSpace::Linear => wgpu::BlendState::ALPHA_BLENDING,
        compost_ui::render::SceneBlendSpace::Srgb => wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
    }
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct UnitQuadVertex {
    position: [f32; 2],
}

#[derive(Clone)]
pub(crate) struct SharedQuad {
    vertex: Arc<wgpu::Buffer>,
    index: Arc<wgpu::Buffer>,
}

struct SharedQuadSlot {
    device: wgpu::Device,
    quad: SharedQuad,
}

#[derive(Default)]
struct SharedQuadCache(RefCell<Option<SharedQuadSlot>>);

impl SharedQuad {
    fn clear() {
        let cache = compost_ui::runtime_resource::<SharedQuadCache>();
        let removed = cache.0.replace(None);
        drop(removed);
    }

    pub(crate) fn get(device: &wgpu::Device) -> Self {
        let cache = compost_ui::runtime_resource::<SharedQuadCache>();
        let mut slot = cache.0.borrow_mut();
        if let Some(slot) = slot.as_ref()
            && slot.device == *device
        {
            return slot.quad.clone();
        }
        let quad = Self::create(device);
        let removed = slot.replace(SharedQuadSlot {
            device: device.clone(),
            quad: quad.clone(),
        });
        drop(slot);
        drop(removed);
        quad
    }

    fn create(device: &wgpu::Device) -> Self {
        let vertices = [
            UnitQuadVertex {
                position: [0.0, 0.0],
            },
            UnitQuadVertex {
                position: [1.0, 0.0],
            },
            UnitQuadVertex {
                position: [1.0, 1.0],
            },
            UnitQuadVertex {
                position: [0.0, 1.0],
            },
        ];
        let vertex = Arc::new(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Shared Unit Quad Vertex Buffer"),
                contents: bytemuck::cast_slice(&vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
        );

        let indices: [u16; 6] = [0, 2, 1, 0, 3, 2];
        let index = Arc::new(
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Shared Unit Quad Index Buffer"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
        );

        Self { vertex, index }
    }

    pub(crate) fn vertex(&self) -> &Arc<wgpu::Buffer> {
        &self.vertex
    }

    pub(crate) fn index(&self) -> &Arc<wgpu::Buffer> {
        &self.index
    }
}
