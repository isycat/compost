# Supplementary research

## Initial pinned acquisition review

The [source registry](../UPSTREAM.md#research-and-benchmark-sources) records the inspected revisions. These findings come from manifests and source entry points. Build, runtime, device, and assistive-technology verification remain open.

| Candidate | Source evidence and coupling | Compost integration to investigate |
|---|---|---|
| CoroFlow | The runtime dependency list contains no Cranpose UI crate. The browser has separate wasm dependencies. The source exports jobs, scopes, flows, channels and virtual-time test utilities. Cranpose's workspace declares Rust 1.100. | Prototype stream collection using Compost's keyed, lifecycle-scoped tasks. Compare cancellation, backpressure, executor overlap and Rust version compatibility before adopting a dependency. [Manifest](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/coroflow/Cargo.toml) · [Exports](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/coroflow/src/lib.rs) |
| Platform services | The services crate depends on Cranpose Core internals and graphics. The file-picker source has a typed trait, a host registration seam and composition-local adapters. | Compare the transport and error model with Compost's plugin interfaces before porting individual services. [Manifest](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose-services/Cargo.toml) · [File picker source](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose-services/src/file_picker.rs) |
| Renderer | The wgpu and software renderers consume Cranpose UI, graphics, text and scene types. The wgpu manifest selects backends by target and the workspace uses a patched wgpu crate. | Measure a target-specific feature set using upstream wgpu first. Investigate browser GLSL templates and alternate compute passes as individual techniques. Prototype raster fallback across a narrow Compost scene contract. [wgpu manifest](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose-render/wgpu/Cargo.toml) · [Software renderer manifest](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose-render/pixels/Cargo.toml) · [Fork inventory](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/forks/README.md) |
| Accessibility and UI testing | Cranpose testing exports placed semantics and audit helpers through its app-shell and UI crates. AndroidX finds individual or multiple nodes through composable semantic matchers. | Reuse Compost's AccessKit-backed semantics and `UiTest` session. Compare matcher and synchronization behavior against Compose. Evaluate candidate accessibility audits and fixtures independently of Cranpose's runtime. [Cranpose exports](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose-testing/src/lib.rs) · [Compose semantics API](https://github.com/androidx/androidx/blob/f40868662ced629bbdf35a988e5a9d3a9606b76f/compose/ui/ui-test/src/commonMain/kotlin/androidx/compose/ui/test/SemanticsNodeInteractionsProvider.kt) |
| Cranpose IDEA | The descriptor registers preview and target actions and describes a private debug copy for previews. The pinned public tree has plugin metadata and resources. The IDE action implementation is absent from that tree. | Direct reuse of IDE action source is deferred pending access to that source. Review available Rust tooling and observe the preview protocol independently. Keep any Compost preview scratch space under the project target directory. [Pinned tree](https://github.com/samoylenkodmitry/cranpose-idea/tree/410e45ffb61b4bbf8b648d9b93cec6c2837c9f3e) · [Plugin descriptor](https://github.com/samoylenkodmitry/cranpose-idea/blob/410e45ffb61b4bbf8b648d9b93cec6c2837c9f3e/plugin/src/main/resources/META-INF/plugin.xml) |
| Animation | Cranpose exports decay, easing and transition primitives and its crate depends on Cranpose Core internals. Compost already owns a frame clock and spring motion. | Compare endpoint accuracy, velocity continuity and deterministic tests before considering isolated math or test ports. [Cranpose exports](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose-animation/src/lib.rs) · [Compost animation](../crates/compost-components/src/animation.rs) |

### Initial platform evidence

This table tracks manifest selections and host requirements. Mobile file-picker entries come from manifest notes and still require source and device verification. All runtime results remain unverified in this review.

| Platform | Cranpose wgpu backend in pinned manifest | Cranpose file-picker entry point | Cranpose accessibility bridge in source |
|---|---|---|---|
| Windows | DX12, static DXC, Naga IR | Desktop `rfd` dependency | AccessKit Windows subclassing adapter |
| macOS | Metal, Naga IR | Desktop `rfd` dependency | AccessKit macOS subclassing adapter |
| Linux | Vulkan, Naga IR, optional native GLES feature | Desktop `rfd` with XDG portal | AccessKit Unix adapter |
| Android | Vulkan, Naga IR | Host registration, SAF noted | JNI updates and callbacks for tree, focus, selection, text and actions |
| iOS | Metal, Naga IR | Host registration, UIDocumentPicker noted | UIKit accessibility elements, notifications and custom actions |
| WebAssembly/browser | WebGPU and WebGL compiled, optional GLSL templates | Web picker feature with browser file handles | DOM semantic mirror, live regions and named actions over a canvas |

Compost can compare Android action dispatch and the browser mirror against its existing semantic IDs and action handling. Exercise selection offsets and focus before importing broader platform code. [Desktop bridge](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose/src/desktop/accessibility.rs) · [Android bridge](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose/src/android/accessibility.rs) · [iOS bridge](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose/src/ios/accessibility.rs) · [Web bridge](https://github.com/samoylenkodmitry/Cranpose/blob/ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d/crates/cranpose/src/web/accessibility.rs)

The first acquisition slice is the browser fallback. Inventory Compost compute-dependent passes, select one reference control, and compare WebGPU with a WebGL2-compatible pass at equivalent output. Measure executable size independently from whether a configuration preserves GPU coverage. Mobile accessibility, additional service implementations, and IDE state preservation remain deferred pending their own pinned source inspections and tests.

## Windows executable size baseline

The December 13 Windows x64 gallery measured **76,552,704 bytes** with Rust 1.99.1 and `cargo build --release --locked -p example --bin example`. The table gives on-disk bytes for the same gallery before and after the component registration, session dispatch and macro changes. The final build also includes gallery layout corrections.

| Artifact or PE section | Before (bytes) | After (bytes) |
| --- | ---: | ---: |
| Windows executable | 87,614,464 | 76,552,704 |
| Machine code (`.text`) | 55,192,064 | 47,262,720 |
| Read-only data (`.rdata`) | 29,131,264 | 26,677,760 |
| Function table (`.pdata`) | 2,842,112 | 2,176,000 |

The linker emits separate copies of generic Rust functions when their concrete types differ. Compost now shares the registration and dispatch paths and emits one runtime representation for parameterless components. Each component retains its own identity and replay function. An earlier gallery asset inventory identified 11.46 MiB of unique embedded reference assets, including 89 PNGs and six fonts.

The standalone Material gallery HTML decreased from 37,692,330 to 30,029,487 bytes. Its decoded WebAssembly module decreased from 83,607,740 to 49,467,272 bytes, including a code section reduction from 34,751,457 to 23,447,067 bytes. The release drops the Wasm name section, applies Binaryen 132 with `-Oz`, and embeds a Brotli-compressed module with an offline fallback decoder. Scanning the module's initialized linear memory recovered the same 91 PNGs totaling 11,883,453 bytes, with an identical concatenated SHA-256 digest.

An empty desktop window linked against the preceding release build's resolved `compost-ui` libraries weighed **11.02 MiB** (11,558,400 bytes). The probe called `EntryPoint::new(|| ()).run_desktop()` and used `rustc -Copt-level=3 -Clto=thin -Ccodegen-units=16 -Cstrip=symbols` against those artifacts. It measured linked size only and excluded gallery controls and assets.

The generated Hello Compost starter linked against the before and after workspace libraries with the same compiler, flags, source and component package measured 17,228,288 and 17,017,856 bytes respectively. Its smaller component count yielded a 1.22% reduction, compared with 12.63% for the gallery.

Optimizing the example package for size (`opt-level = "s"`) reduced the Windows gallery from 76,552,704 to 65,249,792 bytes with the same source, features and assets. The machine-code section decreased from 47,262,720 to 36,908,032 bytes. This experiment used the normal optimization level for framework and dependency packages. These figures precede embedding the Windows Common Controls activation manifest.

The target is a 5 MB executable with all live gallery controls. Track the release gallery, gallery reference assets, and empty-window baseline independently. Compare equivalent workloads and total distributable sizes with Compose Multiplatform. Test renderer feature changes with the same Windows GPU and fallback coverage before selecting a size optimization.

Start size optimization once tab switching, slider dragging and scrolling each reach the 10× Compose minimum on both hardware and software renderers. Then pursue smaller binaries and further performance improvements in parallel. Measure a fresh basic-template release alongside the empty window and gallery. Attribute shipped bytes to linked code, dependency features and embedded assets, then check interaction performance and rendering coverage after each reduction.

## FerroUI rendering

FerroUI's Vello port describes a WebGL2 hybrid path and a CPU-backed Canvas 2D path. The hybrid renderer uploads CPU-generated images for effects its draw interface cannot express. Its browser fallback chooses the canvas context before creation. A canvas that has acquired a WebGL context needs replacement or another presentation surface to switch to Canvas 2D. Context loss remains an open problem in that design. [FerroUI Vello backend notes](https://github.com/wieslawsoltes/FerroUI/blob/30702f7a19d7579bd23b315c1e217128e43d0730/docs/porting/vello-backend.md)

For Compost, inventory registered pipelines that require compute or unavailable downlevel capabilities. Test a render-pass alternative for one representative effect and a CPU-generated texture for another. Use equivalent scenes to check screenshot fidelity, frame time, resource use and recovery when the browser drops the context. Keep the default GPU path in the comparison. Adopt techniques only once they address measured compatibility gaps.

FerroUI's runtime inspector is a candidate for a later developer-tooling review. Start with the handles and measurements exposed by Compost's headless and profiling facilities, then compare how an inspector captures selection, live tree updates and property metadata. [FerroUI source](https://github.com/wieslawsoltes/FerroUI)
