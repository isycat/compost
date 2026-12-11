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

## Gallery layout checks

The Windows release was checked offscreen at 780Ãƒâ€”960, 1920Ãƒâ€”1080, and 1920Ãƒâ€”1280. Checks covered the centered home layout, full viewport height, wide component catalog, Glass and Custom Shader positioning, the shared control sizes, the button and split-menu actions, and the About dialog links.

The standalone WebAssembly gallery build was checked for embedded JavaScript, an instantiable module, and a full-height canvas host. Live browser resize and WebGPU rendering remain manual checks.

## Compose application workflows

The shared Rust controls live in `compost-compose-lib`. Their Kotlin references
are the `compose-lib` submodules used by PokéHALP! (`9845500acd56dee37c0fcd41f2ba1924adc78095`)
and DotaHALP! (`60f05027f167b26584835d888b3fcd762dc706e5`). The library
implements the controls using Compost primitives. The host supplies any native
browser engine. Accent halos and search density are application styles. The
single-line Material text field also centers its editor and placeholder by default.

For pixel comparisons, build the executable with `--features workflow-comparisons`
and run `python scripts/compare-compose-workflows.py EXE REFERENCES OUTPUT` with
FFmpeg on PATH. Supply 1782 × 1191 desktop captures named `database.png`,
`table.png`, `teams.png`, `poke-settings.png`, `draft.png`, `support.png`,
`heroes.png`, and `status.png`. A `search-focus.png` reference is optional.
The script renders each state at 150% using pointer events, crops the window
frame from the references, and prints mean absolute RGB error on a 0–255 scale.
Any differing RGB channel fails the check. Use `--report-only` when measuring
work in progress, including screens whose fixture data differs from the capture.
Use `--control search`, `--control chips`, or `--control stamp` to compare a
single Database region. Add `--html REPORT.html` to save aligned full-resolution
references, actual renders, and amplified difference images for every state.
The full-window score includes the Kotlin title bar and the gallery's workflow
switcher. The report also scores the client area below that row. Both scores
include differences caused by fixture data, alongside layout and rendering
differences. Use the same data and window host on both sides when attributing a
remaining difference to the framework.
Use `--standalone-client` to run the two independent app roots and compare the
client area at its native size. The headless client capture ends at the native
window boundary. For a windowed run, set `COMPOST_WORKFLOW_APP` to `poke` or `dota`
before launching the release executable. Each root uses its own title, icon and
theme. Reports identify the captured executable by SHA-256.
The regulation seal draws the original bitmap and shapes the active regulation
label on a Compost canvas. Its comparison covers glyph placement, rotation,
layer opacity, and clipping at the edge of the detail pane.

The wrapped-content fixture in
`crates/compost-components/tests/fixtures/compose-wrap-content` uses actual
Compose `wrapContentHeight` and `Arrangement.spacedBy` calls. The Compost test
renders the equivalent clipped, centered column and compares every RGBA byte
at 100% and 150% display density. The fixture isolates layout and clipping
from graphics-layer blending.

The image sampling fixture renders the same four-column bitmap at 100% and
150% density through default Fit, centered Crop and FillBounds. It also checks
PNG decoding and two-dimensional interpolation of a multicolor bitmap.
The ten Windows Direct3D reference
images and their Kotlin generator, `GpuScaleProbe.kt`, live in
`crates/compost-components/tests/fixtures/compose-image`. To regenerate them,
build `ReferenceDevice.cpp` as a Windows DLL linked with d3d12 and dxgi, then
run the generator with the output directory and DLL path as arguments. The
separate software-rendered images come from `ScaleProbe.kt`. Run
`cargo test --release -p compost-components pixels_match_compose -- --ignored`
with a native GPU adapter. This also runs the hairline, 1 dp and 1.5 dp border
fixtures at both densities. The transformed canvas fixture rotates two overlapping
rectangles over a two-color backdrop and applies opacity to the finished layer.
Its Kotlin generator accepts the output directory and the same Windows
Direct3D reference DLL as the image fixtures. The generator and expected images live in
`crates/compost-components/tests/fixtures/compose-canvas`. Each fixture checks
every RGBA byte.

On Windows, the `windows_font_weight` integration test in `compost-cosmic-text`
shapes a chip label using the installed Segoe UI Regular and Semibold files.
Compose Desktop selects Regular for weight 499 and Semibold for weight 500
with these faces. This test checks face selection independently of rasterization.

