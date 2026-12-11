//! Desktop window services for Compost platform plugins.
//!
//! ## Usage
//!
//! Control desktop window state from app actions and custom title bars.

use compost_ui::{DesktopPlatformContext, PluginContext};

/// Runs a closure with desktop platform access when available.
pub fn with_desktop<R>(f: impl FnOnce(&DesktopPlatformContext) -> R) -> Option<R> {
    PluginContext::current().map(|context| f(context.desktop()))
}

/// Minimizes the current application window when desktop services are
/// available.
pub fn minimize() {
    let _ = with_desktop(|desktop| desktop.minimize());
}

/// Maximizes the current application window when desktop services are
/// available.
pub fn maximize() {
    let _ = with_desktop(|desktop| desktop.maximize());
}

/// Toggles the current application window maximized state when desktop services
/// are available.
pub fn toggle_maximize() {
    let _ = with_desktop(|desktop| desktop.toggle_maximize());
}

/// Requests application shutdown through the host when desktop services are
/// available.
pub fn close() {
    let _ = with_desktop(|desktop| desktop.request_close());
}

/// Opens an HTTP or HTTPS URL with the host's default browser.
///
/// Returns whether a supported host accepted the launch request.
pub fn open_external_url(url: &str) -> bool {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return false;
    }
    open_web_url(url)
}

#[cfg(target_family = "wasm")]
fn open_web_url(url: &str) -> bool {
    web_sys::window().is_some_and(|window| {
        window
            .open_with_url_and_target_and_features(url, "_blank", "noopener")
            .is_ok()
    })
}

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
fn open_web_url(url: &str) -> bool {
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "linux")]
    let program = "xdg-open";
    std::process::Command::new(program).arg(url).spawn().is_ok()
}

#[cfg(not(any(
    target_family = "wasm",
    target_os = "windows",
    target_os = "macos",
    target_os = "linux"
)))]
fn open_web_url(_url: &str) -> bool {
    false
}
