# Compost — Project Specification Update

## 1. Project direction

The existing project direction remains unchanged:

- **Compost** is an independent Rust UI framework initially derived from Tessera, with aggressive rebranding and independent development.
- **Compose Multiplatform** is the sole framework benchmark for functionality, developer experience, architecture, visual quality and production reliability.
- **Tessera** remains the implementation foundation.
- **Cranpose** and **FerroUI** are supplementary sources of useful implementations, infrastructure and engineering techniques.

Do not pursue feature parity with Cranpose or FerroUI.

Do not replace Tessera's component architecture with Cranpose's architecture.

Preserve and improve Tessera's key advantages:

- Idiomatic Rust component builders.
- Named configuration through builder methods.
- Sensible default arguments.
- Children specified after configuration.
- Automatic reactive state management.
- Material 3 Expressive as a first-class, comprehensive design system.
- Skia-independent rendering.
- Standard Rust syntax and excellent IDE compatibility.

Material 3 Expressive is a core project requirement, not an optional secondary theme.

Bare-metal and MCU support is explicitly out of scope for now. Do not undertake `no_std` migrations or embedded-specific architectural changes.

The six mandatory platforms remain Windows, macOS, Linux, Android, iOS and WASM/browser.

## 2. Additional source repositories

Add the following repositories to the project's research and upstream tracking infrastructure:

| Project | Repository | Purpose |
|---|---|---|
| Tessera | https://github.com/tessera-ui/tessera | Original implementation and ongoing upstream improvements |
| Cranpose | https://github.com/samoylenkodmitry/Cranpose | Reusable infrastructure, platform integration, rendering, accessibility and performance engineering |
| Cranpose IDEA | https://github.com/samoylenkodmitry/cranpose-idea | IDE integration, previews, inspection and hot reload |
| FerroUI | https://github.com/wieslawsoltes/FerroUI | Supplementary rendering, platform and component implementations |
| Compose Multiplatform | https://github.com/JetBrains/compose-multiplatform | Primary benchmark |
| AndroidX Compose | https://github.com/androidx/androidx | Compose API and implementation reference |

Inspect actual repository contents, dependency manifests, licenses and current revisions.

Do not rely exclusively on README claims or previously generated assessments.

## 3. Source acquisition policy

Compost should actively reuse suitable permissively licensed source code rather than unnecessarily reimplementing existing functionality.

Permitted approaches include:

- Adopting independent, established dependencies.
- Extracting reusable modules.
- Copying and adapting licensed source implementations.
- Porting algorithms and platform integrations.
- Porting regression tests and benchmarks.
- Adapting development tooling.
- Reimplementing public APIs over existing internal infrastructure where necessary.

Choose the approach that produces the cleanest, most maintainable implementation.

Verify licensing at the repository, crate and imported-file level. Preserve applicable copyright, license, attribution and provenance information.

Do not introduce a dependency on an entire competing UI framework merely to acquire one subsystem.

Do not import Cranpose's composition runtime, positional component API or Liquid Glass component architecture as mandatory Compost infrastructure.

All acquired functionality must integrate naturally with Compost's existing architecture, naming conventions, reactive state and lifecycle mechanisms.

## 4. Upstream and source tracking

Extend `UPSTREAM.md` to track source repositories independently.

For each repository, record:

- Repository URL.
- Relevant branch.
- Role in Compost.
- Initial inspected or imported commit SHA.
- Most recently reviewed commit SHA.
- Review date.
- Relevant license.
- Significant imported changes.
- Deferred acquisition candidates.

For Tessera, preserve the original import SHA permanently.

For Compose, record the reference release or commit used for capability assessments.

When reviewing a source repository:

1. Fetch its current source into an isolated checkout.
2. Compare the last reviewed revision against the current upstream revision.
3. Investigate relevant changes.
4. Identify useful functionality, bug fixes, dependency updates, performance improvements and regression tests.
5. Check whether equivalent functionality already exists in Compost.
6. Selectively adopt worthwhile changes.
7. Record adopted, rejected and deferred changes.
8. Update the reviewed revision only after the investigation is complete.

Do not automatically merge or rebase any source repository into Compost.

Maintain `THIRD_PARTY.md` for imported source provenance, including:

- Original repository.
- Original commit SHA.
- Original source paths.
- Corresponding Compost source paths.
- Applicable licenses and copyright notices.
- Significant modifications.

