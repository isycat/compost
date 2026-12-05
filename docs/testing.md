# Testing and acceptance

Run the following checks from the workspace. See [CI](../.github/workflows/ci.yml) for platform-specific setup.

```sh
cargo check --workspace --locked
cargo +nightly fmt --all -- --check
cargo clippy --workspace --all-targets --locked
cargo test --workspace --locked
cargo run --locked -p example
```

A passing workspace check covers compilation for the selected target. A headless test can cover first frame, semantics and input dispatch. For platform acceptance, also run interactively with the native host and actual input devices.

| Target | Required coverage |
|---|---|
| Windows | Main GPU paths, fractional DPI, resize and frame pacing, Narrator and IME |
| macOS | Hardware renderer, VoiceOver, IME, resize and system appearance changes |
| Linux | X11 and Wayland on hardware with keyboard, clipboard, IME and Orca |
| Android | Hardware renderer, lifecycle restoration, TalkBack, touch and input methods |
| iOS | Hardware renderer, suspend/resume, VoiceOver, touch and Dynamic Type |
| Browser | Multiple engines with and without WebGPU, input, history, semantic tree and context loss |

Use fixed scenes and device settings for screenshot and performance regressions. Record versions, GPU, scale, fonts, driver and refresh rate. Compare equivalent production builds and workloads when benchmarking Compose. Measure build time, startup, artifact size, memory, idle CPU/GPU, input latency, scrolling, animation and resize. Exercise lifecycle restoration, memory retention, and API migration with substantial reference applications. Physical hardware is required for final platform acceptance. Emulator and headless results add coverage.

Initialization baseline: the unmodified upstream workspace passed `cargo check --workspace --locked` on Windows with Rust 1.99.1. Device, accessibility, IDE and multi-platform validation remain open.
