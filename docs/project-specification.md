# Compost — Project Specification and Initialization

## 1. Mission

Create **Compost**, a production-grade, native, reactive, declarative, cross-platform Rust UI framework, initially derived from Tessera.

**Compose Multiplatform is the primary and sole framework benchmark.**

Compost should achieve comparable or superior developer experience, application development capabilities, visual quality, platform coverage and production reliability while benefiting from Rust's native compilation, type safety and ecosystem.

### Reference projects

| Project | Role |
|---|---|
| Tessera | Initial implementation foundation and ongoing upstream reference |
| Compose Multiplatform | Primary architectural, functionality, ergonomics and quality benchmark |
| FerroUI | Supplementary source of potentially useful functionality and implementation ideas |

- Tessera: https://github.com/tessera-ui/tessera
- Tessera documentation: https://tessera-ui.github.io/guide/
- Compose Multiplatform: https://github.com/JetBrains/compose-multiplatform
- Jetpack Compose implementation: https://github.com/androidx/androidx
- FerroUI: https://github.com/wieslawsoltes/FerroUI

The objective is to close Tessera's gaps against Compose while preserving Tessera's advantages.

Investigate useful additional capabilities from FerroUI and other established frameworks when they address genuine Compost requirements. Do not pursue FerroUI feature parity or inherit its architecture.

Compose is a benchmark, not an instruction to reproduce its implementation details or limitations.

## 2. Project independence

Compost is an independent project derived from Tessera, not a conventionally synchronized Git fork.

Initialize Compost from the current appropriate Tessera upstream HEAD and record the exact source revision.

Compost must have its own:

- Git repository and development history.
- Package and crate identities.
- Public APIs and namespaces.
- CLI and development tooling.
- Documentation, examples and branding.
- Release lifecycle and versioning.
- Architectural decisions and roadmap.

Do not establish an automated upstream merge, rebase or synchronization pipeline.

We explicitly accept divergence from Tessera when it benefits Compost.

## 3. Upstream tracking

Tessera is actively developed. Compost should continue benefiting from relevant upstream improvements without being structurally coupled to upstream development.

Create a root-level `UPSTREAM.md` containing:

- Tessera repository URL.
- Upstream branch.
- Full commit SHA used to initialize Compost.
- Upstream version, if applicable.
- Import date.
- Most recently reviewed upstream commit SHA.
- Instructions for investigating and selectively incorporating subsequent upstream changes.

Keep the original import revision immutable.

When investigating upstream changes:

1. Fetch the latest Tessera source into an isolated temporary checkout.
2. Compare the last reviewed revision against the current upstream HEAD.
3. Investigate commits, diffs, architectural changes, bug fixes, performance improvements, dependency updates and new functionality.
4. Identify changes relevant to Compost.
5. Check whether equivalent functionality already exists.
6. Selectively port worthwhile changes, adapting them to Compost's naming and architecture.
7. Test imported changes.
8. Record adopted, rejected and deferred changes with their upstream commit references.
9. Update the last reviewed revision.

Never blindly merge upstream changes or overwrite Compost-specific improvements.

Preserve deferred changes in an explicit backlog so that advancing the reviewed revision does not cause them to be forgotten.

Maintain source provenance and attribution for imported changes.

## 4. Aggressive rebranding

Rename Tessera to Compost throughout the entire project.

This includes:

- Crate and Cargo package names.
- Rust modules and namespaces.
- Types, traits, functions and constants.
- Procedural macros and generated code.
- Attributes.
- Environment variables.
- CLI commands and binaries.
- Configuration files.
- Directory and file names.
- Platform-specific application hosts.
- Generated application templates.
- Documentation and code examples.
- Website branding.
- Build scripts.
- CI workflows.
- Tests and fixtures.
- Application identifiers.

Expected naming conventions:

| Original | Compost |
|---|---|
| `tessera` | `compost` |
| `tessera_*` | `compost_*` |
| `tessera-*` | `compost-*` |
| `Tessera*` | `Compost*` |
| `TESSERA_*` | `COMPOST_*` |
| `#[tessera]` | `#[compost]` |
| `cargo tessera` | `cargo compost` |

Inspect the actual workspace before establishing final package names.

Verify crate-name availability before publishing. The framework identity is Compost regardless of whether the standalone `compost` package name is available.

Do not retain legacy Tessera aliases or compatibility APIs.

