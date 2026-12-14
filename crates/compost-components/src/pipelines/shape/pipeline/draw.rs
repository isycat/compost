use compost_ui::{
    render::{DrawCommand, DrawContext},
    wgpu,
};
use glam::Vec4;

use super::{
    super::command::{ShapeCommand, rect_to_uniforms},
    ShapeInstance, ShapePipeline,
};

const INSTANCES_PER_BUFFER: usize = 256;

#[derive(Default)]
pub(super) struct BatchResources {
    buffers: Vec<BatchBuffer>,
    current: usize,
}

struct BatchBuffer {
    buffer: compost_ui::render::TrackedBuffer,
    capacity: usize,
    instances: Vec<ShapeInstance>,
}

impl BatchResources {
    pub(super) fn begin_frame(&mut self) {
        self.current = 0;
        for buffer in &mut self.buffers {
            buffer.instances.clear();
        }
    }

    fn append_instances(
        &mut self,
        device: &compost_ui::render::GraphicsDevice,
        instances: impl ExactSizeIterator<Item = ShapeInstance>,
    ) -> wgpu::BufferSlice<'_> {
        let instance_count = instances.len();
        let stride = size_of::<ShapeInstance>() as u64;
        if self.buffers.get(self.current).is_some_and(|buffer| {
            !buffer.instances.is_empty()
                && buffer.instances.len().saturating_add(instance_count) > buffer.capacity
        }) {
            self.current += 1;
        }
        let index = self.current;
        if self
            .buffers
            .get(index)
            .is_none_or(|buffer| buffer.capacity < instance_count)
        {
            let maximum_instances =
                (device.device_limits().max_buffer_size / stride).min(u64::from(u32::MAX)) as usize;
            let capacity = instance_count
                .max(INSTANCES_PER_BUFFER)
                .checked_next_power_of_two()
                .unwrap_or(maximum_instances)
                .min(maximum_instances);
            assert!(
                capacity >= instance_count,
                "Shape instance batch exceeds the vertex buffer limit"
            );
            let buffer = device.create_buffer(
                "shape_batches",
                &wgpu::BufferDescriptor {
                    label: Some("Shape Instances"),
                    size: capacity as u64 * stride,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            let buffer = BatchBuffer {
                buffer,
                capacity,
                instances: Vec::with_capacity(capacity),
            };
            if index == self.buffers.len() {
                self.buffers.push(buffer);
            } else {
                self.buffers[index] = buffer;
            }
        }
        let buffer = &mut self.buffers[index];
        let first = buffer.instances.len() as u64;
        buffer.instances.extend(instances);
        buffer
            .buffer
            .slice(first * stride..buffer.instances.len() as u64 * stride)
    }

    pub(super) fn finish_frame(&self, queue: &compost_ui::render::GraphicsDevice) {
        // Uploads must precede submission while retaining each recorded draw's
        // range.
        for buffer in self
            .buffers
            .iter()
            .take(self.current + 1)
            .filter(|buffer| !buffer.instances.is_empty())
        {
            queue.write_buffer(&buffer.buffer, 0, bytemuck::cast_slice(&buffer.instances));
        }
    }
}

impl ShapePipeline {
    pub(super) fn draw_batch(&mut self, context: &mut DrawContext<ShapeCommand>) {
        let target_size = context.target_size;
        let scene = Vec4::new(
            context.scene_rect.x.to_f32(),
            context.scene_rect.y.to_f32(),
            u32::from(context.scene_sample_space == compost_ui::render::SceneBlendSpace::Srgb)
                as f32,
            0.0,
        );
        let sampled = self.sampled_shadow.as_ref().filter(|_| {
            context
                .commands
                .iter()
                .all(|(command, _)| command.sample_region().is_some())
        });
        let instances = self.batches.append_instances(
            context.graphics,
            context.commands.iter().map(|(command, geometry)| {
                let mut uniforms =
                    rect_to_uniforms(command, geometry.local_size, geometry.window_origin());
                let origin = geometry.window_origin();
                let scale = geometry.local_to_window.scale();
                let [width, height] = match command {
                    ShapeCommand::Shadow {
                        falloff: Some(falloff),
                        ..
                    } => falloff.projected_size.map_or_else(
                        || geometry.window_size(),
                        |size| size.map(|value| value * scale),
                    ),
                    _ => geometry.window_size(),
                };
                uniforms.position = Vec4::new(origin.x, origin.y, width, height);
                uniforms.corner_radii *= scale;
                uniforms.border_width *= scale;
                if matches!(command, ShapeCommand::FractionalRoundRect { .. }) {
                    uniforms.ripple_params *= scale;
                }
                if matches!(
                    command,
                    ShapeCommand::Shadow {
                        cutout: Some(_),
                        ..
                    }
                ) {
                    uniforms.ripple_params *= scale;
                    uniforms.ripple_color *= scale;
                }
                uniforms.screen_size =
                    [target_size.width.to_f32(), target_size.height.to_f32()].into();
                uniforms.scene = scene;
                if let Some(clip) = context.circular_clip {
                    uniforms.render_mode = match command {
                        ShapeCommand::Rect { .. } => 8.0,
                        ShapeCommand::VerticalGradient { .. } => 10.0,
                        ShapeCommand::OutlinedRect { .. } => 11.0,
                        _ => unreachable!("command does not support circular clipping"),
                    };
                    uniforms.scene = clip.inner_rect.into();
                    uniforms.ripple_params.w = clip.radius;
                }
                uniforms.vertex_data()
            }),
        );

        let render_pass = &mut context.render_pass;
        if let Some((pipeline, layout)) = sampled {
            let scene = context
                .graphics
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Shape Scene Bind Group"),
                    layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(context.scene_texture_view),
                    }],
                });
            render_pass.set_pipeline(pipeline);
            render_pass.set_bind_group(0, &scene, &[]);
        } else {
            render_pass.set_pipeline(&self.pipeline);
        }
        render_pass.set_vertex_buffer(0, self.quad_vertex_buffer.slice(..));
        render_pass.set_vertex_buffer(1, instances);
        render_pass.set_index_buffer(self.quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        render_pass.draw_indexed(0..6, 0, 0..context.commands.len() as u32);
    }
}
