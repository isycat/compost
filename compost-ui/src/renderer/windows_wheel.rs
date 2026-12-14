use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SYSTEM_PARAMETERS_INFO_ACTION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use winit::event::MouseScrollDelta;

pub(super) fn apply_system_scroll_amount(delta: MouseScrollDelta) -> MouseScrollDelta {
    let MouseScrollDelta::LineDelta(x, y) = delta else {
        return delta;
    };
    MouseScrollDelta::LineDelta(
        configured_lines(x, SPI_GETWHEELSCROLLCHARS),
        configured_lines(y, SPI_GETWHEELSCROLLLINES),
    )
}

fn configured_lines(rotation: f32, setting: SYSTEM_PARAMETERS_INFO_ACTION) -> f32 {
    if rotation == 0.0 {
        return 0.0;
    }
    let mut amount = 0u32;
    // Both GET actions fill a single UINT. winit supplies rotation in wheel detents.
    let result = unsafe {
        SystemParametersInfoW(
            setting,
            0,
            Some(std::ptr::from_mut(&mut amount).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        )
    };
    if result.is_err() {
        return rotation;
    }
    rotation
        * if amount == u32::MAX {
            crate::scroll::WHEEL_LINES_PER_VIEWPORT
        } else {
            amount as f32
        }
}
