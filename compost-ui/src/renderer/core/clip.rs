//! Reusable stencil masks for nested UI shape clips.
//!
//! ## Usage
//!
//! Apply rounded or elliptical clipping across scene draw passes.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt as _;

use crate::{
    PxSize,
    clip::{finite_exponent, finite_radius},
    render::{ClipRegion, ClipShape},
    render_pass::{ClipOps, DrawOrClip},
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaskInstance {
    bounds: [f32; 4],
    radii: [f32; 4],
    exponents: [f32; 4],
    viewport: [f32; 2],
    ellipse: u32,
    segments: u32,
}

const MAX_CORNER_SEGMENTS: u16 = 2048;

pub(super) struct ShapeClipper {
    push_pipeline: wgpu::RenderPipeline,
    pop_pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    fan_indices: Option<wgpu::Buffer>,
    capacity: usize,
    instances: Vec<MaskInstance>,
    stack: Vec<Option<u32>>,
    stencil_depth: u32,
}

impl ShapeClipper {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/clip.wgsl"));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Clip mask layout"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        const ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Float32x4,
            2 => Float32x4,
            3 => Float32x2,
            4 => Uint32,
            5 => Uint32
        ];
        let pipeline = |operation| {
            let mut state = crate::render::ui_stencil_state().expect("UI stencil state");
            state.stencil.front.pass_op = operation;
            state.stencil.back.pass_op = operation;
            state.stencil.write_mask = 0xff;
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Clip mask"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<MaskInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &ATTRIBUTES,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::empty(),
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: Some(state),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        let buffer = Self::buffer(device, 1);
        Self {
            push_pipeline: pipeline(wgpu::StencilOperation::IncrementClamp),
            pop_pipeline: pipeline(wgpu::StencilOperation::DecrementClamp),
            buffer,
            fan_indices: None,
            capacity: 1,
            instances: Vec::new(),
            stack: Vec::new(),
            stencil_depth: 0,
        }
    }

    fn buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Clip mask instances"),
            size: (capacity * size_of::<MaskInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        draws: &mut [DrawOrClip<'_>],
    ) {
        self.stack.clear();
        self.stencil_depth = 0;
        self.instances.clear();
        for op in draws {
            if let DrawOrClip::Clip(ClipOps::ShapePush {
                region,
                index,
                viewport,
            }) = op
            {
                *index = self.instances.len() as u32;
                self.instances.push(Self::instance(*region, *viewport));
            }
        }
        if self.instances.len() > self.capacity {
            self.capacity = self.instances.len().next_power_of_two();
            self.buffer = Self::buffer(device, self.capacity);
        }
        if !self.instances.is_empty() {
            self.fan_indices.get_or_insert_with(|| {
                let edges = 4 * (MAX_CORNER_SEGMENTS + 1);
                let indices: Vec<u16> = (1..=edges).flat_map(|edge| [0, edge, edge + 1]).collect();
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Clip mask fan indices"),
                    contents: bytemuck::cast_slice(&indices),
                    usage: wgpu::BufferUsages::INDEX,
                })
            });
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.instances));
        }
    }

    pub(super) fn has_stencil_clip(&self) -> bool {
        self.stencil_depth != 0
    }

    pub(super) fn exchange_stack(&mut self, other: &mut Vec<Option<u32>>) {
        std::mem::swap(&mut self.stack, other);
        self.stencil_depth = self.stack.iter().flatten().count() as u32;
    }

    fn instance(region: ClipRegion, viewport: [f32; 2]) -> MaskInstance {
        let size = region.size;
        let (radii, exponents, ellipse) = match region.shape {
            ClipShape::RoundedRectangle { radii, exponents } => {
                let max = size[0].min(size[1]) * 0.5;
                (
                    radii.map(|radius| finite_radius(radius, max)),
                    exponents.map(finite_exponent),
                    0,
                )
            }
            ClipShape::Ellipse => ([0.0; 4], [2.0; 4], 1),
        };
        let curvature = if ellipse != 0 {
            size[0].max(size[1])
        } else {
            radii
                .into_iter()
                .zip(exponents)
                .map(|(r, e)| r * e)
                .fold(0.0, f32::max)
        };
        // Subdivide in physical pixels so small masks need fewer vertices.
        // Fixed-function triangle coverage samples the same contour on every backend.
        let segments = (curvature * 64.0)
            .sqrt()
            .ceil()
            .clamp(1.0, f32::from(MAX_CORNER_SEGMENTS)) as u32;
        MaskInstance {
            bounds: [region.position.x, region.position.y, size[0], size[1]],
            radii,
            exponents,
            viewport,
            ellipse,
            segments,
        }
    }

    pub(super) fn restore(&self, pass: &mut wgpu::RenderPass<'_>, size: PxSize) {
        let mut depth = 0;
        for index in self.stack.iter().flatten() {
            self.draw_mask(pass, size, *index, depth, true);
            depth += 1;
        }
        pass.set_stencil_reference(depth);
    }

    pub(super) fn push(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        size: PxSize,
        index: Option<u32>,
    ) {
        if let Some(index) = index {
            let depth = self.stencil_depth;
            assert!(
                depth < 255,
                "UI shape clips cannot be nested more than 255 levels"
            );
            self.draw_mask(pass, size, index, depth, true);
            self.stencil_depth += 1;
            pass.set_stencil_reference(self.stencil_depth);
        }
        self.stack.push(index);
    }

    pub(super) fn pop(&mut self, pass: &mut wgpu::RenderPass<'_>, size: PxSize) {
        if let Some(Some(index)) = self.stack.pop() {
            self.draw_mask(pass, size, index, self.stencil_depth, false);
            self.stencil_depth -= 1;
            pass.set_stencil_reference(self.stencil_depth);
        }
    }

    fn draw_mask(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        size: PxSize,
        index: u32,
        depth: u32,
        push: bool,
    ) {
        pass.set_scissor_rect(0, 0, size.width.positive(), size.height.positive());
        pass.set_stencil_reference(depth);
        pass.set_pipeline(if push {
            &self.push_pipeline
        } else {
            &self.pop_pipeline
        });
        let stride = size_of::<MaskInstance>() as u64;
        let offset = u64::from(index) * stride;
        pass.set_vertex_buffer(0, self.buffer.slice(offset..offset + stride));
        let segments = self.instances[index as usize].segments;
        let indices = self
            .fan_indices
            .as_ref()
            .expect("prepared clip mask indices");
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..12 * (segments + 1), 0, 0..1);
    }
}
