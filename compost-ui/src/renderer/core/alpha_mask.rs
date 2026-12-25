use std::sync::{Arc, OnceLock};

use crate::{
    Px, PxPosition, PxRect, PxSize,
    render::{GraphicsDevice, ScratchFit, ScratchTexture, ScratchTextureDescriptor},
    render_graph::DrawGeometry,
    render_pass::DrawCommandWithMetadata,
};

use super::{FrameTargets, clip::ShapeClipper, layer_blur};

pub(super) struct MaskLayer {
    pub(super) targets: FrameTargets,
    pub(super) viewport_size: PxSize,
    pub(super) written: bool,
    /// The multisampled target holds more than was resolved from it.
    pub(super) unresolved: bool,
    /// What it holds of the layer it stands in, where that is not all.
    region: Option<PxRect>,
    geometry: DrawGeometry,
    mask: crate::render::AlphaMask,
    filtered: Option<Arc<layer_blur::FilteredLayer>>,
    _color: ScratchTexture,
    _multisampled: Option<ScratchTexture>,
    _stencil: Option<ScratchTexture>,
}

impl MaskLayer {
    pub(super) fn new(
        graphics: &GraphicsDevice,
        parent: &FrameTargets,
        parent_viewport_size: PxSize,
        geometry: DrawGeometry,
        mask: crate::render::AlphaMask,
        region: Option<PxRect>,
    ) -> Self {
        let frame = parent.offscreen.texture();
        let transformed = mask == crate::render::AlphaMask::Transformed;
        let region = if transformed {
            let size = geometry.local_size;
            Some(PxRect::from_position_size(
                PxPosition::ZERO,
                PxSize::new(size.width.max(Px(1)), size.height.max(Px(1))),
            ))
        } else {
            region
        };
        let descriptor = ScratchTextureDescriptor {
            width: region.map_or(frame.width(), |region| region.width.positive()),
            height: region.map_or(frame.height(), |region| region.height.positive()),
            format: frame.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            sample_count: 1,
            fit: if transformed || region.is_none() {
                ScratchFit::Exact
            } else {
                ScratchFit::Approx
            },
        };
        let color = graphics.scratch_texture(descriptor);
        let multisampled = parent.msaa_view.as_ref().map(|_| {
            graphics.scratch_texture(ScratchTextureDescriptor {
                sample_count: parent.sample_count,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                ..descriptor
            })
        });
        // Attachments of one pass have the same size.
        let stencil = (color.texture().size() != frame.size()).then(|| {
            graphics.scratch_texture(ScratchTextureDescriptor {
                format: wgpu::TextureFormat::Stencil8,
                sample_count: parent.sample_count,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                ..descriptor
            })
        });
        Self {
            viewport_size: region.map_or(parent_viewport_size, |region| {
                PxSize::new(region.width, region.height)
            }),
            targets: FrameTargets {
                offscreen: (*color).clone(),
                offscreen_copy: None,
                msaa_texture: None,
                msaa_view: multisampled.as_deref().cloned(),
                stencil: stencil.as_deref().unwrap_or(&parent.stencil).clone(),
                sample_count: parent.sample_count,
            },
            written: false,
            unresolved: false,
            region: region.filter(|_| !transformed),
            geometry,
            mask,
            filtered: None,
            _color: color,
            _multisampled: multisampled,
            _stencil: stencil,
        }
    }

    pub(super) fn transformed(&self) -> bool {
        self.mask == crate::render::AlphaMask::Transformed
    }

    /// Whether its content has an origin of its own, so that clips around it say nothing in it.
    pub(super) fn has_own_space(&self) -> bool {
        self.transformed() || self.region.is_some()
    }

    /// Where this layer's own corner is in what it stands in.
    pub(super) fn origin(&self) -> PxPosition {
        if self.transformed() {
            self.geometry.window_origin()
        } else {
            self.region.map_or(PxPosition::ZERO, |region| {
                PxPosition::new(region.x, region.y)
            })
        }
    }

