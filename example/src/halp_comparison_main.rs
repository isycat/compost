#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(not(target_family = "wasm"), not(target_os = "android")))]
fn main() {
    #[cfg(target_os = "ios")]
    let result = example_lib::workflow_entry().run_ios();
    #[cfg(not(target_os = "ios"))]
    let result = example_lib::workflow_entry().run_desktop();
    if let Err(err) = result {
        eprintln!("HALP comparison failed to run: {err}");
    }
}

#[cfg(any(target_family = "wasm", target_os = "android"))]
fn main() {}
