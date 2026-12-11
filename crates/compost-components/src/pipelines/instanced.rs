use std::marker::PhantomData;

use bytemuck::Pod;
use compost_ui::{
    render::{GraphicsDevice, TrackedBuffer},
    wgpu,
};
use encase::{ShaderSize, StorageBuffer, internal::WriteInto};

struct Page {
    buffer: TrackedBuffer,
    bind_group: wgpu::BindGroup,
    capacity: usize,
}

impl Page {
    fn new<T: Pod>(
        device: &GraphicsDevice,
        layout: &wgpu::BindGroupLayout,
        capacity: usize,
        tracked_label: &'static str,
        label: &'static str,
    ) -> Self {
        let buffer = device.create_buffer(
            tracked_label,
            &wgpu::BufferDescriptor {
                label: Some(label),
                size: (capacity * size_of::<T>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self {
            buffer,
            bind_group,
            capacity,
        }
    }
}

pub(super) fn storage_layout(device: &wgpu::Device, label: &str) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

pub(super) const QUAD_VERTICES: &[Option<wgpu::VertexBufferLayout<'_>>] =
    &[Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<[f32; 2]>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x2],
    })];

pub(super) struct QuadPipeline<'a> {
    pub label: &'a str,
    pub layout_label: &'a str,
    pub format: wgpu::TextureFormat,
    pub sample_count: u32,
    pub cache: Option<&'a wgpu::PipelineCache>,
}

impl QuadPipeline<'_> {
    pub(super) fn create(
        self,
        device: &GraphicsDevice,
        bind_group_layouts: &[Option<&wgpu::BindGroupLayout>],
        shader: wgpu::ShaderModuleDescriptor<'_>,
        cull_mode: Option<wgpu::Face>,
        buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    ) -> wgpu::RenderPipeline {
        let shader = super::scene_shader(device, shader);
        let constants = super::scene_shader_constants(device.scene_blend_space());
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.layout_label),
            bind_group_layouts,
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers,
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend: Some(crate::pipelines::scene_blend_state(
                        device.scene_blend_space(),
                    )),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode,
                ..Default::default()
            },
            depth_stencil: compost_ui::render::ui_stencil_state(),
            multisample: wgpu::MultisampleState {
                count: self.sample_count,
                ..Default::default()
            },
            multiview_mask: None,
            cache: self.cache,
        })
    }
}

pub(super) struct DrawBuffers<T> {
    layout: wgpu::BindGroupLayout,
    buffers: Vec<Page>,
    cursor: usize,
    tracked_label: &'static str,
    label: &'static str,
    marker: PhantomData<T>,
}

impl<T: Pod> DrawBuffers<T> {
    pub(super) fn new(
        layout: wgpu::BindGroupLayout,
        tracked_label: &'static str,
        label: &'static str,
    ) -> Self {
        Self {
            layout,
            buffers: Vec::new(),
            cursor: 0,
            tracked_label,
            label,
            marker: PhantomData,
        }
    }

    pub(super) fn begin_frame(&mut self) {
        self.cursor = 0;
    }

    pub(super) fn write(&mut self, device: &GraphicsDevice, instances: &[T]) -> &wgpu::BindGroup {
        let count = instances.len();
        if self
            .buffers
            .get(self.cursor)
            .is_none_or(|buffer| buffer.capacity < count)
        {
            let capacity = count.max(1).next_power_of_two();
            let slot = Page::new::<T>(
                device,
                &self.layout,
                capacity,
                self.tracked_label,
                self.label,
            );
            if self.cursor < self.buffers.len() {
                self.buffers[self.cursor] = slot;
            } else {
                self.buffers.push(slot);
            }
        }
        let slot = &self.buffers[self.cursor];
        // Each draw owns a slot so later uploads cannot change queued draws.
        device.write_buffer(&slot.buffer, 0, bytemuck::cast_slice(instances));
        self.cursor += 1;
        &slot.bind_group
    }
}

pub(super) fn write_storage_instances<T: ShaderSize + WriteInto>(
    staging: &mut Vec<u8>,
    instances: impl ExactSizeIterator<Item = T>,
) {
    let stride = T::SHADER_SIZE.get() as usize;
    let total_bytes = instances.len() * stride;
    staging.clear();
    staging.resize(total_bytes, 0);
    for (index, instance) in instances.enumerate() {
        let offset = index * stride;
        StorageBuffer::new(&mut staging[offset..offset + stride])
            .write(&instance)
            .expect("storage instance serialization failed");
    }
}

#[cfg(test)]
mod tests {
    use encase::{ShaderType, StorageBuffer};
    use glam::{Vec2, Vec4};

    use super::write_storage_instances;

    #[derive(ShaderType, Clone, Copy, Debug, PartialEq)]
    struct SampleInstance {
        position: Vec4,
        color: Vec4,
        screen_size: Vec2,
        flag: f32,
    }

    #[derive(ShaderType)]
    struct SampleInstances {
        #[shader(size(runtime))]
        instances: Vec<SampleInstance>,
    }

    #[test]
    fn write_storage_instances_matches_encase_runtime_array_layout() {
        let items = vec![
            SampleInstance {
                position: Vec4::new(1.0, 2.0, 3.0, 4.0),
                color: Vec4::new(0.1, 0.2, 0.3, 0.4),
                screen_size: Vec2::new(800.0, 600.0),
                flag: 1.0,
            },
            SampleInstance {
                position: Vec4::new(5.0, 6.0, 7.0, 8.0),
                color: Vec4::new(0.5, 0.6, 0.7, 0.8),
                screen_size: Vec2::new(1024.0, 768.0),
                flag: 0.0,
            },
        ];

        let mut expected = StorageBuffer::new(Vec::<u8>::new());
        expected
            .write(&SampleInstances {
                instances: items.clone(),
            })
            .expect("expected serialization failed");

        let mut actual = Vec::new();
        write_storage_instances(&mut actual, items.into_iter());
        assert_eq!(actual, expected.into_inner());
    }
}