    fn filter_bounds(&self) -> (crate::FloatRect, f32) {
        if self.mask == crate::render::AlphaMask::Kept {
            let [width, height] = [self.viewport_size.width, self.viewport_size.height];
            return (
                crate::FloatRect {
                    x: 0.0,
                    y: 0.0,
                    width: width.to_f32(),
                    height: height.to_f32(),
                },
                0.0,
            );
        }
        let bounds = self.geometry.window_bounds();
        if let crate::render::AlphaMask::Blur { sigma_px } = self.mask {
            let sigma = layer_blur::device_sigma(sigma_px, self.geometry.local_to_window.scale());
            if sigma > 0.0 && bounds.width > 0.0 && bounds.height > 0.0 {
                return (layer_blur::blur_bounds(bounds, sigma), sigma);
            }
        }
        (bounds, 0.0)
    }

    pub(super) fn reuse_blur(
        &mut self,
        graphics: &GraphicsDevice,
        pipeline: &OnceLock<MaskPipeline>,
        draw: &DrawCommandWithMetadata<'_>,
        frame: u64,
    ) -> bool {
        let Some(blur) = pipeline.get().and_then(|pipeline| pipeline.blur.get()) else {
            return false;
        };
        let (bounds, sigma) = self.filter_bounds();
        let target = PxRect::from_position_size(PxPosition::ZERO, self.viewport_size);
        let Some(region) = bounds.outward().intersection(&target) else {
            return false;
        };
        self.filtered = blur.cached_output(
            graphics,
            &self.targets.offscreen,
            layer_blur::BlurRegions {
                input: self.geometry.window_bounds().outward(),
                output: region,
            },
            sigma,
            self.targets.sample_count,
            draw,
            frame,
        );
        self.written = self.filtered.is_some();
        self.written
    }

