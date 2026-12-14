use winit::dpi::{PhysicalPosition, PhysicalSize};

type Size = PhysicalSize<u32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SurfaceViewport {
    pub scene: Size,
    pub raster: Size,
    pub layer: Size,
    pub origin: PhysicalPosition<i32>,
}

impl SurfaceViewport {
    pub(super) fn physical(size: Size) -> Self {
        Self {
            scene: size,
            raster: size,
            layer: size,
            origin: PhysicalPosition::new(0, 0),
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows", test))]
    pub(super) fn from_logical_frame(
        outer: Size,
        client: Size,
        inset: PhysicalPosition<i32>,
        scale: f64,
    ) -> Self {
        let axis = |outer: u32, client: u32, start: i32| {
            let end = i64::from(outer) - i64::from(client) - i64::from(start);
            let peer_round = |value: f64| (value - 0.5).ceil();
            let leading = peer_round(f64::from(start) / scale);
            let logical =
                peer_round(f64::from(outer) / scale) - leading - peer_round(end as f64 / scale);
            let pixels = (logical as f32) * scale as f32;
            let fraction = pixels.fract();
            let adjusted = if fraction > 0.4 && fraction < 0.6 {
                logical + 1.0
            } else {
                logical
            };
            (
                pixels.round().max(1.0) as u32,
                pixels.max(1.0) as u32,
                peer_round(adjusted * scale).max(1.0) as u32,
                peer_round(leading * scale) as i32 - start,
            )
        };
        let x = axis(outer.width, client.width, inset.x);
        let y = axis(outer.height, client.height, inset.y);
        Self {
            scene: Size::new(x.0, y.0),
            raster: Size::new(x.1, y.1),
            layer: Size::new(x.2, y.2),
            origin: PhysicalPosition::new(x.3, y.3),
        }
    }

    pub(super) fn for_window(window: Option<&winit::window::Window>, size: Size) -> Self {
        #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
        if let Some(window) = window
            && size.width != 0
            && size.height != 0
            && window.scale_factor().fract() != 0.0
            && let (Ok(outer), Ok(inner)) = (window.outer_position(), window.inner_position())
        {
            let inset = PhysicalPosition::new(inner.x - outer.x, inner.y - outer.y);
            return Self::from_logical_frame(
                window.outer_size(),
                size,
                inset,
                window.scale_factor(),
            );
        }
        let _ = window;
        Self::physical(size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_frame_insets_preserve_distinct_scene_raster_and_layer_extents() {
        let viewport = SurfaceViewport::from_logical_frame(
            Size::new(1800, 1200),
            Size::new(1778, 1144),
            PhysicalPosition::new(11, 45),
            1.5,
        );
        assert_eq!(viewport.scene, Size::new(1779, 1145));
        assert_eq!(viewport.raster, Size::new(1779, 1144));
        assert_eq!(viewport.layer, Size::new(1779, 1146));
        assert_eq!(viewport.origin, PhysicalPosition::new(-1, 0));
    }
}
