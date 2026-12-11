#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod crash_log;

#[cfg(all(not(target_family = "wasm"), not(target_os = "android")))]
fn main() {
    #[cfg(target_os = "windows")]
    {
        if crash_log::run_exit_watcher() {
            return;
        }
        if let Err(error) = crash_log::start_exit_watcher() {
            crash_log::write(
                std::process::id(),
                format_args!("Could not start gallery exit watcher: {error}"),
            );
        }
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            crash_log::write(
                std::process::id(),
                format_args!("{info}\n{}", std::backtrace::Backtrace::force_capture()),
            );
            previous(info);
        }));
    }
    #[cfg(target_os = "ios")]
    let result = example_lib::run().run_ios();
    #[cfg(not(target_os = "ios"))]
    let result = example_lib::run().run_desktop();
    if let Err(err) = result {
        #[cfg(target_os = "windows")]
        crash_log::write(std::process::id(), format_args!("App failed to run: {err}"));
        eprintln!("App failed to run: {err}");
        #[cfg(target_os = "windows")]
        std::process::exit(1);
    }
}

#[cfg(any(target_family = "wasm", target_os = "android"))]
fn main() {}
