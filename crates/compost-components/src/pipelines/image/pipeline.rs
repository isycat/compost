use std::{
    borrow::Cow,
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, OnceLock, Weak},
};

use compost_ui::{
    PxPosition, PxSize,
    render::{DrawContext, DrawablePipeline, FrameContext},
    wgpu,
};
use encase::{ShaderSize, ShaderType, UniformBuffer};
use glam::{Vec2, Vec4};

use crate::{image::FilterQuality, image_vector::TintMode, pipelines::SharedQuad};

use super::command::{ImageCommand, ImageData};

#[derive(PartialEq, ShaderType)]
struct ImageUniforms {
    rect: Vec4,
    opacity: f32,
    mip_level: f32,
    tint_mode: u32,
    tint: Vec4,
    rotated_axes: Vec2,
    clip_radius: f32,
    clip_inner: Vec4,
}

// The public pixel buffer stores encoded, linear-premultiplied components.
// The sampler interpolates premultiplied components in the image's sRGB space.
fn sampling_pixels(bytes: &[u8]) -> Cow<'_, [u8]> {
    if bytes.chunks_exact(4).all(|p| p[3] == 255 || p[3] == 0) {
        return Cow::Borrowed(bytes);
    }
    static TABLE: OnceLock<Vec<u8>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        (0..65536)
            .map(|key| {
                let alpha = (key >> 8) as f32 / 255.0;
                if alpha == 0.0 {
                    return 0;
                }
                let encoded = (key & 255) as f32 / 255.0;
                let linear = if encoded <= 0.04045 {
                    encoded / 12.92
                } else {
                    ((encoded + 0.055) / 1.055).powf(2.4)
                };
                let straight = (linear / alpha).min(1.0);
                let srgb = if straight <= 0.0031308 {
                    straight * 12.92
                } else {
                    1.055 * straight.powf(1.0 / 2.4) - 0.055
                };
                (srgb * alpha * 255.0).round() as u8
            })
            .collect()
    });
    let mut result = bytes.to_vec();
    for pixel in result.chunks_exact_mut(4) {
        let alpha = usize::from(pixel[3]) << 8;
        for channel in &mut pixel[..3] {
            *channel = table[alpha + usize::from(*channel)];
        }
    }
    Cow::Owned(result)
}

struct ImageResources {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    uploads: RefCell<UploadProgress>,
}

#[derive(Default)]
struct UploadProgress {
    next_level: u32,
    next_row: u32,
    previous_mip: Option<Vec<u8>>,
    next_mip: Vec<u8>,
}

fn mip_level_count(width: u32, height: u32, quality: FilterQuality) -> u32 {
    match quality {
        FilterQuality::Low => 1,
        FilterQuality::Medium => width.max(height).max(1).ilog2() + 1,
    }
}

fn nearest_mip_level(
    source_width: u32,
    source_height: u32,
    width: f32,
    height: f32,
    quality: FilterQuality,
) -> u32 {
    if quality == FilterQuality::Low || width <= 0.0 || height <= 0.0 {
        return 0;
    }
    let reduction = (source_width as f32 / width).max(source_height as f32 / height);
    let nearest = reduction.max(1.0).log2().round() as u32;
    nearest.min(mip_level_count(source_width, source_height, quality) - 1)
}

