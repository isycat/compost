use bytemuck::{Pod, Zeroable};
use compost_ui::{
    render::{DrawContext, DrawablePipeline},
    wgpu::{self, include_wgsl},
};

use crate::pipelines::instanced::QuadPipeline;

use super::command::CheckmarkCommand;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    position: [f32; 4],
    color: [f32; 4],
    parameters: [f32; 4],
    padding_screen: [f32; 4],
}

/// Pipeline for animated selection strokes.
pub struct CheckmarkPipeline {
    pipeline: wgpu::RenderPipeline,
    staging: Vec<Instance>,
}

impl CheckmarkPipeline {
    /// Creates the selection-stroke pipeline.
    pub fn new(
        device: &compost_ui::render::GraphicsDevice,
        cache: Option<&wgpu::PipelineCache>,
        config: &wgpu::SurfaceConfiguration,
        sample_count: u32,
    ) -> Self {
        let pipeline = QuadPipeline {
            label: "Checkmark Pipeline",
            layout_label: "Checkmark Pipeline Layout",
            format: config.format,
            sample_count,
            cache,
        }
        .create(
            device,
            &[],
            include_wgsl!("checkmark.wgsl"),
            Some(wgpu::Face::Back),
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
            })],
        );
        Self {
            pipeline,
            staging: Vec::new(),
        }
    }
}

impl DrawablePipeline<CheckmarkCommand> for CheckmarkPipeline {
    fn draw(&mut self, context: &mut DrawContext<CheckmarkCommand>) {
        let max_instances = (context.graphics.device_limits().max_buffer_size
            / size_of::<Instance>() as u64)
            .clamp(1, u64::from(u32::MAX)) as usize;
        let target_size = context.target_size;
        for commands in context.commands.chunks(max_instances) {
            self.staging.clear();
            self.staging
                .extend(commands.iter().map(|(command, geometry)| {
                    let position = geometry.window_origin();
                    let [width, height] = geometry.window_size();
                    let scale = geometry.local_to_window.scale();
                    Instance {
                        position: [position.x, position.y, width, height],
                        color: command.color.to_array(),
                        parameters: [
                            command.stroke_width * scale,
                            command.progress,
                            command.indeterminate_fraction,
                            if command.checkbox_geometry { 1.0 } else { 0.0 },
                        ],
                        padding_screen: [
                            command.padding[0] * scale,
                            command.padding[1] * scale,
                            target_size.width.to_f32(),
                            target_size.height.to_f32(),
                        ],
                    }
                }));
            let buffer = context.graphics.frame_buffer(
                wgpu::BufferUsages::VERTEX,
                bytemuck::cast_slice(&self.staging),
            );
            context.render_pass.set_pipeline(&self.pipeline);
            context.render_pass.set_vertex_buffer(0, buffer.slice());
            context.render_pass.draw(0..6, 0..commands.len() as u32);
        }
    }
}
