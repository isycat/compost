use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    window::Window,
};

use super::{DesktopOuterSize, WindowConfig};

type Size = PhysicalSize<u32>;
type Position = PhysicalPosition<i32>;

#[derive(Clone, Copy)]
struct WorkArea {
    origin: Position,
    size: Size,
    scale: f64,
}

pub(super) fn configure(window: &Window, config: &WindowConfig) {
    apply_minimum(window, config);
    let Some(initial) = config.initial_outer_size else {
        return;
    };
    let (size, position) = match initial {
        DesktopOuterSize::Logical(size) => {
            let scale = window.scale_factor();
            let size = with_minimum(
                logical_size(size, scale),
                config
                    .minimum_outer_size
                    .map(|size| logical_size(size, scale)),
            );
            (size, None)
        }
        DesktopOuterSize::PrimaryWorkArea {
            target_pixels,
            logical_frame_allowance,
        } => {
            let Some(area) = primary_work_area(window) else {
                return;
            };
            let (size, position) = centered_size(
                area,
                target_pixels,
                logical_frame_allowance.map(|value| f64::from(value.0)),
                config
                    .minimum_outer_size
                    .map(|size| size.map(|axis| axis.0 as u32)),
            );
            (size, Some(position))
        }
    };
    #[cfg(target_os = "windows")]
    if set_windows_outer_size(window, size, position) {
        return;
    }
    if let Some(position) = position {
        window.set_outer_position(position);
    }
    let _ = window.request_inner_size(client_size(size, window.outer_size(), window.inner_size()));
}

pub(super) fn apply_minimum(window: &Window, config: &WindowConfig) {
    if let Some(minimum) = config.minimum_outer_size {
        let size = logical_size(minimum, window.scale_factor());
        let client = client_size(size, window.outer_size(), window.inner_size());
        window.set_min_inner_size(Some(client));
    }
}

fn logical_size(size: [crate::Dp; 2], scale: f64) -> Size {
    Size::new(
        physical(size[0].0.into(), scale),
        physical(size[1].0.into(), scale),
    )
}

fn physical(value: f64, scale: f64) -> u32 {
    (value * scale).round().max(1.0) as u32
}

fn with_minimum(size: Size, minimum: Option<Size>) -> Size {
    minimum.map_or(size, |minimum| {
        Size::new(
            size.width.max(minimum.width),
            size.height.max(minimum.height),
        )
    })
}

fn client_size(target: Size, outer: Size, client: Size) -> Size {
    Size::new(
        target
            .width
            .saturating_sub(outer.width.saturating_sub(client.width))
            .max(1),
        target
            .height
            .saturating_sub(outer.height.saturating_sub(client.height))
            .max(1),
    )
}

fn centered_size(
    area: WorkArea,
    pixels: [u32; 2],
    allowance: [f64; 2],
    logical_minimum: Option<[u32; 2]>,
) -> (Size, Position) {
    let [width, height] = [area.size.width, area.size.height];
    let logical_bounds = [width, height].map(|size| (f64::from(size) / area.scale) as u32);
    let logical_outer = std::array::from_fn::<_, 2, _>(|axis| {
        let target = (f64::from(pixels[axis]) / area.scale + allowance[axis]).round() as u32;
        let capped = target.max(1).min(logical_bounds[axis].max(1));
        logical_minimum.map_or(capped, |minimum| capped.max(minimum[axis]))
    });
    let logical_offset = std::array::from_fn::<_, 2, _>(|axis| {
        (logical_bounds[axis] / 2).saturating_sub(logical_outer[axis] / 2)
    });
    let size = Size::new(
        physical(f64::from(logical_outer[0]), area.scale),
        physical(f64::from(logical_outer[1]), area.scale),
    );
    let position = Position::new(
        area.origin.x + (f64::from(logical_offset[0]) * area.scale).round() as i32,
        area.origin.y + (f64::from(logical_offset[1]) * area.scale).round() as i32,
    );
    (size, position)
}

fn primary_work_area(window: &Window) -> Option<WorkArea> {
    let monitor = window
        .primary_monitor()
        .or_else(|| window.current_monitor())?;
    let scale = monitor.scale_factor();
    let display = WorkArea {
        origin: monitor.position(),
        size: monitor.size(),
        scale: if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        },
    };
    #[cfg(target_os = "windows")]
    if let Some(area) = windows_primary_work_area(display.scale) {
        return Some(area);
    }
    #[cfg(target_os = "macos")]
    if let Some(area) = macos_primary_work_area(display) {
        return Some(area);
    }
    Some(display)
}

#[cfg(target_os = "macos")]
fn macos_primary_work_area(display: WorkArea) -> Option<WorkArea> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;

    let screen = NSScreen::screens(MainThreadMarker::new()?).firstObject()?;
    let (frame, visible) = (screen.frame(), screen.visibleFrame());
    let x = visible.origin.x - frame.origin.x;
    let y = frame.origin.y + frame.size.height - visible.origin.y - visible.size.height;
    Some(WorkArea {
        origin: Position::new(
            display.origin.x + (x * display.scale).round() as i32,
            display.origin.y + (y * display.scale).round() as i32,
        ),
        size: Size::new(
            physical(visible.size.width, display.scale),
            physical(visible.size.height, display.scale),
        ),
        scale: display.scale,
    })
}

#[cfg(target_os = "windows")]
fn windows_primary_work_area(scale: f64) -> Option<WorkArea> {
    use windows::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{
            SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        },
    };

    let mut bounds = RECT::default();
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut bounds).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;
    Some(WorkArea {
        origin: Position::new(bounds.left, bounds.top),
        size: Size::new(
            u32::try_from(bounds.right - bounds.left).ok()?,
            u32::try_from(bounds.bottom - bounds.top).ok()?,
        ),
        scale,
    })
}

#[cfg(target_os = "windows")]
fn set_windows_outer_size(window: &Window, size: Size, position: Option<Position>) -> bool {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos,
        },
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER;
    if position.is_none() {
        flags |= SWP_NOMOVE;
    }
    let position = position.unwrap_or_default();
    unsafe {
        SetWindowPos(
            hwnd,
            None,
            position.x,
            position.y,
            size.width as i32,
            size.height as i32,
            flags,
        )
    }
    .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_a_logical_outer_frame_to_a_physical_client_constraint() {
        let requested = logical_size([crate::Dp(1200.0), crate::Dp(800.0)], 1.5);
        assert_eq!(requested, Size::new(1800, 1200));
        assert_eq!(
            client_size(requested, Size::new(1400, 1000), Size::new(1376, 943)),
            Size::new(1776, 1143),
        );
    }

    #[test]
    fn centers_after_rounding_the_target_to_integral_logical_units() {
        let area = WorkArea {
            origin: Position::new(0, 48),
            size: Size::new(2560, 1392),
            scale: 1.5,
        };
        let (size, position) = centered_size(area, [1924, 1410], [12.0, 6.0], None);
        assert_eq!(size, Size::new(1943, 1392));
        assert_eq!(position, Position::new(309, 48));
    }

    #[test]
    fn caps_the_frame_to_the_primary_work_area_and_preserves_its_inset() {
        let area = WorkArea {
            origin: Position::new(48, 0),
            size: Size::new(1872, 1040),
            scale: 1.5,
        };
        let (size, position) = centered_size(area, [1924, 1410], [12.0, 6.0], None);
        assert_eq!(size, Size::new(1872, 1040));
        assert_eq!(position, area.origin);
    }
}