Preserve all applicable copyright, license, attribution and provenance information.

After rebranding, search the entire repository case-insensitively for residual Tessera references. Remaining references should be intentional and limited to provenance, licensing, upstream tracking or genuine external references.

## 5. Non-negotiable architectural requirements

### Language and developer experience

- Rust-first implementation.
- All application UI authored using ordinary, idiomatic Rust.
- Declarative, composable, function-based UI.
- Fluent builders providing named configuration and sensible defaults.
- Children and nested content specified after configuration.
- No mandatory custom UI DSL.
- No separately authored UI markup language.
- No HTML, CSS, DOM or WebView as the visual UI implementation.
- No mandatory custom IDE grammar or language plugin.
- Excellent IntelliJ IDEA and RustRover compatibility.
- Standard autocomplete, type inference, navigation, refactoring and formatting.
- Procedural macros must preserve ordinary Rust syntax and integrate reliably with standard tooling.
- Framework-specific semantic violations should produce actionable diagnostics as early as possible.

### Reactive architecture

- Automatic observable state.
- Automatic dependency tracking.
- Automatic invalidation and recomposition.
- Persistent component-local state.
- Shared observable state.
- Derived state.
- Lifecycle-scoped asynchronous effects.
- No mandatory reducers or message-driven state architecture.
- No manually managed subscriptions.
- No manually triggered redraws or invalidation.
- No unnecessary state-handle cloning.
- Efficient updates without unnecessary allocation or copying.

Target application ergonomics should resemble:

```rust
#[compost]
fn counter() {
    let mut count = remember(|| 0);
    let doubled = count.get() * 2;

    column().children(move || {
        text(format!("Count: {}", count.get()));
        text(format!("Doubled: {doubled}"));

        button()
            .on_click(move || count += 1)
            .child(|| text("Increment"));

        button()
            .on_click(move || count.set(0))
            .child(|| text("Reset"));
    });
}
```

This is a target API illustration, not a claim that the initial implementation already supports every operation shown.

Compose's ergonomics should be reproduced where appropriate through idiomatic Rust, rather than by attempting to imitate Kotlin syntax artificially.

### Mandatory platforms

All six platforms are first-class targets:

- Windows
- macOS
- Linux
- Android
- iOS
- WebAssembly/browser

Applications should share one UI implementation across all platforms.

Platform-specific infrastructure belongs inside the framework and its integration packages, not scattered throughout application components.

### Rendering

- Preserve Tessera's Skia-independent GPU rendering architecture.
- No mandatory Skia dependency.
- No JVM dependency.
- No WebView dependency.
- Hardware-accelerated rendering.
- On-demand rendering when the application is idle.
- Smooth animation and predictable frame pacing.
- Correct fractional-DPI rendering.
- Consistent typography and antialiasing.
- Correct clipping, focus, hover, selection and interaction states.
- Graceful degradation on less capable hardware.
- Consistently polished default controls.

Compose's known desktop rendering limitations, particularly on Windows, must not become accepted limitations of Compost.

The objective is comparable or better rendering quality and reliability, not reproducing Compose's rendering architecture.

### Engineering quality

- Prefer established, proven libraries over experimental or fashionable alternatives.
- Avoid reinventing infrastructure unnecessarily.
- Maintain clean, readable, idiomatic Rust.
- Strong type safety.
- Clear ownership and lifetime semantics.
- Modular, reusable implementation.
- Minimal unnecessary abstraction.
- Avoid architectural overengineering.
- Avoid duplicated logic.
- Minimize unnecessary dependencies.
- Keep specialized features outside the core runtime where practical.
- Prioritize maintainability and long-term sustainability.

## 6. Capability assessment methodology

Conduct a comprehensive source-level assessment of Compost against Compose Multiplatform.

Investigate Compose's actual APIs, implementation, tooling, platform support and application development capabilities.

For each capability, classify Compost's implementation as:

- Implemented.
- Partially implemented.
- Missing.
- Defective.
- Unverified.
- Not applicable.

Assess API ergonomics, implementation quality, platform coverage and production readiness independently.

A capability may exist but still require substantial improvement to reach Compose-level developer experience or reliability.

Do not duplicate existing functionality.

Do not assume that Compose functionality available on Android is automatically available on every Compose Multiplatform target.

Where Compose has limitations, evaluate whether Compost can improve upon them.