The Windows single-line field test checks the default empty field, the focused
empty field, and a field containing text at four densities. Run
`FieldHeightProbe.kt` in `crates/compost-components/tests/fixtures/compose-text-field`
against Compose Desktop to reproduce the physical heights with the system font.

Run `cargo test --release --locked -p example --test compose_workflows` for the
headless workflow checks. The tournament screen checks for published results without save
checkboxes. The keyed-state fixture supplies its own save and refresh controls. They use Compost controls and
the real input, layout, and accessibility paths with deterministic sample data.

| Compose source | Compost coverage |
|---|---|
| Poke Halp `KeyedLazyListTest.kt` at `94322f427793cbc9f085cbbf5954e1b754c15e7b` | Expanding and reordering Teams results keeps local selection with the keyed row. |
| Dota Halp `HeroGridBrowser.kt` at `e3a975f9741e54d1295289c6d176bc3655286026` | The Hero Browser's search accepts text through the focused editor, narrows the available results, and selects a matching hero. |

The browser comparison follows the navigation and dark color schemes from each
checkout's `MainScreen.kt`, `Theme.kt`, and shared `AppLayout.kt`. Poke Halp
includes the sortable Database table, the 28/72 results and detail layout, Teams
source selection, and the settings switch that controls the number column.
Dota Halp includes Draft slots and suggestions, the grouped Hero browser, and
Status controls. The fixtures use local sample data. The browser build has no
capture service, live match feed, or external patch browser.

The `halp-comparison` executable uses the fixture components. For the browser, build the example library for
`wasm32-unknown-unknown` with that feature and use the standard gallery WebAssembly
host. Both entry points run the same Compost components as the integration tests.

Build the Windows comparison executable and generate the eight-screen report.

```powershell
cargo build --release -p example --bin halp-comparison --features workflow-comparisons
python scripts/compare-compose-workflows.py target/release/halp-comparison.exe target/references target/comparison --html target/release/halp-pixel-comparison.html
```

Supply the original 1782 × 1191 captures as `database.png`, `table.png`,
`teams.png`, `poke-settings.png`, `draft.png`, `support.png`, `heroes.png`
and `status.png` in the reference directory. The check compares all RGB pixels
inside the window frame at 150% scaling. A single differing channel fails it.
The report also shows the app content below the title bar. The gallery switcher
occupies the native title bar's position in this headless fixture.
For renderer diagnosis, capture the same Kotlin component on the same graphics
backend at identical physical dimensions and density. Software and Direct3D
Compose surfaces can produce different byte values when scaling the same PNG.

On a machine with a supported GPU, set `COMPOST_WORKFLOW_SCREENSHOTS=1` for the
same test command to capture each fixture after its final assertion. The tests
write `poke-halp-teams.png` and `dota-halp-hero-browser.png` in `target/release`
using offscreen rendering.

The Teams fixture also compares published checkbox order after the refresh.
Semantic snapshots build a parent index when a hierarchical lookup needs it.
Reading order with a published root and direct lookups skip that allocation.

## Compute effect resize check

On Windows with an NVIDIA GeForce RTX 4080 (DX12), the release gallery rendered
the same pixels before and after the compute batching change. The change removes
one temporary CPU allocation per nonempty filtered-scene pass by translating
commands into the existing dispatch batch. GPU resource counts matched.

To reproduce, start the offscreen gallery at 1280 × 1440, with
`COMPOST_HEADLESS_SCALE_FACTOR=1.25`. Open **Glass components**, select **Custom**,
and enable **Override material blur** at its default 4.5 dp. Warm up 35 frames.
Take seven samples, each alternating between 1280 and 1300 px widths ten times
and rendering one frame after each resize. Time the resize and render requests
together. The medians were 5.51 ms before and 5.74 ms after while builds were
running, so this check establishes pixel equivalence and the allocation reduction.
Timing on a quiet machine and browser/mobile coverage remain open.

## Windows manual testing

Build the windowed gallery before handing off changes. Run these commands from PowerShell at the repository root.

```powershell
cargo build --release --locked -p example --bin example
if ($LASTEXITCODE -ne 0) { throw "Windows executable build failed" }
```

Open `target/release/example.exe` directly to exercise the Material 3 gallery. Close the running gallery before rebuilding it.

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