Maintain `docs/research.md` for investigated implementations, acquisition candidates, rejected alternatives and architectural decisions.

Advancing a reviewed revision must not cause deferred improvements to be forgotten.

## 5. Cranpose acquisition audit

Perform a source-level audit of Cranpose's reusable subsystems.

For each candidate, establish:

- Existing functionality.
- Implementation quality.
- Dependency requirements.
- Coupling to Cranpose's runtime.
- Supported platforms.
- Known limitations.
- Existing regression coverage.
- Integration effort.
- Expected maintenance burden.
- Whether Compost already provides equivalent functionality.
- Recommended acquisition approach.

Distinguish verified functionality from documentation claims and architectural assumptions.

### 5.1 CoroFlow and asynchronous application architecture

Source:

https://github.com/samoylenkodmitry/Cranpose/tree/main/crates/coroflow

Investigate CoroFlow as a potentially reusable, UI-independent implementation of Kotlin-style coroutines and reactive streams.

Relevant functionality includes:

- Structured concurrency.
- Coroutine scopes.
- Cancellation propagation.
- Flow.
- StateFlow.
- SharedFlow.
- Channels.
- Reactive stream operators.
- Debouncing and throttling.
- Combining streams.
- Latest-value cancellation.
- Async synchronization primitives.
- Deterministic coroutine testing.
- Virtual-time testing.

Evaluate compatibility across all six mandatory platforms.

Pay particular attention to:

- WASM event-loop execution.
- Native background execution.
- Single-threaded browser execution.
- `Send` and non-`Send` futures.
- Executor customization.
- Timer behavior.
- Cancellation correctness.
- Mobile lifecycle integration.
- Error propagation.
- Resource cleanup.
- Memory usage.

Do not assume native thread-pool behavior is available on WASM.

Compare CoroFlow against established Rust async libraries and Tessera's existing asynchronous infrastructure.

Avoid introducing competing executors or redundant scheduling systems.

Prefer integrating useful stream abstractions with the existing Compost runtime and dispatchers rather than replacing working infrastructure without justification.

The desired Compose-equivalent application ergonomics should include lifecycle-aware state collection, conceptually:

```rust
#[compost]
fn search_screen(model: SearchModel) {
    let results = collect_as_state(model.results());

    column().children(move || {
        for result in results.get() {
            text(result.title);
        }
    });
}
```

The API above is illustrative. Establish the final API after inspecting existing state and lifecycle mechanisms.

CoroFlow is an evaluation candidate, not an automatically approved dependency.

### 5.2 Cross-platform services

Source:

https://github.com/samoylenkodmitry/Cranpose/tree/main/crates/cranpose-services

Investigate Cranpose's platform service implementations and selectively acquire useful functionality.

This is a high-value acquisition workstream.

Potential service categories:

| Category | Functionality |
|---|---|
| Storage | File and folder dialogs, persistent preferences, saveable state, storage information |
| Application | Lifecycle, URI handling, sharing, system theme, localization |
| Accessibility | Assistive technology integration and platform accessibility information |
| Input | Native keyboard integration, IME, clipboard, haptics |
| Media | Audio, video, camera, image loading and caching |
| Device | Device information, power information, network status |
| Security | Biometric authentication and appropriate secure storage integration |
| System | Notifications, native system integrations |

Prioritize fundamental application services over specialized device functionality.

For each service, create a platform capability matrix covering:

- Windows.
- macOS.
- Linux.
- Android.
- iOS.
- WASM.

Distinguish fully implemented, partial, unsupported, unavailable and unverified behavior.

Do not claim universal support merely because a portable interface exists.

Platform-specific limitations should be represented through explicit capability detection and appropriate typed errors.

Use feature-gated dependencies where appropriate.

Prefer established libraries such as existing native dialog, platform binding, HTTP, image decoding and media libraries.

Extract suitable implementations from Cranpose while replacing Cranpose-specific runtime, graphics and composition dependencies with Compost equivalents.

Avoid introducing unnecessary coupling between platform services and the UI runtime.

A dedicated `compost-services` crate, potentially with modular service packages, is a candidate architecture. Determine the actual package boundaries based on implementation requirements.

### 5.3 Accessibility

Treat accessibility as a P0 production requirement.

