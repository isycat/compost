use std::{cell::RefCell, collections::HashMap};

use windows::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        COLOR_WINDOW, DC_BRUSH, FillRect, GetStockObject, GetSysColor, HBRUSH, HDC, SetDCBrushColor,
    },
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GetClientRect, SPI_GETHIGHCONTRAST, SystemParametersInfoW, WM_ERASEBKGND, WM_NCDESTROY,
        },
    },
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Theme, Window},
};

const PRESENTED: usize = 1 << 24;

// GetWindowSubclass is absent from the default common-controls DLL when
// the executable has no version 6 manifest. Keep the data on the window thread.
thread_local! {
    static BACKGROUNDS: RefCell<HashMap<usize,usize>> = RefCell::new(HashMap::new());
}

fn installed(hwnd: HWND) -> Option<usize> {
    BACKGROUNDS.with_borrow(|windows| windows.get(&(hwnd.0 as usize)).copied())
}

fn install(hwnd: HWND, color: usize) {
    if unsafe { SetWindowSubclass(hwnd, Some(erase), 1, color) }.as_bool() {
        BACKGROUNDS.with_borrow_mut(|windows| windows.insert(hwnd.0 as usize, color));
    } else {
        tracing::warn!("Failed to install native fallback background");
    }
}

fn hwnd(window: &Window) -> Option<HWND> {
    let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    Some(HWND(handle.hwnd.get() as *mut _))
}

fn background(theme: Option<Theme>) -> u32 {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        if SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&raw mut contrast).cast()),
            Default::default(),
        )
        .is_ok()
            && contrast.dwFlags.contains(HCF_HIGHCONTRASTON)
        {
            return GetSysColor(COLOR_WINDOW);
        }
    }
    if theme == Some(Theme::Light) {
        0xf5f5f5
    } else {
        0x181818
    }
}

unsafe extern "system" fn erase(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    color: usize,
) -> LRESULT {
    unsafe {
        if message == WM_ERASEBKGND {
            if color & PRESENTED != 0 {
                // The compositor owns these pixels once the first frame is ready.
                return LRESULT(1);
            }
            let dc = HDC(wparam.0 as *mut _);
            let mut rect = RECT::default();
            if GetClientRect(hwnd, &mut rect).is_ok() {
                let previous = SetDCBrushColor(dc, COLORREF(color as u32));
                let painted = FillRect(dc, &rect, HBRUSH(GetStockObject(DC_BRUSH).0));
                SetDCBrushColor(dc, previous);
                if painted != 0 {
                    return LRESULT(1);
                }
            }
        } else if message == WM_NCDESTROY {
            let _ = BACKGROUNDS.try_with(|windows| windows.borrow_mut().remove(&(hwnd.0 as usize)));
            let _ = RemoveWindowSubclass(hwnd, Some(erase), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

pub(super) fn install_background(window: &Window, theme: Option<Theme>) {
    if let Some(hwnd) = hwnd(window) {
        let presented = installed(hwnd).unwrap_or_default() & PRESENTED;
        install(hwnd, background(theme) as usize | presented);
    }
}

pub(super) fn finish(window: &Window) {
    if let Some(hwnd) = hwnd(window)
        && let Some(color) = installed(hwnd)
        && color & PRESENTED == 0
    {
        install(hwnd, color | PRESENTED);
    }
}

pub(super) fn surface_color(window: &Window, format: wgpu::TextureFormat) -> wgpu::Color {
    let rgb = hwnd(window)
        .and_then(installed)
        .map_or_else(|| background(window.theme()), |value| value as u32);
    let [r, g, b, _] = rgb.to_le_bytes();
    if format.is_srgb() {
        let c = crate::Color::from_srgba8(r, g, b, 255);
        wgpu::Color {
            r: c.r.into(),
            g: c.g.into(),
            b: c.b.into(),
            a: 1.0,
        }
    } else {
        wgpu::Color {
            r: f64::from(r) / 255.0,
            g: f64::from(g) / 255.0,
            b: f64::from(b) / 255.0,
            a: 1.0,
        }
    }
}
