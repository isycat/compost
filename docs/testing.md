# Testing and acceptance

Run the following checks from the workspace. See [CI](../.github/workflows/ci.yml) for platform-specific setup.

```sh
cargo check --workspace --locked
rustup run nightly rust-script scripts/check-imports.rs --check
cargo clippy --workspace --all-targets --locked
cargo test --workspace --locked
cargo run --locked -p example
```

A passing workspace check covers compilation for the selected target. A headless test can cover first frame, semantics and input dispatch. For platform acceptance, also run interactively with the native host and actual input devices.

## Windows manual testing

Build both executables before handing off changes. From PowerShell at the repository root, run:

```powershell
cargo build --locked --profile test -p example -p cargo-compost --bins
if ($LASTEXITCODE -ne 0) { throw "Windows executable build failed" }
New-Item -ItemType Directory -Force target/manual-test | Out-Null
Copy-Item target/debug/example.exe target/manual-test/compost-gallery.exe
Copy-Item target/debug/cargo-compost.exe target/manual-test/cargo-compost.exe
$resources = 'target/manual-test/compost-gallery.resources/material_spec'
New-Item -ItemType Directory -Force $resources | Out-Null
Copy-Item example/assets/material_spec/SOURCES.md,example/assets/material_spec/GoogleSans-OFL.txt $resources
```

Open `target/manual-test/compost-gallery.exe` to exercise the Material 3 gallery. Run `.\target\manual-test\cargo-compost.exe compost --help` in a terminal to start testing the CLI.

| Target | Required coverage |
|---|---|
| Windows | Main GPU paths, fractional DPI, resize and frame pacing, Narrator and IME |
| macOS | Hardware renderer, VoiceOver, IME, resize and system appearance changes |
| Linux | X11 and Wayland on hardware with keyboard, clipboard, IME and Orca |
| Android | Hardware renderer, lifecycle restoration, TalkBack, touch and input methods |
| iOS | Hardware renderer, suspend/resume, VoiceOver, touch and Dynamic Type |
| Browser | Multiple engines with and without WebGPU, input, history, semantic tree and context loss |

Use fixed scenes and device settings for screenshot and performance regressions. Record versions, GPU, scale, fonts, driver and refresh rate. Compare equivalent production builds and workloads when benchmarking Compose. Measure build time, startup, artifact size, memory, idle CPU/GPU, input latency, scrolling, animation and resize. Exercise lifecycle restoration, memory retention, and API migration with substantial reference applications. Physical hardware is required for final platform acceptance. Emulator and headless results add coverage.

The unmodified upstream workspace passed the locked Windows compile check and all 251 core library tests on Rust 1.99.1. Compost passed its locked Windows workspace build and test suite, the first-party import and formatting checks, and the WebAssembly compile check for the gallery. Both local-source scaffold templates compiled on Windows.

All-target Clippy reports `unwrap_used` errors in inherited tests and runtime code. The upstream core library reproduced the test lint failures before rebranding. Device, accessibility and IDE acceptance remain open.