Investigate Cranpose's accessibility implementations and platform integration.

Potential acquisitions include:

- Android TalkBack integration.
- Browser accessibility mirrors.
- Semantic role mappings.
- Accessible focus synchronization.
- Screen-reader action dispatch.
- Accessible text editing.
- Text selection and caret manipulation.
- UTF-8/UTF-16 text offset conversion.
- Accessible scrolling.
- Slider and range-value manipulation.
- Dialog semantics.
- Expand/collapse actions.
- Custom accessibility actions.
- VoiceOver integration.

Preserve Tessera's existing semantic and AccessKit architecture where appropriate.

Extend existing semantics instead of constructing a competing accessibility tree.

The architectural objective is a coherent semantic model serving:

- Native accessibility.
- Browser accessibility.
- Semantic UI testing.
- Runtime inspection.
- Application automation.

An invisible browser accessibility DOM is acceptable. The visual UI must remain independently rendered.

Do not replace Compost's rendering architecture with HTML or DOM-based UI.

Validate against actual assistive technologies, including TalkBack, VoiceOver, Narrator, NVDA and Orca where applicable.

Compilation and semantic tree generation alone are not sufficient acceptance criteria.

### 5.4 Rendering compatibility

Sources:

- https://github.com/samoylenkodmitry/Cranpose/tree/main/crates/cranpose-render/wgpu
- https://github.com/samoylenkodmitry/Cranpose/tree/main/crates/cranpose-render/pixels
- https://github.com/wieslawsoltes/FerroUI

Investigate existing Cranpose and FerroUI implementations for:

- WebGPU initialization.
- WebGL2 fallback.
- GPU capability detection.
- Shader portability.
- WGSL-to-GLSL compatibility.
- Texture format compatibility.
- Alternative rendering pipelines.
- Software rasterization.
- Headless rendering.
- GPU device-loss recovery.
- Renderer recreation.

WebGL2 fallback remains a mandatory Compost requirement.

Do not assume enabling wgpu's WebGL backend is sufficient.

WebGL2 does not support compute shaders. Identify Tessera rendering operations that depend on compute capabilities and implement suitable fallback paths.

Preserve the primary wgpu rendering architecture.

Do not import an entire competing renderer without establishing a concrete technical justification.

The rendering implementation must remain invisible to ordinary application code.

The same components and application state must operate correctly across supported rendering backends.

Software rendering remains a desirable compatibility and reliability capability. Evaluate Cranpose and FerroUI implementations before choosing an architecture.

### 5.5 Rendering optimization and performance engineering

Performance engineering must be a permanent project workstream, not a final optimization phase.

Investigate Cranpose's rendering optimizations, benchmark infrastructure and relevant dependency patches.

Relevant areas include:

- Shader compilation caching.
- GPU pipeline caching.
- First-use shader compilation stutter.
- GPU resource reuse.
- Texture allocation and upload behavior.
- CPU/GPU synchronization.
- Vulkan synchronization overhead.
- Render batching.
- Draw call reduction.
- Rendering parallelism.
- Frame scheduling.
- Presentation timing.
- Dirty-region rendering where appropriate.
- Idle rendering behavior.
- Allocation tracking.
- Memory retention.
- Recomposition performance.
- Layout performance.
- Text rendering performance.
- Startup time.
- Binary and distribution size.

Inspect Cranpose's wgpu modifications:

https://github.com/samoylenkodmitry/Cranpose/blob/main/forks/README.md

Determine whether the underlying issues also affect Compost.

Prefer upstream fixes and established dependency releases over maintaining unnecessary dependency forks.

Do not import performance patches merely because they improved a different framework or workload.

Every substantial optimization must have:

1. A reproducible baseline.
2. A documented performance problem.
3. An isolated implementation change.
4. Before/after measurements.
5. Correctness regression coverage.
6. Validation on relevant platforms and rendering backends.

Windows desktop performance is especially important.

Explicitly test:

- Window resizing.
- Fractional DPI.
- Input latency.
- Scrolling.
- Animation.
- Frame pacing.
- Cold-start rendering.
- First interaction with previously unused components.
- Idle CPU/GPU consumption.
- High-refresh-rate displays.
- Integrated and discrete GPUs.
- Mobile GPU behavior.

Compare equivalent Compost and Compose applications under reproducible conditions.

