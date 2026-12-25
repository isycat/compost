use crate::{GlyphToRender, Params};
use std::{
    borrow::Cow,
    mem,
    num::NonZeroU64,
    ops::Deref,
    sync::{Arc, Mutex},
};
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutEntry,
    BindingResource, BindingType, BlendState, Buffer, BufferBindingType, ColorTargetState,
    ColorWrites, DepthStencilState, Device, FilterMode, FragmentState, MipmapFilterMode,
    MultisampleState, PipelineCompilationOptions, PipelineLayout, PipelineLayoutDescriptor,
    PrimitiveState, PrimitiveTopology, RenderPipeline, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderModule, ShaderModuleDescriptor, ShaderSource,
    ShaderStages, TextureFormat, TextureSampleType, TextureView, TextureViewDimension,
    VertexFormat, VertexState,
};

/// Maps grayscale glyph coverage to the encoded opacity for a text color.
pub struct TextMaskTable([[u8; 256]; 8]);

impl TextMaskTable {
    /// Returns the opacity lookup table for a foreground color.
    pub fn for_color(&self, color: crate::Color) -> &[u8; 256] {
        &self.0[Self::level(color)]
    }

    pub(crate) fn level(color: crate::Color) -> usize {
        let [r, g, b, _] = color.as_rgba().map(|channel| {
            let level = usize::from(channel) >> 5;
            (level << 5) | (level << 2) | (level >> 1)
        });
        ((54 * r + 183 * g + 19 * b) >> 8) >> 5
    }
}

impl Default for TextMaskTable {
    fn default() -> Self {
        let defaults = (1.8_f32, 0.5_f32);
        #[cfg(windows)]
        let defaults = cosmic_text::system_text_rendering_parameters().unwrap_or(defaults);
        let gamma = (defaults.0.clamp(1.0, 3.0) * 64.0).floor() / 64.0;
        let contrast = (defaults.1.clamp(0.0, 1.0) * 255.0).round() / 255.0;
        let mut table = [[0; 256]; 8];
        for (level, row) in table.iter_mut().enumerate() {
            let intensity = (level << 5) | (level << 2) | (level >> 1);
            let ink = intensity as f32 / 255.0;
            let paper = 1.0 - ink;
            let paper_linear = decoded(paper, gamma);
            let ink_linear = decoded(ink, gamma);
            for (i, entry) in row.iter_mut().enumerate() {
                let coverage = i as f32 / 255.0;
                let boosted = coverage + coverage * (1.0 - coverage) * contrast * paper_linear;
                let linear = paper_linear + boosted * (ink_linear - paper_linear);
                let encoded = encoded(linear.max(0.0), gamma);
                *entry = (255.0 * (encoded - paper) / (ink - paper)).round() as u8;
            }
        }
        Self(table)
    }
}

/// Whether text is blended along the sRGB curve, as desktop text on Linux is, instead of a gamma.
const SRGB: bool = cfg!(target_os = "linux");

