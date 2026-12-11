#[cfg(target_family = "wasm")]
pub(super) type SliceSource = web_sys::HtmlCanvasElement;
#[cfg(target_os = "windows")]
pub(super) type SliceSource = crate::windows_platform_views::NativeVisual;
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub(super) type SliceSource = objc2::rc::Retained<objc2_quartz_core::CAMetalLayer>;
#[cfg(target_os = "android")]
pub(super) type SliceSource = (
    winit::raw_window_handle::RawDisplayHandle,
    winit::raw_window_handle::RawWindowHandle,
);
#[cfg(target_os = "linux")]
pub(super) struct SliceSource {
    pub(super) handles: (
        winit::raw_window_handle::RawDisplayHandle,
        winit::raw_window_handle::RawWindowHandle,
    ),
    pub(super) _host:
        std::rc::Rc<std::cell::RefCell<crate::linux_platform_views::LinuxPlatformViews>>,
}

pub(super) struct SceneSurface {
    surface: Option<wgpu::Surface<'static>>,
    pub(super) source: SliceSource,
    config: wgpu::SurfaceConfiguration,
    configure_next: bool,
}

impl SceneSurface {
    pub(super) fn create(
        instance: &wgpu::Instance,
        source: &SliceSource,
    ) -> Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError> {
        #[cfg(target_family = "wasm")]
        {
            instance.create_surface(wgpu::SurfaceTarget::Canvas(source.clone()))
        }
        #[cfg(not(target_family = "wasm"))]
        {
            #[cfg(target_os = "windows")]
            let target = wgpu::SurfaceTargetUnsafe::CompositionVisual(
                windows::core::Interface::as_raw(source),
            );
            #[cfg(any(target_os = "ios", target_os = "macos"))]
            let target = wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(
                objc2::rc::Retained::as_ptr(source).cast_mut().cast(),
            );
            #[cfg(target_os = "android")]
            let target = wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(source.0),
                raw_window_handle: source.1,
            };
            #[cfg(target_os = "linux")]
            let target = wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(source.handles.0),
                raw_window_handle: source.handles.1,
            };
            // Apple and Windows retain the native target directly. Linux retains its host,
            // which unmaps unused slices without destroying them. On Android the containing
            // slot owns the ANativeWindow reference until after its WGPU output is dropped.
            unsafe { instance.create_surface_unsafe(target) }
        }
    }

    pub(super) fn configured(source: SliceSource, surface: wgpu::Surface<'static>) -> Self {
        let config = surface
            .get_configuration()
            .expect("scene slice was just configured");
        Self {
            surface: Some(surface),
            source,
            config,
            configure_next: false,
        }
    }

    pub(super) fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if self.config.width != width || self.config.height != height {
            self.config.width = width;
            self.config.height = height;
            if let Some(surface) = self.surface.as_ref() {
                surface.configure(device, &self.config);
                self.configure_next = false;
            }
        }
    }

    pub(super) fn acquire(
        &mut self,
        instance: &wgpu::Instance,
        device: &wgpu::Device,
    ) -> Result<wgpu::SurfaceTexture, wgpu::SurfaceStatus> {
        if self.surface.is_none() {
            self.surface = Some(Self::create(instance, &self.source).map_err(|error| {
                tracing::warn!(%error, "Failed to recreate scene slice surface");
                wgpu::SurfaceStatus::Lost
            })?);
            self.configure_next = true;
        }
        let surface = self
            .surface
            .as_ref()
            .expect("scene slice surface is available");
        if self.configure_next {
            surface.configure(device, &self.config);
            self.configure_next = false;
        }
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => Ok(frame),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.configure_next = true;
                Ok(frame)
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = None;
                Err(wgpu::SurfaceStatus::Lost)
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.configure_next = true;
                Err(wgpu::SurfaceStatus::Outdated)
            }
            wgpu::CurrentSurfaceTexture::Timeout => Err(wgpu::SurfaceStatus::Timeout),
            wgpu::CurrentSurfaceTexture::Occluded => Err(wgpu::SurfaceStatus::Occluded),
            wgpu::CurrentSurfaceTexture::Validation => Err(wgpu::SurfaceStatus::Validation),
        }
    }
}
