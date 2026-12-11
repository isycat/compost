//! Fractional divider strokes with analytic pixel coverage.
//!
//! ## Usage
//!
//! Render thin separators consistently across display densities.

use bytemuck::{Pod, Zeroable};
use compost_ui::{
    Color, Px,
    render::{DrawCommand, DrawContext, DrawRegion, DrawablePipeline, PaddingRect},
    wgpu::{self, include_wgsl},
};

use super::instanced::QuadPipeline;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DividerCommand {
    pub color: Color,
    pub stroke: f32,
    pub vertical: bool,
}

impl DrawCommand for DividerCommand {
    fn supports_partial_redraw(&self) -> bool {
        true
    }

    fn draw_region(&self) -> DrawRegion {
        DrawRegion::PaddedLocal(PaddingRect::uniform(Px(1)))
    }

    fn apply_opacity(&mut self, opacity: f32) {
        self.color = self
            .color
            .with_alpha(self.color.a * opacity.clamp(0.0, 1.0));
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    bounds: [f32; 4],
    color: [f32; 4],
    screen: [f32; 4],
}

pub(crate) struct DividerPipeline {
    pipeline: wgpu::RenderPipeline,
    staging: Vec<Instance>,
}

impl DividerPipeline {
    pub(crate) fn new(
        device: &compost_ui::render::GraphicsDevice,
        cache: Option<&wgpu::PipelineCache>,
        config: &wgpu::SurfaceConfiguration,
        sample_count: u32,
    ) -> Self {
        let pipeline = QuadPipeline {
            label: "Divider Pipeline",
            layout_label: "Divider Pipeline Layout",
            format: config.format,
            sample_count,
            cache,
        }
        .create(
            device,
            &[],
            include_wgsl!("divider/divider.wgsl"),
            Some(wgpu::Face::Back),
            &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
            })],
        );
        Self {
            pipeline,
            staging: Vec::new(),
        }
    }
}

impl DrawablePipeline<DividerCommand> for DividerPipeline {
    fn draw(&mut self, context: &mut DrawContext<DividerCommand>) {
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
                        bounds: [
                            position.x,
                            position.y,
                            position.x
                                + if command.vertical {
                                    command.stroke * scale
                                } else {
                                    width
                                },
                            position.y
                                + if command.vertical {
                                    height
                                } else {
                                    command.stroke * scale
                                },
                        ],
                        color: command.color.to_array(),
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