fn decoded(value: f32, gamma: f32) -> f32 {
    if !SRGB {
        value.powf(gamma)
    } else if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(value: f32, gamma: f32) -> f32 {
    if !SRGB {
        value.powf(1.0 / gamma)
    } else if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// A cache to share common resources (e.g., pipelines, layouts, shaders)
/// between multiple text renderers.
#[derive(Debug, Clone)]
pub struct Cache(Arc<Inner>);

type InnerCache = Mutex<
    Vec<(
        TextureFormat,
        MultisampleState,
        Option<DepthStencilState>,
        RenderPipeline,
    )>,
>;

#[derive(Debug)]
struct Inner {
    sampler: Sampler,
    text_masks: Buffer,
    shader: ShaderModule,
    vertex_buffers: [Option<wgpu::VertexBufferLayout<'static>>; 1],
    atlas_layout: BindGroupLayout,
    uniforms_layout: BindGroupLayout,
    pipeline_layout: PipelineLayout,
    cache: InnerCache,
}

impl Cache {
    /// Creates a new `Cache` with the given `device`.
    pub fn new(device: &Device) -> Self {
        let text_masks = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("text mask coverage"),
            contents: TextMaskTable::default().0.as_flattened(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("glyphon sampler"),
            min_filter: FilterMode::Nearest,
            mag_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Nearest,
            lod_min_clamp: 0f32,
            lod_max_clamp: 0f32,
            ..Default::default()
        });

        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("glyphon shader"),
            source: ShaderSource::Wgsl(Cow::Borrowed(include_str!("shader.wgsl"))),
        });

        let vertex_buffer_layout = wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<GlyphToRender>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    format: VertexFormat::Sint32x2,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: VertexFormat::Uint32,
                    offset: mem::size_of::<u32>() as u64 * 2,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: VertexFormat::Uint32,
                    offset: mem::size_of::<u32>() as u64 * 3,
                    shader_location: 2,
                },
                wgpu::VertexAttribute {
                    format: VertexFormat::Uint32,
                    offset: mem::size_of::<u32>() as u64 * 4,
                    shader_location: 3,
                },
                wgpu::VertexAttribute {
                    format: VertexFormat::Uint32,
                    offset: mem::size_of::<u32>() as u64 * 5,
                    shader_location: 4,
                },
                wgpu::VertexAttribute {
                    format: VertexFormat::Float32,
                    offset: mem::size_of::<u32>() as u64 * 6,
                    shader_location: 5,
                },
            ],
        };

        let atlas_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        multisampled: false,
                        view_dimension: TextureViewDimension::D2,
                        sample_type: TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        multisampled: false,
                        view_dimension: TextureViewDimension::D2,
                        sample_type: TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 3,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(2048),
                    },
                    count: None,
                },
            ],
            label: Some("glyphon atlas bind group layout"),
        });

        let uniforms_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(mem::size_of::<Params>() as u64),
                },
                count: None,
            }],
            label: Some("glyphon uniforms bind group layout"),
        });

        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&atlas_layout), Some(&uniforms_layout)],
            ..Default::default()
        });

        Self(Arc::new(Inner {
            text_masks,
            sampler,
            shader,
            vertex_buffers: [Some(vertex_buffer_layout)],
            uniforms_layout,
            atlas_layout,
            pipeline_layout,
            cache: Mutex::new(Vec::new()),
        }))
    }

    pub(crate) fn create_atlas_bind_group(
        &self,
        device: &Device,
        color_atlas: &TextureView,
        mask_atlas: &TextureView,
    ) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            layout: &self.0.atlas_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(color_atlas),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(mask_atlas),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&self.0.sampler),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: self.0.text_masks.as_entire_binding(),
                },
            ],
            label: Some("glyphon atlas bind group"),
        })
    }

    pub(crate) fn create_uniforms_bind_group(&self, device: &Device, buffer: &Buffer) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            layout: &self.0.uniforms_layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
            label: Some("glyphon uniforms bind group"),
        })
    }

    pub(crate) fn get_or_create_pipeline(
        &self,
        device: &Device,
        format: TextureFormat,
        multisample: MultisampleState,
        depth_stencil: Option<DepthStencilState>,
    ) -> RenderPipeline {
        let Inner {
            cache,
            pipeline_layout,
            shader,
            vertex_buffers,
            ..
        } = self.0.deref();

        let mut cache = cache.lock().expect("Write pipeline cache");

        cache
            .iter()
            .find(|(fmt, ms, ds, _)| fmt == &format && ms == &multisample && ds == &depth_stencil)
            .map(|(_, _, _, p)| p.clone())
            .unwrap_or_else(|| {
                let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some("glyphon pipeline"),
                    layout: Some(pipeline_layout),
                    vertex: VertexState {
                        module: shader,
                        entry_point: Some("vs_main"),
                        buffers: vertex_buffers,
                        compilation_options: PipelineCompilationOptions::default(),
                    },
                    fragment: Some(FragmentState {
                        module: shader,
                        entry_point: Some("fs_main"),
                        targets: &[Some(ColorTargetState {
                            format,
                            blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            write_mask: ColorWrites::default(),
                        })],
                        compilation_options: PipelineCompilationOptions::default(),
                    }),
                    primitive: PrimitiveState {
                        topology: PrimitiveTopology::TriangleStrip,
                        ..Default::default()
                    },
                    depth_stencil: depth_stencil.clone(),
                    multisample,
                    cache: None,
                    multiview_mask: None,
                });

                cache.push((format, multisample, depth_stencil, pipeline.clone()));

                pipeline
            })
            .clone()
    }
}