Investigate FerroUI and other frameworks selectively for useful additional capabilities, implementation techniques and solutions to known problems.

Do not use FerroUI's complete feature set as a requirements checklist.

## 7. Initial capability roadmap

The following is an initial investigation and implementation backlog derived from the desired project direction.

Verify every item against the actual source before implementing it.

### P0 — Rendering and platform compatibility

Achieve production-grade rendering across all six mandatory platforms.

- WebGPU as the preferred browser rendering path.
- WebGL2 fallback when WebGPU is unavailable.
- Investigate native and browser software-rendering fallbacks.
- Runtime GPU capability detection.
- Graceful handling of adapter initialization failures and GPU device loss.
- Alternative implementations for compute-dependent rendering operations on restricted backends.
- Consistent built-in widget behavior across supported rendering backends.
- Physical-device testing across all mandatory platforms.
- Windows GPU compatibility and frame-pacing validation.
- Linux X11 and Wayland validation.
- Mobile lifecycle, suspension, resumption and renderer recreation.
- Browser compatibility and input validation.

FerroUI's rendering fallback implementations are useful references for this work.

WebGL2 does not support compute shaders. Do not assume that enabling wgpu's OpenGL backend alone solves compatibility.

Investigate the existing render contracts and design the smallest sustainable abstraction necessary to support fallback rendering.

Do not sacrifice the quality or performance of the primary GPU rendering path.

### P0 — Accessibility and internationalization

- Android TalkBack integration.
- Browser accessibility integration.
- Complete native accessibility bridges.
- Real screen-reader compatibility testing.
- Semantic tree correctness.
- Accessible focus management and keyboard navigation.
- High-contrast rendering.
- System font scaling and scalable typography.
- Bidirectional text and RTL layouts.
- Unicode, CJK, emoji and complex-script shaping.
- Correct IME composition.
- Accessible text editing.
- Mobile application state restoration.
- Browser URL routing, history and navigation restoration.

An accessibility-only DOM bridge is acceptable for browser accessibility. The visual UI must remain independently rendered.

### P0 — IDE integration and production engineering

- Validate procedural macro expansion in IntelliJ IDEA and RustRover.
- Validate autocomplete, navigation, type inference and rename refactoring.
- Integrate component semantic diagnostics with standard development tooling.
- Establish reproducible builds.
- Establish a public API compatibility and deprecation policy.
- Establish comprehensive CI across supported platforms.
- Automated functional and visual regression tests.
- Performance regression benchmarks.
- Dependency auditing and security update procedures.
- Explicit production-readiness acceptance criteria.

### P1 — Reactive state and component ergonomics

Achieve Compose-level state management and component authoring ergonomics.

- Arithmetic operator forwarding for reactive state where appropriate.
- Ergonomic observable collections.
- Memoized derived state.
- Dependency-tracked effects.
- Async stream-to-state adapters.
- Observable state-to-stream adapters.
- Saveable and restorable state.
- Improved component configuration and generated builders.
- Reduce unnecessary framework-specific execution restrictions.

Additionally investigate:

- Optional fine-grained reactive property bindings.
- Component error boundaries.
- First-class or deferred component descriptions.
- Transactional state updates.

Introduce these additional mechanisms only if they provide meaningful benefits over the existing architecture.

Preserve automatic invalidation and avoid introducing unsafe mutation, implicit cloning or unnecessary runtime overhead merely for syntactic convenience.

Do not introduce a mandatory alternative component DSL.

### P1 — Declarative animation

Achieve Compose-level animation ergonomics.

- Animate observable values.
- Animated visibility with enter and exit transitions.
- Animated content replacement.
- Automatic content-size transitions.
- Crossfade.
- Coordinated multi-property transitions.
- Lazy-list insertion, removal and movement animations.
- Spring and easing abstractions.
- Interruptible and reversible animations.
- Deterministic animation testing.
- Reusable transition specifications.
- Shared-element transitions.
- Predictive layout animations.

Application developers should not need to implement frame loops, timing calculations, cancellation and visibility lifecycles for ordinary animations.

### P1 — Adaptive layouts and navigation

- Window size classes.
- Responsive layout primitives.
- Adaptive navigation scaffolds.
- List/detail layouts.
- Supporting-pane layouts.
- Resizable multi-pane layouts.
- State preservation across responsive layout changes.
- Typed navigation.
- Deep links.
- Browser history synchronization.
- Navigation state serialization and restoration.
- Lifecycle-scoped models.
- Native back navigation.
- Navigation transitions.
- Deferred subcomposition where necessary.
- Movable stateful content where necessary.