Use Cranpose's benchmarking infrastructure where it provides useful implementation foundations, but do not treat its published results as independently verified Compost performance.

## 6. Testing architecture

Compose remains the sole benchmark for the public UI testing API.

Sources:

- https://github.com/androidx/androidx
- https://github.com/samoylenkodmitry/Cranpose/tree/main/crates/cranpose-testing

Use the following acquisition strategy:

- Tessera's existing testing runtime provides the initial foundation.
- Compose defines the desired API ergonomics and testing semantics.
- Cranpose provides additional implementation candidates, utilities, regression tests and automation infrastructure.

Do not simply expose Cranpose's testing API unchanged.

Do not replace existing Tessera testing functionality unnecessarily.

Investigate the actual Compose testing implementation, including its semantic matching, synchronization, interaction APIs, virtual clocks and test lifecycle.

### 6.1 Target testing ergonomics

Compose reference:

```kotlin
@Test
fun counterIncrements() = runComposeUiTest {
    setContent { Counter() }

    onNodeWithText("Count: 0")
        .assertIsDisplayed()

    onNodeWithText("Increment")
        .performClick()

    onNodeWithText("Count: 1")
        .assertIsDisplayed()
}
```

Illustrative Compost equivalent:

```rust
#[test]
fn counter_increments() {
    run_ui_test(|ui| {
        ui.set_content(|| counter());

        ui.on_node_with_text("Count: 0")
            .assert_is_displayed();

        ui.on_node_with_text("Increment")
            .perform_click();

        ui.on_node_with_text("Count: 1")
            .assert_is_displayed();
    });
}
```

Preserve ordinary Rust syntax, fluent APIs, strong typing and standard Cargo test integration.

Do not introduce a custom testing DSL.

Ordinary component tests should not require:

- Manual semantic tree traversal.
- Manual event-loop management.
- Coordinate-based interaction.
- Arbitrary sleep calls.
- Manual recomposition.
- Manual redraw requests.
- Manual synchronization with ordinary framework updates.

### 6.2 Required testing capabilities

| Category | Required functionality |
|---|---|
| Finders | Find nodes by text, tag, role and semantic properties |
| Matchers | Composable semantic predicates and hierarchical matching |
| Collections | Query, filter and assert collections of nodes |
| Actions | Click, long-click, text input, selection and accessibility actions |
| Assertions | Existence, visibility, enabled state, focus, selection and semantic values |
| Gestures | Swipe, scroll, drag, pinch and touch interaction |
| Keyboard | Key events, modifiers and shortcuts |
| Synchronization | Automatic idle detection and deterministic update synchronization |
| Animation | Virtual frame clock, time advancement and deterministic assertions |
| Layout | Bounds, positioning, clipping and size assertions |
| Visual testing | Screenshot capture and regression comparison |
| Accessibility | Semantic correctness, contrast and accessibility audits |
| Diagnostics | Semantic tree printing and useful assertion failures |
| Performance | Recomposition, allocation and timing measurements |

Use the same semantic representation as the accessibility and inspection infrastructure where practical.

Ensure failures provide clear diagnostics, including relevant node information and source locations where available.

### 6.3 Testing layers

Establish complementary testing layers:

1. Pure Rust unit tests.
2. Reactive runtime and composition tests.
3. Headless semantic UI tests.
4. Layout and component behavior tests.
5. Deterministic animation tests.
6. Rendering and screenshot regression tests.
7. Platform integration tests.
8. Accessibility tests.
9. Real-window and browser automation tests.
10. Physical-device validation.
11. Performance regression benchmarks.

The framework must be testable without requiring a physical display for ordinary component and runtime tests.

Actual GPU, platform input and accessibility behavior must additionally be validated in appropriate real environments.

Port useful Cranpose testing utilities and regression scenarios where they reduce implementation effort.

The public testing API should remain Compose-inspired and idiomatic Rust regardless of which underlying implementations are reused.

## 7. IDE tooling and hot reload

Source:

https://github.com/samoylenkodmitry/cranpose-idea

Investigate adapting the existing Cranpose JetBrains plugin rather than implementing a complete IDE integration from scratch.

Potentially reusable functionality:

- Project generation.
- Component previews.
- Interactive previews.
- Device viewport controls.
- Theme controls.
- Code/preview split views.
- Runtime process management.
- Component inspection.
- Layout bounds inspection.
- Source navigation.
- Recomposition counters.
- Live property inspection.
- Source-change detection.
- State-preserving hot reload.

