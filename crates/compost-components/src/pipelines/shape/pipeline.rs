//! Shape rendering pipeline for UI components.
//!
//! ## Usage
//!
//! Draw rectangles, ellipses, ripples, and shadows for component surfaces.

mod draw;

use std::sync::Arc;

use compost_ui::{
    render::{DrawContext, DrawablePipeline, FrameContext},
    wgpu::{self, include_wgsl},
};
use glam::{Vec2, Vec4};

use crate::pipelines::SharedQuad;

use super::command::ShapeCommand;

/// Uniforms for shape rendering pipeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeUniforms {
    pub corner_radii: Vec4, // x:tl, y:tr, z:br, w:bl
    pub corner_g2: Vec4,    // x:tl, y:tr, z:br, w:bl
    pub primary_color: Vec4,
    pub border_color: Vec4,
    pub render_mode: f32,
    pub ripple_params: Vec4,
    pub ripple_color: Vec4,
    pub border_width: f32,
    pub position: Vec4, // x, y, width, height
    pub screen_size: Vec2,
    pub scene: Vec4,
}

type ShapeInstance = [[f32; 4]; 9];

impl ShapeUniforms {
    fn vertex_data(self) -> ShapeInstance {
        [
            self.corner_radii.to_array(),
            self.corner_g2.to_array(),
            self.primary_color.to_array(),
            self.border_color.to_array(),
            self.ripple_params.to_array(),
            self.ripple_color.to_array(),
            self.position.to_array(),
            self.scene.to_array(),
            [
                self.screen_size.x,
                self.screen_size.y,
                self.render_mode,
                self.border_width,
            ],
        ]
    }
}

/// Pipeline for rendering vector shapes in UI components.
pub struct ShapePipeline {
    pipeline: wgpu::RenderPipeline,
    sampled_shadow: Option<(wgpu::RenderPipeline, wgpu::BindGroupLayout)>,
    quad_vertex_buffer: Arc<wgpu::Buffer>,
    quad_index_buffer: Arc<wgpu::Buffer>,
    batches: draw::BatchResources,
}

impl ShapePipeline {
    /// Creates the shape rendering pipeline for the target format and sample
    /// count.
    pub fn new(
        gpu: &compost_ui::render::GraphicsDevice,
        config: &wgpu::SurfaceConfiguration,
        pipeline_cache: Option<&wgpu::PipelineCache>,
        sample_count: u32,
    ) -> Self {
        let shader = crate::pipelines::scene_shader(gpu, include_wgsl!("shape.wgsl"));
        let constants = crate::pipelines::scene_shader_constants(gpu.scene_blend_space());

        let create_pipeline =
            |entry_point, bind_group_layouts: &[Option<&wgpu::BindGroupLayout>]| {
                let pipeline_layout = gpu.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("Shape Pipeline Layout"),
                    bind_group_layouts,
                    immediate_size: 0,
                });

                gpu.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Shape Pipeline"),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vs_main"),
                        buffers: &[
                            Some(wgpu::VertexBufferLayout {
                                array_stride: size_of::<[f32; 2]>() as u64,
                                step_mode: wgpu::VertexStepMode::Vertex,
                                attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                            }),
                            Some(wgpu::VertexBufferLayout {
                                array_stride: size_of::<ShapeInstance>() as u64,
                                step_mode: wgpu::VertexStepMode::Instance,
                                attributes: &wgpu::vertex_attr_array![
                                    1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
                                    4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
                                    7 => Float32x4, 8 => Float32x4, 9 => Float32x4,
                                ],
                            }),
                        ],
                        compilation_options: Default::default(),
                    },
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: Some(wgpu::Face::Back),
                        unclipped_depth: false,
                        polygon_mode: wgpu::PolygonMode::Fill,
                        conservative: false,
                    },
                    depth_stencil: compost_ui::render::ui_stencil_state(),
                    multisample: wgpu::MultisampleState {
                        count: sample_count,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(entry_point),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: &constants,
                            ..Default::default()
                        },
                        targets: &[Some(wgpu::ColorTargetState {
                            format: config.format,
                            blend: (entry_point == "fs_main")
                                .then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: pipeline_cache,
                })
            };
        let pipeline = create_pipeline("fs_main", &[]);
        let sampled_shadow =
            (gpu.scene_blend_space() == compost_ui::render::SceneBlendSpace::Linear).then(|| {
                let scene_layout = gpu.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    }],
                    label: Some("Shape Scene Layout"),
                });
                let pipeline = create_pipeline("fs_srgb_shadow", &[Some(&scene_layout)]);
                (pipeline, scene_layout)
            });

        let shared_quad = SharedQuad::get(gpu);

        Self {
            pipeline,
            sampled_shadow,
            quad_vertex_buffer: Arc::clone(shared_quad.vertex()),
            quad_index_buffer: Arc::clone(shared_quad.index()),
            batches: draw::BatchResources::default(),
        }
    }
}

impl DrawablePipeline<ShapeCommand> for ShapePipeline {
    fn begin_frame(&mut self, _: &FrameContext<'_>) {
        self.batches.begin_frame();
    }

    fn end_frame(&mut self, context: &FrameContext<'_>) {
        self.batches.finish_frame(context.graphics);
    }

    fn draw(&mut self, context: &mut DrawContext<ShapeCommand>) {
        if context.commands.is_empty() {
            return;
        }
        self.draw_batch(context);
    }
}