Reuse Tessera's existing navigation infrastructure where suitable.

### P1 — Developer tooling

Achieve Compose-level developer experience.

- State-preserving hot reload.
- Component previews.
- Interactive previews.
- Multiple viewport and theme preview configurations.
- Live component tree inspector.
- Layout bounds inspection.
- State dependency inspection.
- Live property inspection.
- Recomposition tracing.
- Event tracing.
- Rendering and performance diagnostics.

Reuse the actual framework runtime and renderer for previews and inspection.

Avoid maintaining a separate, behaviorally inconsistent preview implementation.

FerroUI's runtime inspection tools may provide additional useful implementation references.

### P1 — Foundational application functionality

Provide the functionality necessary to build substantial cross-platform applications.

- Complete Material 3 Expressive component library.
- Correct component interaction states.
- Comprehensive layout and scrolling primitives.
- Efficient virtualized collections.
- Styled text spans and inline content.
- Advanced text editing.
- Native file and folder dialogs.
- Declarative multiple-window support.
- Modal window ownership.
- Native application menus.
- OS-level drag and drop.
- Rich clipboard formats.
- Native view interoperability.
- Autofill and password manager integration.
- Linux desktop portal integration.
- Localization and resource management.
- System tray integration where supported.
- Desktop notifications.

Assess Compose's equivalent APIs and developer experience where available.

Use established Rust libraries for platform functionality rather than implementing everything internally.

### P2 — Useful additional capabilities

Investigate features that may provide value beyond Compose's standard functionality.

FerroUI is a particularly useful reference for some of these capabilities.

Potential additions include:

- Editable, sortable and filterable data grids.
- Hierarchical data grids.
- Tree views.
- Resizable table columns.
- Split-pane layouts.
- Docking workspaces.
- Draggable and reorderable tabs.
- Advanced rich text editing.
- Code editor components.
- Charting.
- Color pickers.
- Property inspectors.
- Camera and media playback.
- Native platform visual materials.
- WinUI 3 design system.
- Apple HIG design system.
- Unopinionated component primitives.
- Advanced renderer extensibility.
- Native rendering backends where justified.

These are candidates, not mandatory feature-parity requirements.

Evaluate each capability according to:

- Actual application requirements.
- Developer experience benefit.
- Cross-platform applicability.
- Existing ecosystem solutions.
- Implementation complexity.
- Performance implications.
- Maintenance cost.

Preserve Material 3 Expressive as a first-class design system.

Implement specialized functionality in independent crates where practical.

### P3 — Specialized extensions

Consider only when justified by actual application requirements:

- Direct2D or other additional native rendering backends.
- Framebuffer and DRM support.
- Remote headless rendering.
- VNC integration.
- Digital ink.
- Interactive 3D viewports.
- Ribbon controls.
- Advanced native application hosting.

Do not expand the project merely because FerroUI or another framework implements these capabilities.

## 8. What not to inherit

Do not reproduce architectures merely because a reference framework uses them.

Avoid:

- XAML.
- RSX or equivalent custom macro grammars.
- Mandatory MVVM.
- Reflection-based property systems.
- Mandatory message-driven state management.
- Mandatory Skia.
- JVM/AWT integration.
- Unnecessary compatibility layers.
- Multiple rendering backends without a concrete compatibility or performance benefit.
- Legacy architecture carried forward solely for historical compatibility.

Compost should provide Compose-level developer experience through an idiomatic, maintainable Rust architecture.

FerroUI is not an architectural target.

## 9. Production acceptance criteria

A capability is not production-ready merely because it compiles or appears in a demonstration.

Validate:

| Area | Acceptance criteria |
|---|---|
| Platform support | All six platforms compile and execute correctly |
| Rendering | No flickering, clipping defects or broken rendering states |
| Animation | Predictable frame pacing at supported refresh rates |
| Idle behavior | No unnecessary rendering or frame wakeups |
| Window resizing | Responsive, stable rendering without visual corruption |
| Typography | Correct shaping, scaling and antialiasing |
| Input | Correct keyboard, mouse, touch and IME behavior |
| Accessibility | Verified real screen-reader behavior |
| State | Correct lifecycle, restoration and dependency tracking |
| IDE | Verified completion, navigation and refactoring |
| Memory | No demonstrated leaks or unnecessary resource retention |
| Performance | Reproducible benchmarks and regression thresholds |
| Visual quality | Screenshot regression coverage for built-in controls |
| API stability | Explicit compatibility and migration policies |

