# Roadmap

Compose Multiplatform is the benchmark for developer experience and application capability. See [the initial capability assessment](docs/compose-parity.md), [engineering and platform acceptance](docs/testing.md), and [supplementary research](docs/research.md).

The [specification update](docs/project-specification-update.md) defines the acquisition priorities and acceptance criteria for this roadmap.

| Priority | Work | Evidence needed |
|---|---|---|
| P0 | Exercise Windows, macOS, Linux, Android, iOS and browser hosts. Cover resize, idle, frame pacing, fractional DPI, suspend/resume and device loss. | Build and run logs, frame traces and hardware/browser matrix. Include X11 and Wayland. |
| P0 | Inventory compute-dependent passes and extension contracts. Prototype WebGL2 alternatives for clipping, effects and representative built-in controls. Investigate software presentation separately. | Reproducible browser runs with WebGPU enabled and disabled, image comparisons, recovery results and measured costs. |
| P0 | Verify native semantics and IME. Exercise TalkBack and desktop screen readers. Audit the browser semantic tree, focus and screen-reader bridge. Test RTL, complex scripts, CJK, emoji and system font scale. | Recorded input, focus and announcement behavior on each applicable platform. |
| P0 | Verify RustRover and IntelliJ expansion, navigation, refactoring and diagnostics. Establish API compatibility policy, stable CI checks and functional, visual and performance regression gates. | Checked toolchain versions, published criteria and CI failure signals. |
| P0 | Establish release size baselines for an empty native window, a gallery with all live controls, and a comparable Compose Multiplatform workload. Measure embedded reference media separately. Investigate platform-specific renderer features while preserving required backends. | Reproducible build commands, resolved features, executable and total distribution sizes, and before-and-after renderer regression checks. |
| P0 | Match the HALP desktop workflows using the same Kotlin composable trees, static fixtures, and input sequences. Measure tab re-entry and steady-state slider drags in equivalent release builds. | Exact RGB comparisons, time-resolved UI interaction traces, frame work and wall-time measurements against Compose Multiplatform. The HALP performance target is at least 10× on the matched workloads. |
| P0 | Compare Cranpose and FerroUI browser and accessibility implementations with the current renderer and AccessKit bridges. | Pinned source paths, six-platform capability evidence, relevant licenses, existing tests and an isolated port candidate. |
| P1 | Compare tracked state and async lifecycles against derived state, snapshot collections, saveable state and stream adapters. Evaluate arithmetic forwarding with ownership and mutation semantics. | Equivalent counter, stream, cancellation and restoration examples. |
| P1 | Audit transitions and Material 3 Expressive controls. Fill verified gaps across reversible transitions, animated content, lazy-list changes, shared elements and deterministic animation testing. | Interaction and appearance matrix across themes, scales and input modes. |
| P1 | Add missing adaptive layout and navigation support after auditing shard routing. Exercise deep links, browser history, mobile back, model scopes and state restoration. | Shared list/detail reference flow with resize, navigation and restart tests. |
| P1 | Compare CLI development loop with Compose previews, inspection, tracing and state-preserving hot reload. Reuse the production renderer. | Measured edit-to-preview latency and a state retention demo. |
| P1 | Audit platform services and application features, including multiple windows, menus, dialogs, drag and drop, clipboard, interop, autofill, portals, notifications and tray. | Substantial reference applications sharing Rust UI across targets. |
| P1 | Compare CoroFlow, Cranpose testing helpers, and Cranpose IDEA with Compost's existing runtime, test API and CLI. | Dependency and license review, verified integration boundaries, and a focused regression scenario for each reusable candidate. |
| P2 | Consider data grids, docking, tree views, editors, media, charting, alternative themes and native visuals when reference apps justify them. | Concrete workload, platform fit and estimated maintenance cost. |
| P3 | Consider specialized backends, framebuffer, remote rendering, ink and 3D only for demonstrated application needs. | Compatibility or performance evidence and an ownership plan. |