Investigate its use of Dioxus Subsecond and associated instrumentation.

Evaluate:

- Licensing.
- Runtime coupling.
- JetBrains platform compatibility.
- RustRover compatibility.
- IntelliJ IDEA compatibility.
- Macro integration.
- Debugging behavior.
- Structural-change limitations.
- State preservation correctness.
- Production dependency isolation.

Adapt useful implementation code into Compost tooling.

Do not make an IDE plugin mandatory for authoring ordinary Compost UI.

Standard Rust tooling must remain sufficient for normal autocomplete, type inference, formatting, navigation and refactoring.

Dedicated tooling should enhance the experience with previews, inspection, framework diagnostics and hot reload.

## 8. Animation and reactive infrastructure

Investigate Cranpose's animation implementation:

https://github.com/samoylenkodmitry/Cranpose/tree/main/crates/cranpose-animation

Acquire suitable mathematical implementations and abstractions where they improve Compost.

Potential candidates:

- Spring physics.
- Tween interpolation.
- Decay animations.
- Velocity preservation.
- Easing functions.
- Interruptible animations.
- Animatable values.
- Coordinated transitions.
- Frame-synchronized reactive animation.

Preserve Tessera's existing frame clock and animation controllers where suitable.

Compose remains the target for application-facing animation ergonomics.

Also investigate Cranpose's snapshot state implementation, derived state and reactive collections where they address actual Compost deficiencies.

Do not replace Tessera's reactive runtime merely because Cranpose implements additional abstractions.

Prefer targeted extensions and proven improvements.

## 9. Revised acquisition priorities

| Priority | Workstream |
|---|---|
| P0 | WebGL2 fallback and rendering compatibility |
| P0 | Accessibility and missing platform bridges |
| P0 | Rendering reliability and performance engineering |
| P0 | Comprehensive regression testing infrastructure |
| P0 | Six-platform compatibility validation |
| P1 | Cross-platform services |
| P1 | Compose-style testing API |
| P1 | Reactive streams and coroutine integration |
| P1 | IDE previews, inspection and hot reload |
| P1 | High-level animation abstractions |
| P1 | State restoration and application lifecycle |
| P2 | Additional renderer flexibility |
| P2 | Professional controls and advanced platform integrations |

Maintain the existing Compose parity roadmap.

These acquisition priorities supplement that roadmap; they do not replace it.

Do not automatically promote all available Cranpose or FerroUI functionality into project requirements.

## 10. Immediate execution

Update the existing project documentation and durable engineering instructions to incorporate this specification.

Then:

1. Inspect the current Compost implementation and existing roadmap.
2. Register the additional source repositories and exact inspected revisions.
3. Perform the Cranpose source acquisition audit.
4. Inspect the relevant FerroUI implementations where useful.
5. Establish actual crate-level and module-level reuse opportunities.
6. Verify existing Compost functionality before identifying gaps.
7. Create or update six-platform capability matrices for candidate subsystems.
8. Evaluate licensing and dependencies.
9. Identify implementation prerequisites and integration risks.
10. Update the roadmap with concrete, independently implementable work items.
11. Identify the highest-value reusable implementations.
12. Establish reproducible correctness and performance baselines.

Record findings in the repository rather than relying on conversation history.

Do not blindly import entire crates or introduce speculative runtime rewrites.

Do not mark functionality implemented until its behavior has been validated.

Make incremental, independently reviewable changes.

## 11. Guiding principles

- Compose defines the benchmark.
- Tessera provides the initial implementation.
- Cranpose provides valuable infrastructure and implementation candidates.
- FerroUI provides supplementary functionality and implementation candidates.
- Material 3 Expressive remains central to Compost.
- Cross-platform compatibility must be demonstrated, not assumed.
- Performance is a continuous engineering requirement.
- Accessibility is a production requirement.
- Testing ergonomics should match Compose while remaining idiomatic Rust.
- Reuse proven code rather than unnecessarily reinventing it.
- Maintain independent architecture, identity and development history.
- Keep upstream references current through selective investigation, not automatic merging.

**Build Compost into the production-grade native Rust alternative to Compose Multiplatform, using the best suitable implementations available without inheriting their architectural disadvantages.**