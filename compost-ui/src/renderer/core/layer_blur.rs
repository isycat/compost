use std::{collections::VecDeque, sync::Arc};

use parking_lot::Mutex;

use crate::{
    FloatRect, Px, PxRect,
    render::{
        DrawCommand, GraphicsDevice, SceneBlendSpace, ScratchFit, ScratchTexture,
        ScratchTextureDescriptor,
    },
    render_graph::DrawGeometry,
    render_pass::DrawCommandWithMetadata,
};

const MAX_SIGMA: f32 = 64.0;
const MAX_TAPS: usize = 193;
const WEIGHT_VECTORS: usize = MAX_TAPS.div_ceil(4);
const CACHE_SIZE: usize = 16;
const OUTPUT_CACHE_BYTES: u64 = 8 * 1024 * 1024;
const OUTPUT_CACHE_COUNT: usize = 8;
const OUTPUT_MAX_IDLE: u64 = 120;

#[derive(Clone, Copy)]
struct Kernel {
    weights: [[f32; 4]; WEIGHT_VECTORS],
    radius: usize,
}

impl Kernel {
    fn new(sigma: f32) -> Self {
        let radius = padding(sigma) as usize;
        let mut weights = [[0.0; 4]; WEIGHT_VECTORS];
        weights[0][0] = 1.0;
        let mut sum = 1.0;
        for i in 1..=radius {
            let ratio = i as f32 / sigma;
            let weight = (-0.5 * ratio * ratio).exp();
            weights[i / 4][i % 4] = weight;
            sum += 2.0 * weight;
        }
        for weight in weights.iter_mut().flatten() {
            *weight /= sum;
        }
        Self { weights, radius }
    }
}

fn padding(sigma: f32) -> i32 {
    (sigma * 3.0).ceil() as i32
}

pub(crate) fn blur_bounds(bounds: FloatRect, sigma: f32) -> FloatRect {
    let extra = padding(sigma) as f32;
    FloatRect {
        x: bounds.x - extra,
        y: bounds.y - extra,
        width: bounds.width + extra * 2.0,
        height: bounds.height + extra * 2.0,
    }
}