fn downsample_rows(
    source: &[u8],
    width: u32,
    height: u32,
    first_source_row: u32,
    start: u32,
    end: u32,
) -> Vec<u8> {
    let dest_width = (width / 2).max(1);
    let dest_height = (height / 2).max(1);
    let mut pixels = Vec::with_capacity((dest_width * (end - start) * 4) as usize);
    let area = u64::from(width) * u64::from(height);
    for y in start..end {
        let y_start = y * height;
        let y_end = (y + 1) * height;
        for x in 0..dest_width {
            let x_start = x * width;
            let x_end = (x + 1) * width;
            let mut channels = [0u64; 4];
            for sy in y_start / dest_height..y_end.div_ceil(dest_height) {
                let dy = y_end.min((sy + 1) * dest_height) - y_start.max(sy * dest_height);
                for sx in x_start / dest_width..x_end.div_ceil(dest_width) {
                    let dx = x_end.min((sx + 1) * dest_width) - x_start.max(sx * dest_width);
                    let weight = u64::from(dx) * u64::from(dy);
                    let offset = (((sy - first_source_row) * width + sx) * 4) as usize;
                    for (total, &pixel) in channels.iter_mut().zip(&source[offset..offset + 4]) {
                        *total += u64::from(pixel) * weight;
                    }
                }
            }
            pixels.extend(channels.map(|channel| ((channel + area / 2) / area) as u8));
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::{FilterQuality, ImageData, downsample_rows, nearest_mip_level, sampling_pixels};

    #[test]
    fn webp_samples_keep_the_decoded_premultiplied_color_channels() {
        let encoded = [
            82, 73, 70, 70, 62, 0, 0, 0, 87, 69, 66, 80, 86, 80, 56, 76, 49, 0, 0, 0, 47, 3, 0, 0,
            16, 31, 32, 36, 32, 254, 191, 176, 71, 214, 28, 19, 10, 160, 49, 133, 126, 28, 233, 36,
            16, 32, 38, 108, 171, 114, 162, 68, 72, 64, 100, 143, 36, 255, 95, 9, 224, 189, 86, 11,
            212, 38, 162, 255, 1, 0,
        ];
        let decoded = crate::image::decode_raster(&encoded).unwrap();
        assert_eq!((decoded.width, decoded.height), (4, 1));
        assert_eq!(
            sampling_pixels(&decoded.data).as_ref(),
            [
                62, 36, 60, 117, 10, 29, 58, 61, 93, 12, 34, 126, 16, 160, 20, 255
            ]
        );
    }

    #[test]
    fn medium_selects_the_nearest_level_from_the_largest_physical_reduction() {
        assert_eq!(
            nearest_mip_level(128, 64, 128.0, 64.0, FilterQuality::Medium),
            0
        );
        assert_eq!(
            nearest_mip_level(128, 64, 80.0, 64.0, FilterQuality::Medium),
            1
        );
        assert_eq!(
            nearest_mip_level(128, 64, 80.0, 15.0, FilterQuality::Medium),
            2
        );
        assert_eq!(
            nearest_mip_level(128, 64, 0.125, 1.0, FilterQuality::Medium),
            7
        );
        assert_eq!(nearest_mip_level(128, 64, 4.0, 4.0, FilterQuality::Low), 0);
    }

    #[test]
    fn mip_reduction_preserves_premultiplied_color_at_a_transparent_edge() {
        let data = ImageData::from_rgba(
            vec![255, 0, 0, 255, 0, 255, 0, 0, 255, 0, 0, 128, 0, 0, 255, 0],
            2,
            2,
        );
        let mip = downsample_rows(&sampling_pixels(&data.data), 2, 2, 0, 0, 1);
        assert_eq!(mip, [96, 0, 0, 96]);
    }

    #[test]
    fn mip_reduction_includes_odd_edges_and_fractionally_weights_shared_texels() {
        let source = [0, 0, 100, 0, 200]
            .map(|gray| [gray, gray, gray, 255])
            .concat();
        let mip = downsample_rows(&source, 5, 1, 0, 0, 1);
        assert_eq!(mip, [20, 20, 20, 255, 100, 100, 100, 255]);
    }

    #[test]
    fn a_mip_row_upload_uses_source_rows_in_its_own_footprint() {
        let rows = [0u8, 0, 100, 0, 200]
            .map(|gray| [gray, gray, gray, 255])
            .concat();
        let top = downsample_rows(&rows[..12], 1, 5, 0, 0, 1);
        let bottom = downsample_rows(&rows[8..], 1, 5, 2, 1, 2);
        assert_eq!(top, [20, 20, 20, 255]);
        assert_eq!(bottom, [100, 100, 100, 255]);
    }
}

impl ImageResources {
    fn upload(
        &self,
        graphics: &compost_ui::render::GraphicsDevice,
        data: &ImageData,
        requested: u32,
    ) -> Option<u32> {
        let mut upload = self.uploads.borrow_mut();
        while upload.next_level <= requested {
            let level = upload.next_level;
            let width = (data.width >> level).max(1);
            let height = (data.height >> level).max(1);
            let row_bytes = width * 4;
            let start = upload.next_row;
            let rows = (graphics.upload_budget() / u64::from(row_bytes))
                .min(u64::from(height - start)) as u32;
            if rows == 0 {
                break;
            }
            let end = start + rows;
            let pixels = if level == 0 {
                let range = (start * row_bytes) as usize..(end * row_bytes) as usize;
                sampling_pixels(&data.data[range])
            } else {
                let source_width = (data.width >> (level - 1)).max(1);
                let source_height = (data.height >> (level - 1)).max(1);
                let first = start * source_height / height;
                let last = (end * source_height).div_ceil(height);
                let stride = source_width * 4;
                let source_range = (first * stride) as usize..(last * stride) as usize;
                let source = match &upload.previous_mip {
                    Some(previous) => Cow::Borrowed(&previous[source_range]),
                    None => sampling_pixels(&data.data[source_range]),
                };
                let pixels =
                    downsample_rows(&source, source_width, source_height, first, start, end);
                upload.next_mip.extend_from_slice(&pixels);
                Cow::Owned(pixels)
            };
            graphics.write_texture(
                "image_textures",
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: level,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: start,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height: rows,
                    depth_or_array_layers: 1,
                },
            );
            if end == height {
                upload.next_level += 1;
                upload.next_row = 0;
                if level != 0 {
                    let complete = std::mem::take(&mut upload.next_mip);
                    upload.previous_mip =
                        (upload.next_level < self.texture.mip_level_count()).then_some(complete);
                }
            } else {
                upload.next_row = end;
                break;
            }
        }
        if upload.next_level <= requested {
            graphics.defer_upload();
        }
        upload
            .next_level
            .checked_sub(1)
            .map(|available| available.min(requested))
    }
}

struct CachedImage {
    pixels: Weak<Vec<u8>>,
    content_hash: u64,
    resources: Rc<ImageResources>,
}

/// Pipeline for rendering images in UI components.
pub struct ImagePipeline {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    bind_group_layout: wgpu::BindGroupLayout,
    uniform_layout: wgpu::BindGroupLayout,
    quad_vertex_buffer: Arc<wgpu::Buffer>,
    quad_index_buffer: Arc<wgpu::Buffer>,
    resources: HashMap<(usize, u32, u32, FilterQuality), CachedImage>,
}

impl ImagePipeline {
    /// Create a new ImagePipeline.
    pub fn new(
        device: &compost_ui::render::GraphicsDevice,
        config: &wgpu::SurfaceConfiguration,
        pipeline_cache: Option<&wgpu::PipelineCache>,
        sample_count: u32,
    ) -> Self {
        Self::with_fragment(device, config, pipeline_cache, sample_count, "fs_main")
    }
    pub(crate) fn distance_fields(
        device: &compost_ui::render::GraphicsDevice,
        config: &wgpu::SurfaceConfiguration,
        pipeline_cache: Option<&wgpu::PipelineCache>,
        sample_count: u32,
    ) -> Self {
        Self::with_fragment(
            device,
            config,
            pipeline_cache,
            sample_count,
            "fs_distance_field",
        )
    }
    fn with_fragment(
        device: &compost_ui::render::GraphicsDevice,
        config: &wgpu::SurfaceConfiguration,
        pipeline_cache: Option<&wgpu::PipelineCache>,
        sample_count: u32,
        entry: &str,
    ) -> Self {
        let constants = crate::pipelines::scene_shader_constants(device.scene_blend_space());
        let shader = crate::pipelines::scene_shader(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("Image Shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("image.wgsl").into()),
            },
        );

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
            label: Some("texture_bind_group_layout"),
        });

        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Image Instance Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: Some(ImageUniforms::min_size()),
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Image Pipeline Layout"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Image Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: compost_ui::render::ui_stencil_state(),
            multisample: wgpu::MultisampleState {
                count: sample_count,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: pipeline_cache,
        });

        let shared_quad = SharedQuad::get(device);

        Self {
            pipeline,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Image linear sampler"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Nearest,
                ..Default::default()
            }),
            bind_group_layout,
            uniform_layout,
            quad_vertex_buffer: Arc::clone(shared_quad.vertex()),
            quad_index_buffer: Arc::clone(shared_quad.index()),
            resources: HashMap::new(),
        }
    }

    fn get_or_create_resources(
        &mut self,
        device: &compost_ui::render::GraphicsDevice,
        data: &ImageData,
        quality: FilterQuality,
    ) -> Rc<ImageResources> {
        let identity = (
            Arc::as_ptr(&data.data) as usize,
            data.width,
            data.height,
            quality,
        );
        if let Some(cached) = self.resources.get(&identity) {
            return Rc::clone(&cached.resources);
        }
        let shared = self
            .resources
            .iter()
            .find_map(|(&(_, width, height, filter), cached)| {
                (width == data.width
                    && height == data.height
                    && filter == quality
                    && cached.content_hash == data.content_hash
                    && cached
                        .pixels
                        .upgrade()
                        .is_some_and(|pixels| pixels == data.data))
                .then(|| Rc::clone(&cached.resources))
            });
        let resources = shared.unwrap_or_else(|| {
            Rc::new(Self::create_image_resources(
                device,
                &self.bind_group_layout,
                &self.sampler,
                data,
                quality,
            ))
        });
        self.resources.insert(
            identity,
            CachedImage {
                pixels: Arc::downgrade(&data.data),
                content_hash: data.content_hash,
                resources: Rc::clone(&resources),
            },
        );
        resources
    }

    fn compute_uniforms(
        geometry: compost_ui::render::DrawGeometry,
        target_size: PxSize,
        command: &ImageCommand,
        placement: Option<&crate::canvas::distance_field::GlyphPlacement>,
    ) -> ImageUniforms {
        let p = |v: [f32; 2]| PxPosition::from_f32_xy(v[0], v[1]);
        let (start_pos, x_axis, y_axis) = if let Some(g) = placement {
            (
                geometry.local_to_window.map_point(p(g.origin)),
                geometry.local_to_window.map_vector(p(g.axis_x)),
                geometry.local_to_window.map_vector(p(g.axis_y)),
            )
        } else {
            let start_pos = geometry.window_origin();
            let x_axis = geometry.local_to_window.map_vector(PxPosition::from_f32_xy(
                geometry.local_size.width.to_f32(),
                0.0,
            ));
            let y_axis = geometry.local_to_window.map_vector(PxPosition::from_f32_xy(
                0.0,
                geometry.local_size.height.to_f32(),
            ));
            (start_pos, x_axis, y_axis)
        };
        let target_width = target_size.width.to_f32();
        let target_height = target_size.height.to_f32();
        let rect = [
            (start_pos.x / target_width) * 2.0 - 1.0 + (x_axis.x + y_axis.x) / target_width,
            (start_pos.y / target_height) * -2.0 + 1.0 - (x_axis.y + y_axis.y) / target_height,
            x_axis.x / target_width,
            y_axis.y / target_height,
        ]
        .into();

        let (tint_mode, tint) = match command.tint {
            None => (0, Vec4::ONE),
            Some((color, mode)) => (
                match mode {
                    TintMode::Solid => 1,
                    TintMode::Multiply => 2,
                },
                Vec4::new(color.r, color.g, color.b, color.a),
            ),
        };
        ImageUniforms {
            rect,
            opacity: command.opacity,
            mip_level: 0.0,
            tint_mode,
            tint,
            rotated_axes: Vec2::new(-y_axis.x / target_width, -x_axis.y / target_height),
            clip_radius: 0.0,
            clip_inner: Vec4::ZERO,
        }
    }

    fn create_image_resources(
        device: &compost_ui::render::GraphicsDevice,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        data: &ImageData,
        quality: FilterQuality,
    ) -> ImageResources {
        let texture_size = wgpu::Extent3d {
            width: data.width,
            height: data.height,
            depth_or_array_layers: 1,
        };
        let diffuse_texture = device.create_texture(
            "image_textures",
            &wgpu::TextureDescriptor {
                size: texture_size,
                mip_level_count: mip_level_count(data.width, data.height, quality),
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                label: Some("diffuse_texture"),
                view_formats: &[],
            },
        );

        let diffuse_texture_view =
            diffuse_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let diffuse_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&diffuse_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
            label: Some("diffuse_bind_group"),
        });

        ImageResources {
            texture: diffuse_texture,
            bind_group: diffuse_bind_group,
            uploads: RefCell::new(UploadProgress::default()),
        }
    }
}

