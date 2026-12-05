# Roadmap

Compose Multiplatform is the benchmark for developer experience and application capability. See [the initial capability assessment](docs/compose-parity.md), [engineering and platform acceptance](docs/testing.md), and [supplementary research](docs/research.md).

| Priority | Work | Evidence needed |
|---|---|---|
| P0 | Exercise Windows, macOS, Linux, Android, iOS and browser hosts. Cover resize, idle, frame pacing, fractional DPI, suspend/resume and device loss. | Build and run logs, frame traces and hardware/browser matrix. Include X11 and Wayland. |
| P0 | Inventory compute-dependent passes and extension contracts. Prototype WebGL2 alternatives for clipping, effects and representative built-in controls. Investigate software presentation separately. | Reproducible browser runs with WebGPU enabled and disabled, image comparisons, recovery results and measured costs. |
| P0 | Verify native semantics and IME. Exercise TalkBack and desktop screen readers. Audit the browser semantic tree, focus and screen-reader bridge. Test RTL, complex scripts, CJK, emoji and system font scale. | Recorded input, focus and announcement behavior on each applicable platform. |
| P0 | Verify RustRover and IntelliJ expansion, navigation, refactoring and diagnostics. Establish API compatibility policy, stable CI checks and functional, visual and performance regression gates. | Checked toolchain versions, published criteria and CI failure signals. |
| P1 | Compare tracked state and async lifecycles against derived state, snapshot collections, saveable state and stream adapters. Evaluate arithmetic forwarding with ownership and mutation semantics. | Equivalent counter, stream, cancellation and restoration examples. |
| P1 | Audit transitions and Material 3 Expressive controls. Fill verified gaps across reversible transitions, animated content, lazy-list changes, shared elements and deterministic animation testing. | Interaction and appearance matrix across themes, scales and input modes. |
| P1 | Add missing adaptive layout and navigation support after auditing shard routing. Exercise deep links, browser history, mobile back, model scopes and state restoration. | Shared list/detail reference flow with resize, navigation and restart tests. |
| P1 | Compare CLI development loop with Compose previews, inspection, tracing and state-preserving hot reload. Reuse the production renderer. | Measured edit-to-preview latency and a state retention demo. |
| P1 | Audit platform services and application features, including multiple windows, menus, dialogs, drag and drop, clipboard, interop, autofill, portals, notifications and tray. | Substantial reference applications sharing Rust UI across targets. |
| P2 | Consider data grids, docking, tree views, editors, media, charting, alternative themes and native visuals when reference apps justify them. | Concrete workload, platform fit and estimated maintenance cost. |
| P3 | Consider specialized backends, framebuffer, remote rendering, ink and 3D only for demonstrated application needs. | Compatibility or performance evidence and an ownership plan. |
