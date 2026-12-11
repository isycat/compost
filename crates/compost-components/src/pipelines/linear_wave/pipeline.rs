use compost_ui::{
    render::{DrawContext, DrawablePipeline},
    wgpu,
};

use crate::pipelines::instanced::QuadPipeline;

use super::command::LinearWaveCommand;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    position: [f32; 4],
    color: [f32; 4],
    curve: [f32; 4],
    wave: [f32; 4],
    screen: [f32; 4],
}

pub(crate) struct LinearWavePipeline {
    pipeline: wgpu::RenderPipeline,
    staging: Vec<Instance>,
}

impl LinearWavePipeline {
    pub(crate) fn new(
        device: &compost_ui::render::GraphicsDevice,
        config: &wgpu::SurfaceConfiguration,
        cache: Option<&wgpu::PipelineCache>,
        sample_count: u32,
    ) -> Self {
        let pipeline = QuadPipeline {
            label: "Linear Wave Pipeline",
            layout_label: "Linear Wave Pipeline Layout",
            format: config.format,
            sample_count,
            cache,
        }
        .create(
            device,
            &[],
            wgpu::include_wgsl!("linear_wave.wgsl"),
            None,
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
            })],
        );
        Self {
            pipeline,
            staging: Vec::new(),
        }
    }
}

impl DrawablePipeline<LinearWaveCommand> for LinearWavePipeline {
    fn draw(&mut self, context: &mut DrawContext<'_, '_, '_, LinearWaveCommand>) {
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
                        curve: [
                            command.start * scale,
                            command.end * scale,
                            command.stroke * scale,
                            command.wavelength * scale,
                        ],
                        wave: [
                            command.control_height * scale,
                            command.shift * scale,
                            f32::from(u8::from(command.round)),
                            f32::from(u8::from(command.reverse)),
                        ],
                        screen: [
                            target_size.width.to_f32(),
                            target_size.height.to_f32(),
                            0.0,
                            0.0,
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