    pub(super) fn composite(
        &self,
        graphics: &GraphicsDevice,
        device: &wgpu::Device,
        cached: &OnceLock<MaskPipeline>,
        parent: &FrameTargets,
        target_size: PxSize,
        encoder: &mut wgpu::CommandEncoder,
        damage: PxRect,
        clear: bool,
        clipper: &ShapeClipper,
        clip: Option<&PxRect>,
        blur_candidate: Option<&DrawCommandWithMetadata<'_>>,
        frame: u64,
        defer_resolve: bool,
    ) -> bool {
        let (bounds, sigma) = self.filter_bounds();
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return false;
        }
        let target = PxRect::new(Px::ZERO, Px::ZERO, target_size.width, target_size.height);
        let Some(region) = bounds.outward().intersection(&target) else {
            return false;
        };
        let clipped = clip.map_or(Some(damage), |clip| damage.intersection(clip));
        let Some(scissor) = clipped
            .and_then(|rect| rect.intersection(&region))
            .filter(|rect| rect.width > Px::ZERO && rect.height > Px::ZERO)
        else {
            return false;
        };
        let encoded_target = graphics.scene_blend_space() == crate::render::SceneBlendSpace::Srgb;
        let pipeline = cached.get_or_init(|| {
            MaskPipeline::new(
                device,
                parent.offscreen.texture().format(),
                parent.sample_count,
                encoded_target,
            )
        });
        let mut ramp = [[0.0; 2]; 6];
        let (stops, opacity) = match self.mask {
            crate::render::AlphaMask::VerticalRamp(points) => {
                ramp = points;
                ([-1.0, 1.0], 1.0)
            }
            crate::render::AlphaMask::Vertical(stops) => (stops, 1.0),
            crate::render::AlphaMask::Uniform(opacity) => ([0.0, 1.0], opacity),
            crate::render::AlphaMask::Blur { .. }
            | crate::render::AlphaMask::Kept
            | crate::render::AlphaMask::Transformed => ([0.0, 1.0], 1.0),
        };
        let filtered = self.filtered.clone().or_else(|| {
            (sigma > 0.0).then(|| {
                let blur = pipeline.blur.get_or_init(|| {
                    layer_blur::BlurPipeline::new(device, encoded_target, pipeline.sampler.clone())
                });
                blur.apply_and_cache(
                    graphics,
                    encoder,
                    &self.targets.offscreen,
                    layer_blur::BlurRegions {
                        input: self.geometry.window_bounds().outward(),
                        output: region,
                    },
                    sigma,
                    self.targets.sample_count,
                    blur_candidate,
                    frame,
                )
            })
        });
        let backdrop = (!encoded_target && !clear).then(|| {
            super::RenderCore::copy_target_region(
                graphics,
                parent.offscreen.texture(),
                encoder,
                scissor,
            )
        });
        let transform = self.geometry.local_to_window;
        let axis = transform.inverse_vector(PxPosition::from_f32_xy(1.0, 0.0));
        let origin = transform.inverse_point(PxPosition::ZERO);
        let reduced = filtered.as_deref().filter(|layer| layer.scale < 1.0);
        let sample_offset = reduced.map_or([origin.x, origin.y], |layer| layer.offset);
        let uniform = [
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
            stops[0],
            stops[1],
            opacity,
            if clear { 0.0 } else { 1.0 },
            scissor.x.to_f32(),
            scissor.y.to_f32(),
            if self.transformed() { 1.0 } else { 0.0 },
            reduced.map_or(0.0, |layer| layer.scale),
            if filtered.is_some() {
                region.x.to_f32()
            } else {
                self.region.map_or(0.0, |region| region.x.to_f32())
            },
            if filtered.is_some() {
                region.y.to_f32()
            } else {
                self.region.map_or(0.0, |region| region.y.to_f32())
            },
            if filtered.is_some()
                || graphics.scene_blend_space() == crate::render::SceneBlendSpace::Srgb
            {
                1.0
            } else {
                0.0
            },
            if graphics.scene_blend_space() == crate::render::SceneBlendSpace::Srgb {
                1.0
            } else {
                0.0
            },
            axis.x,
            axis.y,
            sample_offset[0],
            sample_offset[1],
        ];
        let uniform: Vec<f32> = uniform
            .into_iter()
            .chain(ramp.into_iter().flatten())
            .collect();
        let uniform =
            graphics.frame_buffer(wgpu::BufferUsages::UNIFORM, bytemuck::cast_slice(&uniform));
        let (binding, offset) = uniform.dynamic_binding();
        let inputs = graphics.cached_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Alpha mask inputs"),
            layout: &pipeline.inputs,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        filtered
                            .as_deref()
                            .map(|layer| &*layer.texture)
                            .unwrap_or(&self.targets.offscreen),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: binding,
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        backdrop.as_deref().unwrap_or(&self.targets.offscreen),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&pipeline.sampler),
                },
            ],
        });
        let resolve_target = parent
            .msaa_view
            .as_ref()
            .filter(|_| !defer_resolve)
            .map(|_| &parent.offscreen);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Composite isolated alpha mask"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &parent.stencil,
                depth_ops: None,
                stencil_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Discard,
                }),
            }),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: parent.msaa_view.as_ref().unwrap_or(&parent.offscreen),
                resolve_target,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_viewport(
            0.0,
            0.0,
            target_size.width.to_f32(),
            target_size.height.to_f32(),
            0.0,
            1.0,
        );
        clipper.restore(&mut pass, target_size);
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, &inputs, &[offset]);
        pass.set_scissor_rect(
            scissor.x.positive(),
            scissor.y.positive(),
            scissor.width.positive(),
            scissor.height.positive(),
        );
        pass.draw(0..3, 0..1);
        if resolve_target.is_some() {
            // GLES resolves with a framebuffer blit that inherits the last scissor.
            let size = parent.offscreen.texture().size();
            pass.set_scissor_rect(0, 0, size.width, size.height);
        }
        true
    }
}

pub(super) struct MaskPipeline {
    inputs: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pipeline: wgpu::RenderPipeline,
    blur: OnceLock<layer_blur::BlurPipeline>,
}

impl MaskPipeline {
    pub(super) fn evict_idle_blur(&self, frame: u64) {
        if let Some(blur) = self.blur.get() {
            blur.evict_idle(frame);
        }
    }

    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        sample_count: u32,
        encoded_target: bool,
    ) -> Self {
        let inputs = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Alpha mask inputs"),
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
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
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
            label: Some("Alpha mask pipeline layout"),
            bind_group_layouts: &[Some(&inputs)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("../shaders/alpha_mask.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Isolated alpha mask"),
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
                    blend: encoded_target.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: crate::render::ui_stencil_state(),
            multisample: wgpu::MultisampleState {
                count: sample_count,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let filter = if encoded_target {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Isolated layer sampler"),
            min_filter: filter,
            mag_filter: filter,
            ..Default::default()
        });
        Self {
            inputs,
            sampler,
            pipeline,
            blur: OnceLock::new(),
        }
    }
}