pub(crate) fn device_sigma(sigma: f32, scale: f32) -> f32 {
    let sigma = sigma * scale;
    if sigma.is_nan() {
        0.0
    } else {
        sigma.clamp(0.0, MAX_SIGMA)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct BlurSource {
    extent: wgpu::Extent3d,
    format: wgpu::TextureFormat,
    samples: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct BlurRegions {
    pub input: PxRect,
    pub output: PxRect,
}

#[derive(Clone, Copy)]
struct FilterPass {
    offset: [f32; 2],
    scale: f32,
    direction: [i32; 2],
    encode_linear: bool,
    encoded: bool,
}

impl Default for FilterPass {
    fn default() -> Self {
        Self {
            offset: [0.0; 2],
            scale: 1.0,
            direction: [0; 2],
            encode_linear: false,
            encoded: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct OutputKey {
    source: BlurSource,
    blend_space: SceneBlendSpace,
    geometry: DrawGeometry,
    regions: BlurRegions,
    sigma: u32,
}

impl OutputKey {
    fn new(
        graphics: &GraphicsDevice,
        source: &wgpu::TextureView,
        regions: BlurRegions,
        sigma: f32,
        samples: u32,
        candidate: &DrawCommandWithMetadata<'_>,
    ) -> Self {
        Self {
            source: BlurSource {
                extent: source.texture().size(),
                format: source.texture().format(),
                samples,
            },
            blend_space: graphics.scene_blend_space(),
            geometry: candidate.geometry,
            regions,
            sigma: sigma.to_bits(),
        }
    }
}

pub(super) struct FilteredLayer {
    pub texture: ScratchTexture,
    pub offset: [f32; 2],
    pub scale: f32,
}

struct CachedOutput {
    key: OutputKey,
    draw: Box<dyn DrawCommand>,
    output: Arc<FilteredLayer>,
    used: u64,
    bytes: u64,
}

pub(super) struct BlurPipeline {
    inputs: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    weights: Mutex<VecDeque<(u32, Kernel)>>,
    outputs: Mutex<VecDeque<CachedOutput>>,
}

impl BlurPipeline {
    pub(super) fn new(device: &wgpu::Device, encoded_target: bool, sampler: wgpu::Sampler) -> Self {
        let format = if encoded_target {
            wgpu::TextureFormat::Rgba8Unorm
        } else {
            wgpu::TextureFormat::Rgba16Float
        };
        let inputs = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Isolated blur inputs"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float {
                            filterable: encoded_target,
                        },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(if encoded_target {
                        wgpu::SamplerBindingType::Filtering
                    } else {
                        wgpu::SamplerBindingType::NonFiltering
                    }),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Isolated blur pipeline layout"),
            bind_group_layouts: &[Some(&inputs)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/layer_blur.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Gaussian layer blur"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            inputs,
            sampler,
            format,
            pipeline,
            weights: Mutex::default(),
            outputs: Mutex::default(),
        }
    }

    fn kernel(&self, sigma: f32) -> Kernel {
        let key = sigma.to_bits();
        let mut cache = self.weights.lock();
        if let Some(index) = cache.iter().position(|(existing, _)| *existing == key) {
            let entry = cache.remove(index).expect("existing blur kernel");
            cache.push_back(entry);
            return entry.1;
        }
        let kernel = Kernel::new(sigma);
        if cache.len() == CACHE_SIZE {
            cache.pop_front();
        }
        cache.push_back((key, kernel));
        kernel
    }

    pub(super) fn evict_idle(&self, frame: u64) {
        self.outputs
            .lock()
            .retain(|entry| frame.wrapping_sub(entry.used) < OUTPUT_MAX_IDLE);
    }

    pub(super) fn cached_output(
        &self,
        graphics: &GraphicsDevice,
        source: &wgpu::TextureView,
        regions: BlurRegions,
        sigma: f32,
        samples: u32,
        candidate: &DrawCommandWithMetadata<'_>,
        frame: u64,
    ) -> Option<Arc<FilteredLayer>> {
        let key = OutputKey::new(graphics, source, regions, sigma, samples, candidate);
        let mut outputs = self.outputs.lock();
        let index = outputs.iter().position(|entry| {
            entry.key == key && candidate.command.has_identical_pixels(&*entry.draw)
        })?;
        let mut entry = outputs.remove(index).expect("existing blur result");
        entry.used = frame;
        let output = Arc::clone(&entry.output);
        outputs.push_back(entry);
        Some(output)
    }

    pub(super) fn apply_and_cache(
        &self,
        graphics: &GraphicsDevice,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        regions: BlurRegions,
        sigma: f32,
        samples: u32,
        candidate: Option<&DrawCommandWithMetadata<'_>>,
        frame: u64,
    ) -> Arc<FilteredLayer> {
        let Some(candidate) = candidate else {
            return Arc::new(self.apply(graphics, encoder, source, regions, sigma));
        };
        let key = OutputKey::new(graphics, source, regions, sigma, samples, candidate);
        let output = Arc::new(self.apply(graphics, encoder, source, regions, sigma));
        let (width, height) = output.texture.size();
        let texel_bytes = self
            .format
            .block_copy_size(None)
            .expect("uncompressed blur target");
        let bytes = u64::from(width) * u64::from(height) * u64::from(texel_bytes);
        if bytes <= OUTPUT_CACHE_BYTES {
            let mut outputs = self.outputs.lock();
            let mut occupied: u64 = outputs.iter().map(|entry| entry.bytes).sum();
            while occupied + bytes > OUTPUT_CACHE_BYTES || outputs.len() >= OUTPUT_CACHE_COUNT {
                occupied -= outputs.pop_front().expect("bounded blur cache").bytes;
            }
            outputs.push_back(CachedOutput {
                key,
                draw: dyn_clone::clone_box(candidate.command),
                output: Arc::clone(&output),
                used: frame,
                bytes,
            });
        }
        output
    }

    fn apply(
        &self,
        graphics: &GraphicsDevice,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        regions: BlurRegions,
        sigma: f32,
    ) -> FilteredLayer {
        const MAX_FILTER_SIGMA: f32 = 4.0;
        let region = regions.output;
        let mut descriptor = ScratchTextureDescriptor {
            width: region.width.positive(),
            height: region.height.positive(),
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            sample_count: 1,
            fit: ScratchFit::Approx,
        };
        let srgb = graphics.scene_blend_space() == SceneBlendSpace::Srgb;
        let source_bounds = PxRect::new(
            Px::ZERO,
            Px::ZERO,
            Px(source.texture().width() as i32),
            Px(source.texture().height() as i32),
        );
        let input = regions.input.intersection(&source_bounds).unwrap_or(region);
        let size = [input.width.to_f32(), input.height.to_f32()];
        let center = [
            input.x.to_f32() + size[0] * 0.5,
            input.y.to_f32() + size[1] * 0.5,
        ];
        let mut previous_center = center;
        let mut reduced: Option<ScratchTexture> = None;
        let mut scale = 1.0;
        let final_scale = if srgb {
            (MAX_FILTER_SIGMA / sigma).min(1.0)
        } else {
            1.0
        };
        let identity = self.kernel(0.0);
        while scale > final_scale {
            let next = if final_scale / scale < 0.45 {
                scale * 0.5
            } else {
                final_scale
            };
            let content = size.map(|extent| 2 * (extent * next * 0.5).ceil() as u32);
            let pad = if next == final_scale {
                padding(sigma * next) as u32 + 1
            } else {
                0
            };
            let extent = content.map(|n| n + pad * 2);
            let limit = graphics.device_limits().max_texture_dimension_2d;
            if extent.iter().any(|&n| n > limit) {
                break;
            }
            [descriptor.width, descriptor.height] = extent;
            let image = graphics.scratch_texture(descriptor);
            let next_center = [
                descriptor.width as f32 * 0.5,
                descriptor.height as f32 * 0.5,
            ];
            let ratio = scale / next;
            let pass = FilterPass {
                offset: std::array::from_fn(|i| previous_center[i] - next_center[i] * ratio),
                scale: ratio,
                encoded: true,
                ..Default::default()
            };
            self.draw_pass(
                graphics,
                encoder,
                reduced.as_deref().unwrap_or(source),
                &image,
                [pad, pad, content[0], content[1]],
                pass,
                &identity,
            );
            reduced = Some(image);
            previous_center = next_center;
            scale = next;
        }
        let kernel = self.kernel(sigma * scale);
        let horizontal = graphics.scratch_texture(descriptor);
        let vertical = graphics.scratch_texture(descriptor);
        let scissor = [0, 0, descriptor.width, descriptor.height];
        let filtering = FilterPass {
            encoded: srgb,
            ..Default::default()
        };
        self.draw_pass(
            graphics,
            encoder,
            reduced.as_deref().unwrap_or(source),
            &horizontal,
            scissor,
            FilterPass {
                direction: [1, 0],
                offset: if reduced.is_some() {
                    [0.0; 2]
                } else {
                    [region.x.to_f32(), region.y.to_f32()]
                },
                encode_linear: !srgb,
                ..filtering
            },
            &kernel,
        );
        self.draw_pass(
            graphics,
            encoder,
            &horizontal,
            &vertical,
            scissor,
            FilterPass {
                direction: [0, 1],
                ..filtering
            },
            &kernel,
        );
        let origin = [region.x.to_f32(), region.y.to_f32()];
        FilteredLayer {
            texture: vertical,
            offset: std::array::from_fn(|i| previous_center[i] + (origin[i] - center[i]) * scale),
            scale,
        }
    }

    fn draw_pass(
        &self,
        graphics: &GraphicsDevice,
        encoder: &mut wgpu::CommandEncoder,
        input: &wgpu::TextureView,
        output: &wgpu::TextureView,
        scissor: [u32; 4],
        sampling: FilterPass,
        kernel: &Kernel,
    ) {
        let mut parameters = [0; 8 + WEIGHT_VECTORS * 4];
        for (slot, word) in parameters.iter_mut().zip(
            sampling
                .offset
                .map(f32::to_bits)
                .into_iter()
                .chain([sampling.scale.to_bits(), u32::from(sampling.encoded)])
                .chain(sampling.direction.map(|value| value as u32))
                .chain([kernel.radius as u32, u32::from(sampling.encode_linear)])
                .chain(kernel.weights.iter().flatten().map(|value| value.to_bits())),
        ) {
            *slot = word;
        }
        let uniform = graphics.frame_buffer(
            wgpu::BufferUsages::UNIFORM,
            bytemuck::cast_slice(&parameters),
        );
        let (binding, offset) = uniform.dynamic_binding();
        let inputs = graphics.cached_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Gaussian blur inputs"),
            layout: &self.inputs,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(input),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: binding,
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Blur isolated layer"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &inputs, &[offset]);
        pass.set_scissor_rect(scissor[0], scissor[1], scissor[2], scissor[3]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use crate::Px;

    use super::*;

    #[test]
    fn gaussian_kernel_normalizes_an_impulse_and_preserves_known_ratio() {
        let kernel = Kernel::new(1.0);
        assert_eq!(kernel.radius, 3);
        let weights = kernel.weights[0];
        let integral = weights[0] + 2.0 * (weights[1] + weights[2] + weights[3]);
        assert!((integral - 1.0).abs() < 0.000001);
        assert!((weights[1] / weights[0] - 0.60653066).abs() < 0.000001);
    }

    #[test]
    fn zero_radius_has_only_the_center_and_maximum_radius_uses_finite_weights() {
        let identity = Kernel::new(0.0);
        assert_eq!(identity.radius, 0);
        assert_eq!(identity.weights[0], [1.0, 0.0, 0.0, 0.0]);

        assert_eq!(device_sigma(f32::NAN, 1.5), 0.0);
        let max = Kernel::new(device_sigma(250.0, 1.5));
        assert_eq!(max.radius, MAX_TAPS - 1);
        let weights = max.weights.iter().flatten();
        let sum = weights.clone().skip(1).sum::<f32>() * 2.0 + max.weights[0][0];
        assert!((sum - 1.0).abs() < 0.000002);
        assert!(
            weights
                .take(MAX_TAPS)
                .all(|weight| weight.is_finite() && *weight > 0.0)
        );
    }

    #[test]
    fn unbounded_blur_extends_fractional_layer_geometry_by_three_sigmas() {
        let bounds = FloatRect {
            x: 10.25,
            y: 13.5,
            width: 40.0,
            height: 24.0,
        };
        assert_eq!(
            blur_bounds(bounds, 5.1188).outward(),
            PxRect::new(Px(-6), Px(-3), Px(73), Px(57)),
        );
    }
}