Use physical hardware for final validation. Emulator, simulator and virtual-machine results are supplementary evidence, not substitutes.

Create substantial reference applications that exercise realistic application complexity, not just counters and isolated widget galleries.

Compare equivalent Compost and Compose applications where practical.

Evaluate:

- Application code complexity.
- Developer ergonomics.
- Build times.
- Startup times.
- Binary and distribution sizes.
- Memory usage.
- Idle CPU and GPU utilization.
- Input latency.
- Frame pacing.
- Scrolling performance.
- Animation performance.
- Window resizing.
- Visual quality.

Use equivalent workloads and reproducible test conditions.

Do not make unsupported performance superiority claims.

## 10. Repository documentation

Create and maintain:

| File | Purpose |
|---|---|
| `README.md` | Project identity, purpose, architecture, current status and usage |
| `AGENTS.md` | Permanent engineering instructions and architectural constraints |
| `UPSTREAM.md` | Tessera revision tracking and upstream review procedure |
| `ROADMAP.md` | Prioritized implementation backlog |
| `docs/architecture.md` | Architecture, subsystem boundaries and major design decisions |
| `docs/compose-parity.md` | Detailed capability and ergonomics comparison against Compose |
| `docs/research.md` | Findings and useful ideas from FerroUI and other frameworks |
| `docs/testing.md` | Testing strategy, supported environments and acceptance criteria |
| `CHANGELOG.md` | Compost release history |

Use these files as durable project context for subsequent coding sessions.

The Compose parity assessment must distinguish verified implementation from claims, assumptions and proposed functionality.

Research findings from FerroUI and other frameworks must remain separate from mandatory Compose parity requirements.

Keep documentation synchronized with the implementation.

## 11. Initial execution plan

For this initial task:

1. Inspect the current workspace and preserve existing user changes.
2. Obtain the latest appropriate Tessera upstream revision.
3. Record its exact commit SHA, version, branch and license.
4. Inspect the workspace architecture, packages, dependencies, macros, rendering infrastructure, platform integrations and tooling.
5. Establish the original build and test baseline.
6. Initialize Compost as an independent project.
7. Perform the complete rebranding.
8. Update package dependencies, macro-generated references, CLI commands, build scripts, examples and documentation.
9. Verify that no unintended Tessera branding remains.
10. Compile, format, lint and test the rebranded workspace.
11. Verify that existing demonstrations still work.
12. Establish the upstream tracking documentation.
13. Conduct an initial source-level capability assessment against Compose.
14. Investigate useful additional capabilities from FerroUI, particularly rendering fallbacks.
15. Create a prioritized, actionable implementation backlog.
16. Document architectural risks, unresolved failures and platform validation limitations.

Make actual repository changes. Do not merely produce an implementation plan.

Do not attempt to implement the entire roadmap during initialization. Establish a clean, working, reproducible foundation first.

Separate the initial import, rebranding and subsequent functional improvements into independently reviewable commits.

Do not introduce speculative architectural rewrites before understanding the existing implementation.

Do not publish packages, push to a remote repository or perform destructive Git operations without explicit authorization.

## 12. Working principles

For every subsequent implementation task:

- Investigate before modifying.
- Verify assumptions against source code.
- Prefer existing infrastructure.
- Fix root causes rather than symptoms.
- Make the smallest coherent architectural change.
- Add appropriate regression tests.
- Preserve established functionality.
- Validate all affected targets where tooling permits.
- Update relevant documentation.
- Report actual results, failures, limitations and unverified assumptions.
- Never claim successful builds or tests that were not executed.
- Never mark roadmap items complete based solely on API stubs or superficial implementations.
- Do not confuse feature quantity with framework quality.
- Do not pursue functionality without a meaningful architectural or application-level justification.

## 13. Guiding principle

**Compost should become the production-grade, native Rust alternative to Compose Multiplatform, matching or exceeding its developer experience, functionality, visual quality and reliability.**

Tessera provides the initial implementation.

Compose defines the benchmark.

FerroUI and other frameworks provide additional ideas where useful.

Compost defines its own architecture, identity and future.

Begin with repository inspection and initialization.