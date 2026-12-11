use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use compost_ui::{
    PxSize,
    render::{DrawContext, DrawablePipeline},
    wgpu::{self, include_wgsl},
};

use crate::pipelines::{
    SharedQuad,
    instanced::{QUAD_VERTICES, QuadPipeline},
};

use super::command::SimpleRectCommand;

#[repr(C)]
#[derive(Pod, Zeroable, Clone, Copy)]
struct RectInstance {
    position: [f32; 4],
    color: [f32; 4],
    screen_size: [f32; 2],
}

/// Render pipeline for drawing batches of simple rectangles.
pub struct SimpleRectPipeline {
    pipeline: wgpu::RenderPipeline,
    quad_vertex_buffer: Arc<wgpu::Buffer>,
    quad_index_buffer: Arc<wgpu::Buffer>,
    staging: Vec<RectInstance>,
}

impl SimpleRectPipeline {
    /// Creates the rectangle pipeline with the provided surface configuration.
    pub fn new(
        gpu: &compost_ui::render::GraphicsDevice,
        config: &wgpu::SurfaceConfiguration,
        pipeline_cache: Option<&wgpu::PipelineCache>,
        sample_count: u32,
    ) -> Self {
        let pipeline = QuadPipeline {
            label: "Simple Rect Pipeline",
            layout_label: "Simple Rect Pipeline Layout",
            format: config.format,
            sample_count,
            cache: pipeline_cache,
        }
        .create(
            gpu,
            &[],
            include_wgsl!("simple_rect.wgsl"),
            Some(wgpu::Face::Back),
            &[QUAD_VERTICES[0].clone(), Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<RectInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x2],
            })],
        );

        let shared_quad = SharedQuad::get(gpu);

        Self {
            pipeline,
            quad_vertex_buffer: Arc::clone(shared_quad.vertex()),
            quad_index_buffer: Arc::clone(shared_quad.index()),
            staging: Vec::new(),
        }
    }
}

fn build_instance(
    command: &SimpleRectCommand,
    geometry: compost_ui::render::DrawGeometry,
    target_size: PxSize,
) -> RectInstance {
    let position = geometry.window_origin();
    let [width, height] = geometry.window_size();
    RectInstance {
        position: [position.x, position.y, width, height],
        color: command.color.to_array(),
        screen_size: [target_size.width.to_f32(), target_size.height.to_f32()],
    }
}

impl DrawablePipeline<SimpleRectCommand> for SimpleRectPipeline {
    fn draw(&mut self, context: &mut DrawContext<SimpleRectCommand>) {
        if context.commands.is_empty() {
            return;
        }
        let target_size = context.target_size;
        self.staging.clear();
        self.staging.extend(
            context
                .commands
                .iter()
                .map(|(command, geometry)| build_instance(command, *geometry, target_size)),
        );

        let buffer = context.graphics.frame_buffer(
            wgpu::BufferUsages::VERTEX,
            bytemuck::cast_slice(&self.staging),
        );

        context.render_pass.set_pipeline(&self.pipeline);
        context.render_pass.set_vertex_buffer(1, buffer.slice());
        context
            .render_pass
            .set_vertex_buffer(0, self.quad_vertex_buffer.slice(..));
        context
            .render_pass
            .set_index_buffer(self.quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        context
            .render_pass
            .draw_indexed(0..6, 0, 0..context.commands.len() as u32);
    }
}
