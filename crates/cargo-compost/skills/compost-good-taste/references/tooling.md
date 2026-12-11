# Compost CLI tools

| Task | Command |
| --- | --- |
| Scaffold an app | `cargo compost-ui new my-app --template basic` or `--template blank` |
| Scaffold a plugin | `cargo compost-ui plugin new my-plugin --template basic` or `--template android` |
| Check compilation and Compost call boundaries | `cargo compost-ui check -p my-app` |
| Apply compiler and safe Compost fixes | `cargo compost-ui fix -p my-app` |
| Develop on desktop | `cargo compost-ui dev -p my-app` |
| Build a native release | `cargo compost-ui build -p my-app --release` |
| Package a desktop app | `cargo compost-ui package -p my-app --release` (requires cargo-packager) |
| Package for iOS | `cargo compost-ui ios build -p my-app --release` (macOS with Xcode; `--device` for IPA) |
| Develop on web | `cargo compost-ui web dev` |
| Build a web release | `cargo compost-ui web build --release` (requires Binaryen 110 or newer) |
| Initialize Android | `cargo compost-ui android init` |
| Run on Android | `cargo compost-ui android dev --device DEVICE_ID` |

Use `cargo compost-ui check -D warnings` to treat Compost lint warnings as errors.
Review `MaybeIncorrect` suggestions manually.
Select individual lints by name, such as `-A compost::redundant_render_slot`.
Use `#[compost_ui::lint(allow(compost::redundant_render_slot))]` on an item or
inline module tree for source overrides. Use `allow`, `warn`, `deny`, or `forbid`;
nested settings override inherited levels unless forbidden.
`--force-warn` and `--cap-lints` are command-line only.

Set `name`, `identifier`, and `icon` under `[app]` in `compost.toml` for every
platform; without an icon, the Compost logo is used. Use a square SVG
(recommended, with outlined text and embedded resources) or PNG (prefer at least
1024 × 1024). Versions come from Cargo. Use `..res::application()` as renderer
defaults to apply the same name, icon, and launcher identity at runtime.

Write platform settings natively: permissions and SDK levels in the generated
`gen/android` Gradle project, entitlements and Info.plist keys in the `gen/apple`
Xcode project, and desktop installer settings in `[package.metadata.packager]`.

The app templates generate a shared library entrypoint and a thin desktop binary.
Use [headless sessions](headless.md) to render and interact without a window.

Capture frame profiling from desktop development or an offscreen session:

```sh
cargo compost-ui dev -p my-app --profiling-output target/desktop.jsonl
cargo compost-ui headless -p my-app --profiling-output target/headless.jsonl
cargo compost-ui profiling analyze target/headless.jsonl --top 30
```

Pass `--debug-dirty-overlay` to desktop `dev` or `build` to highlight areas
updated after a change. Profiling reports component, layout, and rendering costs.
Set `COMPOST_GPU_TIMING=1` for supported native windowed or offscreen GPU timing;
GPU timing adds overhead, so measure frame cadence in a separate run with it
disabled.