trait TexturedQuad: compost_ui::render::DrawCommand {
    fn image(&self) -> &ImageCommand;
    fn placement(&self) -> Option<&crate::canvas::distance_field::GlyphPlacement> {
        None
    }
}
impl TexturedQuad for ImageCommand {
    fn image(&self) -> &ImageCommand {
        self
    }
}
impl TexturedQuad for crate::canvas::distance_field::DistanceGlyph {
    fn image(&self) -> &ImageCommand {
        &self.image
    }
    fn placement(&self) -> Option<&crate::canvas::distance_field::GlyphPlacement> {
        Some(&self.placement)
    }
}
impl<C: TexturedQuad> DrawablePipeline<C> for ImagePipeline {
    fn end_frame(&mut self, _context: &FrameContext<'_>) {
        self.resources
            .retain(|_, resource| resource.pixels.strong_count() > 0);
    }

    fn draw(&mut self, context: &mut DrawContext<C>) {
        context.render_pass.set_pipeline(&self.pipeline);
        context
            .render_pass
            .set_vertex_buffer(0, self.quad_vertex_buffer.slice(..));
        context
            .render_pass
            .set_index_buffer(self.quad_index_buffer.slice(..), wgpu::IndexFormat::Uint16);

        for (quad, geometry) in context.commands.iter() {
            let placement = quad.placement();
            let command = quad.image();
            let quality = command.filter_quality;
            let [width, height] = geometry.window_size();
            let requested = nearest_mip_level(
                command.data.width,
                command.data.height,
                width,
                height,
                quality,
            );
            let resource = self.get_or_create_resources(context.graphics, &command.data, quality);
            let Some(mip_level) = resource.upload(context.graphics, &command.data, requested)
            else {
                continue;
            };
            let mut uniforms =
                Self::compute_uniforms(*geometry, context.target_size, command, placement);
            if let Some(clip) = context.circular_clip {
                uniforms.clip_radius = clip.radius;
                uniforms.clip_inner = clip.inner_rect.into();
            }
            uniforms.mip_level = placement.map_or(mip_level as f32, |g| {
                if context.graphics.scene_blend_space() == compost_ui::render::SceneBlendSpace::Srgb
                {
                    g.adjustment[0]
                } else {
                    g.adjustment[1]
                }
            });
            let mut bytes = [0u8; ImageUniforms::SHADER_SIZE.get() as usize];
            UniformBuffer::new(&mut bytes[..])
                .write(&uniforms)
                .expect("buffer write failed");
            let range = context
                .graphics
                .frame_buffer(wgpu::BufferUsages::UNIFORM, &bytes);
            let (uniform_binding, offset) = range.dynamic_binding();
            let uniforms = context
                .graphics
                .cached_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Image Instances"),
                    layout: &self.uniform_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform_binding,
                    }],
                });
            context.render_pass.set_bind_group(0, &uniforms, &[offset]);
            context
                .render_pass
                .set_bind_group(1, &resource.bind_group, &[]);
            context.render_pass.draw_indexed(0..6, 0, 0..1);
        }
    }
}
