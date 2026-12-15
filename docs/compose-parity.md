# Compose Multiplatform capability assessment

Equivalent Compost and Kotlin Compose code must produce identical pixels under
the same rendering conditions. Pin the platform, fonts, assets, density, font
scale, viewport, component state and animation time when comparing. Preserve
modifier order and default values. Fix reproducible differences in the owning
layout, component or renderer. A per-screen offset or color adjustment cannot
establish parity for a shared primitive.

This is the initial source review. Each status describes Compost implementation. The coverage column records what was verified on the imported baseline. Production qualification requires the evidence in [testing.md](testing.md).

| Capability | Compose benchmark | Compost implementation and ergonomics | Coverage |
|---|---|---|---|
| Declarative UI | Composable functions with named parameters and trailing content | Implemented. `#[compost]` generates fluent builders from ordinary function arguments. Content uses typed render slots. [Macro source](../crates/compost-macros/src) | Windows builds. IntelliJ and RustRover verification pending. |
| Observable state | Snapshot state, remembered values, derived state and effects | Partially implemented. Tracked `State<T>`, `remember` and keyed `launch` exist. Subscriptions are implicit. Equivalent memoization, stream adapters and restoration need API-by-API review. [Runtime source](../compost-ui/src/runtime.rs) | Windows compiles. Lifecycle and update costs require runtime measurements. |
| GPU rendering | Shared rendering, native host surfaces and browser target | Partially implemented. wgpu renderer, registration contracts and platform hosts are present. Compute passes require alternatives on WebGL2. Recovery and lower-tier GPU handling need dedicated validation. [Initialization](../compost-ui/src/renderer/core/init.rs) Ã‚Â· [Frame encoding](../compost-ui/src/renderer/core/frame.rs) | Windows compiles. GPU, browser and mobile acceptance pending. |
| Browser rendering fallback | Reach browsers without WebGPU | The web host enables WebGPU and WebGL2 and selects the available adapter before creating its surface. Stencil clips, shapes, images, dividers, checkmarks, progress arcs and waves use portable draw paths. Compute-only and storage-dependent effects still require capability coverage. [Web host](../compost-ui/src/renderer/core/init.rs) | Shader translation checked for the HALP paths. Browser pixels and device recovery require runtime checks. |
| Semantics and IME | Semantics, keyboard and input composition with target-specific bridges | Partially implemented. AccessKit-based semantics and IME handling exist. A browser screen-reader bridge and Android TalkBack coverage need auditing and real-user-input checks. [Semantics](../compost-ui/src/accessibility.rs) Ã‚Â· [IME](../compost-ui/src/ime_state.rs) | Screen readers and IMEs unverified. |
| Public UI testing | Semantic finders and matchers, synchronized actions, assertions, and virtual clocks | Partially implemented. `UiTest` builds real framework content, advances virtual frames, exposes semantics, and injects input. The gallery regression uses semantic snapshots and pointer coordinates. Semantic interactions accept labels and predicates, assert enabled and focused state, and dispatch published clicks with automatic settling. Tests can hold the virtual clock still for continuously animated UI. The wider matcher and platform-specific action surface still requires parity work. [Compost test session](../compost-ui/src/testing.rs) Ã‚Â· [Compose semantics interaction API](https://github.com/androidx/androidx/blob/f40868662ced629bbdf35a988e5a9d3a9606b76f/compose/ui/ui-test/src/commonMain/kotlin/androidx/compose/ui/test/SemanticsNodeInteractionsProvider.kt) | Windows headless and GPU-backed regressions exist. Cross-target behavior and ergonomics require validation. |
| Material 3 | Theme tokens and broad component coverage | Partially implemented. Material theme and control families exist, and templates apply the theme. Expressive fidelity, interaction states and effective scaling need control-by-control comparison. [Component source](../crates/compost-components/src/md3) | Windows builds. Visual and interaction coverage pending. |
| Adaptive layouts and navigation | Window-adaptive application layouts and typed navigation | Partially implemented. General and lazy layouts plus shard routing provide the base. Browser history, deep links, state preservation and adaptive scaffolds require verification. [Router source](../crates/compost-shard/src/router) | Cross-target restoration unverified. |
| Animation | Value, visibility, content and layout transitions | Partially implemented. The animation module includes easing, springs and motion used by controls. Shared-element, predictive layout and lazy-item parity need review. [Animation source](../crates/compost-components/src/animation.rs) Ã‚Â· [Compose AnimatedVisibility](https://github.com/androidx/androidx/blob/androidx-main/compose/animation/animation/src/commonMain/kotlin/androidx/compose/animation/AnimatedVisibility.kt) | Equivalence and frame pacing unverified. |
| Previews, diagnostics and hot reload | Unified previews and a desktop hot reload development loop | Partially implemented. Compost has runtime headless rendering, CLI diagnostics and a watch/rebuild dev loop. The dev command restarts the app. State-preserving hot reload is missing from this path. [Dev command](../crates/cargo-compost/src/commands/dev.rs) Ã‚Â· [Headless renderer](../compost-ui/src/headless.rs) | IDE workflow and latency unverified. |
| Localization and platform services | Resource tooling and platform integrations with APIs that vary by target | Partially implemented. Fluent localization and plugin hosts exist. Audit the dialog, menu, drag-and-drop, clipboard, multi-window and autofill APIs by target. [Localization](../crates/compost-i18n/src) Ã‚Â· [Platform](../crates/compost-platform/src) | Platform breadth unverified. |

Compose implementation references include [Compose Multiplatform core](https://github.com/JetBrains/compose-multiplatform-core), [AndroidX snapshot state](https://github.com/androidx/androidx/blob/androidx-main/compose/runtime/runtime/src/commonMain/kotlin/androidx/compose/runtime/SnapshotState.kt), and [Compose Multiplatform 1.10 preview, navigation and tooling notes](https://blog.jetbrains.com/kotlin/2026/01/compose-multiplatform-1-10-0/). [Compose Web accessibility and navigation release notes](https://blog.jetbrains.com/kotlin/2025/09/compose-multiplatform-1-9-0-compose-for-web-beta/) describe web-specific coverage. Android APIs must be checked against each target's actual published artifacts before claiming coverage.

## HALP application controls

The HALP applications use different local compose-lib revisions. DotaHALP uses
`60f05027`, and PokeHALP uses `9845500a`. DittoCAD's checkout uses
`12a01c8d`. The remote heads checked on 2026-12-09 were `842cb122` on
main and `1b97468d` on dittocad. Use the application's own version to
reproduce a screenshot. In particular, both HALP pins have the same search
decoration and dashboard, but their dropdown sources differ.

Dota's checked-out library is `60f05027`, while the application commit records
`0b201221` as its submodule pointer. The retained Dota executable contains
the earlier unaccented AppLayout signature. The Poké executable includes
the accent signature. Source comparisons use the respective checkouts.
Reference interaction probes call the signature present in each executable.

On the retained applications' CPU scenes, a fixed tab row divides the width
by the tab count with integer division. At 322 physical pixels, three Poké
tabs occupy 107 pixels each and four Dota tabs occupy 80 pixels each. The
unused pixels are at the end of the row. The selected Poké icon contributes
two descriptions through the glow and foreground copies. Dota's Settings
icon has no description. Both applications select a tab on pointer release.
On Windows, mouse-button messages supply their own client coordinates. A
stationary mouse can therefore select a tab on reentry even when the previous
window event cleared the cursor position.

Compose Multiplatform 1.12.2 measures each unweighted Row or Column child
against the remaining main-axis space. It allocates weights after measuring
those children and distributes rounding residuals in declaration order. Compost
uses one measurement policy for both axes and exposes `weight_with_fill` for a
child that can use less than its allocation. The parity cases cover a filling
viewport below a fixed heading and weighted children whose allocation rounds
unevenly. Runtime verification is pending.

The Stats preview clips and masks the combined subtree with an offscreen
`DstIn` gradient. The Compost preview supplies the same layer bounds and stop
positions to `vertical_alpha_mask`. The shared compositor isolates the UI
draws before applying the mask. This path still needs pixel validation on
desktop, WebGPU, and WebGL. Native platform views cannot be included in the
masked layer.

The Poké regulation stamp now uses a rotated layout containing its accessible
image and a separate canvas for the fitted label. At densities 1 and 1.5, the
Windows GPU matches the Kotlin rotated two-canvas fixture in every RGBA byte,
including the frame after the angle changes. A separate GPU test checks that
the rotated ellipse clip follows a child outside its original bounds. The
pointer and accessibility test covers local input directions, window bounds,
and the empty corner of an oblique element.

The retained Kotlin application's 100 dp M-A stamp was rendered on a Skia
Direct3D surface and compared with Compost's native GPU output. The stamp
differs in 1,301 of 16,384 pixels at density 1 and 2,399 of 36,864 at density
1.5. Mean absolute RGB error on the 0–255 scale is 1.832 and 1.721. With
transparent label ink, the artwork alone has mean errors of 0.039 and 0.034.
The fitted label measures 72 and 108 physical pixels wide. Text rasterization
and tilted bitmap sampling still differ.

Canvas text uses the shaped lines' actual fonts for natural line heights and
baselines. The shared text measurer retains recent paragraphs across paints.
Against Kotlin, all 42 measurements agree on height, line count, and first
and last baseline for three weights at both densities, including mixed
Latin, Han, and emoji text and empty lines. Three mixed-script widths at
density 1.5 differ by one pixel. Other platforms require separate captures.

The reported first baseline and the baseline used for drawing can differ.
For the 360 dp regulation stamp at 150% scaling, the original paragraph
reports 194.68436 px and draws the glyphs at 195 px before the Canvas
transform. Keeping these values separate reduced mean absolute RGB error
from 1.071 to 0.650 on the isolated 690 × 690 Direct3D capture. A grayscale
glyph painted on Canvas uses the same foreground-dependent coverage as
ordinary text. The unscaled 128 × 128 and 192 × 192 stamp fixtures each
differ at seven pixels by a single channel level after this change.
[Native stamp baseline measurements](../target/tmp/halp-compare/ordered-clip/stamp-run-baseline/scores.json).

The rotated layout preserves its outer modifier and applies the transform to
the subtree. Ordering arbitrary modifiers on either side of an inline rotate
operation requires additional coordinate handling. A rotated subtree that
requires an isolated target can sample the paints inside that target.
External backdrop reads in such a subtree still require verification.

The newer DittoCAD branch implements cursor tooltips with a single pointer
node, suppression after a press until exit, and a 600 ms interval during
which the next tooltip opens immediately. Its outer shadow clips out the
shape interior. The HALP hero grid separately uses a 900 ms anchored tooltip.
These are different behaviors to exercise in headless input tests.

Moonshine's desktop UI depends on its own `moonshine-widgets` module.
Its `moonshine-compose` module compiles the same sample against Jetpack
Compose and its independent renderer, and checks public signatures. This is
a comparison-harness reference. Compose Multiplatform and the owning HALP
source remain the behavioral references for these screens.

At density 1.5 on D3D12, the 200 × 36 dp Teams chip gradient matches the
Compose gradient at all 16,200 pixels. The same comparison covers a plain
fill, a fill with 9 dp corners, a rectangular fill under a rounded clip, and
a rounded fill under the same clip. All four fills and their 1 dp border
counterparts match at every pixel.
On the same Windows device, isolated Tournament, Showdown, Swampert,
Adamant · Torrent and Mega Abomasn… labels match the Compose captures at
every pixel for the tested styles. The Showdown and Tournament chip region
including the selected Tournament glow matches at 16,369 of 17,658 pixels.
Its largest remaining channel difference is one level out of 255. The gold team title with an 18 px
text shadow matches at 92,090 of 92,160 pixels. The remaining 70 pixels
differ by one green level on the letters and also differ when the shadow
is removed.

The 1779 × 1145 D3D12 Teams capture with the real category drawings
matches at 2,027,591 of 2,036,955 pixels. The 19 px physical-move star
matches at 281 of 361 pixels, with a maximum channel difference of nine.
The status symbol matches at 344 of 361 pixels. Its largest differences
occur where the two antialiased circles touch. The rounded group of two
type icons also has residual corner-coverage differences.

At density 1.5, the two physical pixel rows of the Pokémon Table header
divider match the Kotlin RGB values (22, 26, 43) and (17, 20, 36).
The lower-opacity row dividers match at (18, 20, 36) and (15, 18, 32).
Applying geometric coverage after premultiplying the stroke color raised
the complete WebGPU Table match from 98.115% to 99.373%.

On the same surface, Poké Settings matches at 2,031,828 of 2,036,955 pixels
with native DirectWrite glyphs. The 21:33 browser build matched at 2,026,124
pixels on both WebGPU and WebGL2. Both figures use the complete render surface.
DirectComposition stretches the native layer vertically at this fractional
display scale. The report also compares the presented Windows client at its
actual size.

On Windows, the browser grayscale mask reads the font’s GASP smoothing and
grid-fit settings. The TrueType interpreter resolves horizontal stems on a
sixteenth-pixel grid and keeps the vertical pixel grid. The font preparation
program rounds both axes to whole pixels. Contour direction
determines coverage at samples centered on an outline. At 15, 18, 21 and 24
physical pixels, the 960-mask comparison across Segoe UI Regular, Semibold
and Bold has 116 differing coverage pixels against DirectWrite. The prior
portable scaler had 11,688. The native Windows renderer uses DirectWrite
directly. [Mask results](../target/tmp/halp-compare/chip-gradient/browser-mask/policy-fit-after.txt)
and [baseline](../target/tmp/halp-compare/chip-gradient/browser-mask/policy-fit-before.txt).

Glyph coverage modulates the byte-premultiplied text color before the target
blends it with the background. On the 1779 × 1145 Kotlin rendering surface,
removing an intermediate rounding step eliminated all 62 differing pixels
in the Database Ability button on Windows Direct3D, WebGPU and WebGL2.
Across the eight screens, seven improved and Settings stayed identical to its
previous rendering. The two browser backends produced identical images.

On the 1779 × 1145 Kotlin rendering surface, browser build `5577a17aac`
reduced the Teams RGB difference from 32,930 pixels to 10,340. This build
had 580 differing coverage pixels in the glyph-mask fixture. For the same
WebAssembly consumer rendering “Tournament”, the isolated text-path change
added 102,179 bytes (37,551 bytes with gzip). Across four fresh V8 processes
per version, the median first draw fell from 7.30 ms to 5.94 ms. The median
first draw on a new font in an already warmed process rose from 0.374 ms to
0.471 ms.
[Paired glyph timings](../target/tmp/halp-compare/chip-gradient/browser-mask/glyph-cold-corrected-pairs.json).

The bundled artwork has matching SHA-256 digests for all 1,530 Pokémon
sprites and illustrations, 18 Pokémon type symbols, 127 horizontal Dota
portraits, 127 Dota selection portraits and five WebP position icons against the original resource
trees and Pokémon sprite cache. The 28 Material icons used by the two apps
have the same path segments and control points as their Kotlin ImageVectors
in left-to-right layout.

The bitmap painter uses a strict source rectangle. With the original
475 × 475 Abomasnow artwork drawn at 180 × 180 on D3D12, the reference
produced identical pixels with Low and Medium sampling. Drawing the same
bitmap with an unrestricted source rectangle and Medium sampling selected
a smaller mip level and softened the outlines.

Both workflow apps use static data for UI and interaction checks. Tournament
Teams uses the Kotlin app's 110 cached M-C results with their species, revealed
sets, and the November 2026 usage spreads at the 1760 rating cutoff. Showdown
uses the captured 284-team replay index. Five teams pass its game count,
win rate, and M-C filters. Both sources use the cached M-D regulation alongside
the bundled regulations.
The playable app starts with the captured Teams preferences. It stores later
source and format choices in its browser origin or a separate native profile
at `~/.compost-pokehalp`. Set `COMPOST_HALP_PREFERENCES_DIR` to isolate a
native comparison run.
The three-team reorder demonstration has a separate data selection.
The Dota hero grid has fewer entries in its lower
attribute groups. Whole-screen acceptance requires equivalent fixture content
on both sides as well as equivalent layout, styling and rendering. The client
comparison can run either standalone app root without the gallery switcher.

The app themes apply their Kotlin color overrides on top of the Material 3
dark token palette. A seed-generated palette can produce different values for
the roles that the Kotlin apps leave unspecified, including the unselected
switch track. Constructing a theme from a supplied palette now initializes
only typography and shapes. A same-binary headless diagnostic on Windows at
150% isolated redundant palette generation during Database re-entry, reducing
median time from 569–677 ms to 50–58 ms when the palette work was removed.
Those measurements compare two Compost paths and do not establish a speedup
against Kotlin Compose.

Dota's draft-side label uses a graphics-layer elevation shadow. The packaged
Dota application delegates elevation to Skiko `RenderNode`, whose output can
be captured separately from the entire status and draft UI. The Compost shape
pipeline supports compositing the ambient and spot layers in encoded sRGB and
cutting out the interior for opaque casters. The exact shadow profile and
full-screen pixels still require comparison at the reference density.

In Dota Status, the dashboard wraps GSI Server, GSI Config and Heroes above
Matches and Current Patch. The GSI Config action clips its bounded feedback to
the measured value row. At 150% scaling and after the standard screenshot
crop, the card starts at y224 in both renderers. The Kotlin card ends at y434
and the Compost card ends at y433, including antialiased edge pixels. The
divider starts at y500 in both captures. Before the compact click target, the
Compost card ended at y466 and the divider started at y533. The fixture's
status values differ from the Kotlin capture and the updated whole-screen mean
absolute RGB error is 6.19 out of 255.

The Dota status slider replay rendered 48 pointer moves at 1778 × 1188 and
150% scaling. The original implementation recorded 816 component builds. The
state-backed slider and separately observed numeric label recorded 98. The
numeric label and its text accounted for 96 builds, and the slider content
built once on drag entry. The status page and weight row had zero builds
during the replay. Both runs measured 384 layout dispatches. A separate
340 × 90 slider replay recorded zero builds across 48 steady moves and
published accessible progress from 0.25 to 0.75031. The regression exercise
uses the standard slider entrypoint and checks pointer-driven accessible
progress and work during a settled drag.

The Windows scratch captures are in `target/tmp/halp-compare`.

The Material slider uses fractional track lengths and local corner radii.
Minimum touch targets round a half-pixel inset upward on each physical axis when
placing smaller content. Forty Windows D3D12 captures exercise both horizontal
directions at 100%, 125%, 150% and 200% density, including both endpoints.
The same two pointer moves on the Dota weight slider produce values of
2.452882 and 0.46592376 in Kotlin and Compost. The two track crops differ
by at most one RGB level. Changing only the Kotlin render target height from
170 to 171 pixels changes the antialiasing of the rounded track ends. Compost
pairs the derivative samples from the bottom row. On the 1779 × 1145 Status
screen this restores 192 pixels to their exact reference colors on WebGPU and
WebGL2, preserving every previously exact pixel. The captures and per-state differences are in
`target/tmp/halp-compare/heroes-web-diagnosis/slider-track`.
`observed-slider-layout.html` contains the updated Status capture.
`dota-interactions/index.html` shows draft tooltip timing and press retention,
hover and press feedback, team-side switching, collapse and navigation.
`dota-heroes-interactions/index.html` records the delayed search focus,
internal-name filtering, tooltip dismissal during rapid crossings, navigation
to the native browser error view and breadcrumb return to an unfiltered grid.

### DotaHALP source correspondence

| Kotlin composition | Rust fixture | Remaining dependency |
| --- | --- | --- |
| `DotaHalpApp`, `MainScreen`, `DebugOverlay` | Four tabs, keyboard tab cycling, debug tab restoration, and a two-pane diagnostics layout with the source aspect threshold | Live diagnostic streams, application error bus, and shortcuts while a native child browser owns focus |
| `DraftTab`, `HeroPortraitBadge`, `SuggestionCard` | Draft heading and capture action, team strips with anchored tooltip timing, role selection, engine label, collapsible suggestion rows and hero navigation | Game-driven phases, populated draft slots, win estimates, lane matchups and engine output beyond the fixture |
| `HeroTab`, `HeroGridBrowser`, `HeroBrowserContent`, `PatchTab` | Breadcrumbs, lazy grouped hero flow, raw hero identifier matching, hero URL selection and browser failure controls | Native browser provider, URL navigation callbacks and connected browser injections |
| `StatusTab`, `PreferencesSection`, `DataManagementContent` | Compact status groups, fixture hero count, retained engine and weight state, key fields, alert controls, data actions and cache confirmation | Native file persistence, repository operations, model training and TTS services |

The exposed dropdown anchors its menu to the field and restores field focus
after selection. Outlined fields support supporting text, and static text can
participate in a selection container. The Dota browser component passes its
fallback content to a shared host adapter. Windows uses WebView2, and the web
host uses an iframe subject to the destination's framing policy and the
browser's same-origin policy. The debug split selects its orientation during
measurement from the current inner constraints.

`dota-app-replay/index.html` contains the Windows headless checks for the F12
debug overlay and restoration, wide and tall viewport arrangements, Patch
failure controls, fixture-derived hero count, and engine selection through a
return to Draft. External browser and clipboard side effects were excluded
from the headless replay.

The Draft Suggestions header and dividers sit outside the scrolling rows.
Suggestion portraits derive their 16:9 dimensions from the measured row height
and share the graphics-layer shadow with the draft-side label. The gradient
uses the source pixel coordinates and stops and follows the measured card
height. Dota headless input selected Hard Support and showed its fixture rows.
Wheel input in a shorter viewport moved those rows while preserving the header
bounds.

The Heroes search field measures its empty paragraph with the same fallback
face used for shaping. On a 1778 × 1144 client at density 1.5, correcting the
fallback moved the first portrait row from y=363 to y=368 on both browser
backends. The Windows headless render starts at y=368 and the Kotlin window
capture starts at y=369. Across a 1644 × 652 grid region, mean absolute RGB
error against the Kotlin capture dropped from 18.45 to 5.82 on a 0–255 scale.
The [eight-screen comparison](../target/tmp/halp-compare/fresh-ui-current/index.html)
includes the original client images, browser captures and differences.

On equal 1778 × 1144 render targets, the WebGPU canvas and the native headless
renderer agree on every pixel in that grid region. The original Kotlin
Direct3D surface differs in 1,178 pixels with mean absolute RGB error 0.00290.
The Web host preserves device pixels during canvas compositing at fractional
CSS dimensions. The [surface comparison](../target/tmp/halp-compare/heroes-web-diagnosis/index.html)
includes the raw surfaces and the browser's displayed images.

Lazy list items can emit several layout roots. The list measures their combined
extent along its scroll axis and places each after the preceding root. In the
Heroes list the Strength grid and its trailing 8 dp spacer share one item.
At density 1.5 the spacer contributes 12 physical pixels before the Agility
heading. Material text fields use the theme's full on-surface-variant color
for an enabled placeholder. In the Dota theme, the Kotlin window and its
Direct3D surface both draw the solid part of the placeholder at RGB (174, 174, 178).

An outlined field keeps its stroke inside the space requested for the field.
A 320 × 80 dp field at density 1 puts the stroke on all four sampled edges in
the Kotlin raster and native Compost GPU fixtures. Its context-menu trigger
receives the field's minimum dimensions.

A single-line editor accepts a wrapping placeholder. In a 180 dp Material
field with two 24 dp icons and a label, the focused placeholder occupies
76 × 144 dp. The filled field grows to 176 dp and the outlined field to
184 dp. Supplying a one-line text slot gives a 76 × 24 dp placeholder and
keeps the fields at their resting heights of 59 and 67 dp. These measurements
use Windows at density 1. A fixed outer height of 56 dp leaves 16 dp for the
outlined editor when it has a label and 24 dp when it has none.
See the [placeholder measurements](../target/tmp/halp-compare/heroes-web-diagnosis/narrow-kotlin.tsv)
and [editor viewport bounds](../target/tmp/halp-compare/heroes-web-diagnosis/field-viewport-kotlin.tsv).

### Retained draw commands

On the PokéHALP Database → Teams → Database return visits, sharing retained
commands reduced boxed draw-payload copies from 11,408, 6,013 and 10,137 to
zero on hardware WebGPU. The corresponding WebGL2 counts fell from 12,662,
12,280 and 13,133 to zero. The five captured states on each backend matched
their respective before-change pixels exactly.

On the CPU SwiftShader replay, the updated renderer copied one shape at
startup and one on the first Teams visit to populate the blur cache. Subsequent
visits reused those entries. These counts measure work eliminated. The 10×
acceptance check measures completed-frame latency.
[Work counts, build identities and pixel comparisons](../target/tmp/halp-compare/scene-command-share/verification.md)

### Wheel input

The desktop comparison feeds the same line count into the actual Kotlin and
Rust scrollables at the same density, viewport, event cadence and virtual
frame times. On Windows the Compose 1.8.1 wheel configuration uses one
twentieth of the scrollable’s physical axis extent per input line. A native
mouse event also carries the operating system’s scroll amount. Keep those
inputs distinct from pixel-mode trackpad and browser events.

The Dota hero grid reference moves 49 physical pixels after two one-line
events in a 490-pixel viewport and returns to its starting position after
the inverse events. The PokéHALP browser table and Dota grid scroll 192
physical pixels and return to their original offsets for eight 16-CSS-pixel
events at density 1.5, on WebGPU and WebGL2. These checks cover displacement.
Compare frame times from equal workloads separately, including median and p95
event-to-submit and GPU-complete times. Capture images outside that interval.

Run the tab, slider and scroll benchmarks in two configurations: hardware
acceleration and software-only rendering. Each configuration has its own 10×
target against Kotlin Compose. Run Kotlin and both Compost revisions on the
same idle host with identical inputs, viewport, scale and starting state.
Record the active renderer for each process. For software runs, verify that
rasterization uses the CPU throughout. A requested backend or a missing
discrete GPU alone is insufficient evidence. Record input-to-completed-frame
median and p95 alongside the resulting selection, slider value or scroll offset.
Treat measurements from a contended host as diagnostic.

The Windows [software benchmark harness](../scripts/halp-software-bench.py)
uses a Vulkan CPU driver for Compost and a raster-backed Skia surface for the
original Kotlin Compose scenes. Use `prepare` to compile the Kotlin fixtures,
then `preflight` with the software driver manifest and the pinned Compost
binary prefixes to check renderer selection. Use `run` on an uncontended
host with a fresh output directory to collect timing samples.

The local-file PokéHALP pointer replay alternates Teams and Database twenty
times and reverses one transition before it settles. It checks both the tab
indicator and page body. Reusing previously uploaded glyph vertices reduced
vertex writes from 83,920 to 1,636 and bytes written from 37,570,960 to
609,112 on WebGPU. These counts measure work sent to the GPU. The matched
Kotlin timing workload measures latency separately.
[Before](../target/tmp/halp-compare/tab-switch-leak/uploads-before/uploads.json)
and [after](../target/tmp/halp-compare/tab-switch-leak/uploads-after/uploads.json).

On the same replay, blending group opacity directly into the encoded target
removed 7,494 backdrop texture copies. Sharing the viewport uniform reduced
viewport writes from 92 to one. The two runs submitted 1,821 and 1,823
frames. Against the 1779 × 1145 Kotlin Direct3D scene, the Database screen
improved from 91.37% to 95.18% exact pixels.
[Before](../target/tmp/halp-compare/tab-switch-leak/before-group-alpha/uploads.json)
and [after](../target/tmp/halp-compare/tab-switch-leak/after-group-alpha/uploads.json).

The [native Dota replay](../target/tmp/halp-compare/scroll-dota/index.html)
also records each active frame's component work. The retained lazy viewport
reduced paint calls across the first four frames of one notch from 802 to 26.
Tracking which parents read child alignment lines eliminated the remaining
26 paint calls and 20 ancestor measurements. Four captured grid positions
retained identical pixels. The [Poké database replay](../target/tmp/halp-compare/scroll-poke/retained-list-0451/index.html)
uses the local sprite fixtures and original tooltip. It exercises twelve
successive notches through a 2,590-entry list before reversing.

The [scroll measurements](../target/tmp/halp-compare/scroll-review.html)
include both input frames and the animation following the final input. On the
RTX 4080 Windows release, median time through GPU completion for an input
frame was 3.56 ms in Compost and 6.82 ms in Compose for the Pokémon list.
The hero grid recorded 1.88 ms in Compost and 1.69 ms in Compose. These
timings predate the alignment-line and input-aware frame scheduling changes.

Desktop Compose gives root content zero minimum dimensions and the window's
physical dimensions as maxima. A wrap-content root begins at the window
origin. An explicitly filling root takes the available width and height.
The [Kotlin geometry probe](../target/tmp/halp-compare/root-constraints/kotlin-probe.log)
and [Compost runtime checks](../target/tmp/halp-compare/scroll-poke/core-all.log)
cover that distinction.

When a measured table leaves placement and returns, its accessibility rows
must return with their cells in reading order. The Material Button groups
Specs page exercises this as the user scrolls. A native GPU replay checks
that every accessibility node is reachable from the root after each frame.
The [Windows gallery crash log](../target/tmp/material-button-groups/gallery-session.log)
and [scroll replay](../target/tmp/material-button-groups/validate_tree.rs)
record the failure and the exercised route.

On Windows, the component gallery appends Rust panic backtraces and nonzero
process exit codes to `example-crash.log` beside its executable. Each entry
identifies the gallery process. Ordinary launches enable this automatically.

The renderer retries a transient primary-surface acquisition failure on the
next redraw. A timer also wakes a static window if that redraw is coalesced.
Repeated failures back off from 32 ms to 1.024 s. Presenting the frame
clears the deadline. A frame containing platform views acquires its scene
slices together. A lost slice can recreate its surface from its retained
native target. An occluded surface waits for the window to become
visible. On hardware WebGPU the previous static Material page stopped after
two failed acquisitions. With the same three injected failures, the updated
page acquired its fourth texture without input and returned to idle.
[Before](../target/tmp/halp-compare/tab-switch-leak/repeated-surface-before-3e59c4bd04/surface.json)
and [after](../target/tmp/halp-compare/tab-switch-leak/repeated-surface-after-e7e11f503d/surface.json).

The two-canvas WebGPU probe interrupted only the overlay. Three missed
overlay acquisitions recovered in about 139 ms while the primary canvas
kept its original configuration.
[Two-surface recovery trace](../target/tmp/halp-compare/tab-switch-leak/slice-recovery/gpu-after/result.json).

The local release gallery reached both Button groups Specs scroll limits
twice and exited normally after closing. The replay records the executable
hash, actual scroll positions, exit code and any new crash-log entry.
[Scroll endpoints](../target/tmp/material-button-groups/watch-exit/gallery-c13b8cd87a38-c5aa98/wheel-endpoints.json)
and [process exit](../target/tmp/material-button-groups/watch-exit/gallery-c13b8cd87a38-c5aa98/gallery-exit.json).

For source-backed comparisons, the original Compose call sites determine
the application and shared-control implementations. Preserve their component
choices, modifier order, state, actions, typography and layout defaults.
Apply the same rule recursively inside shared controls. When the source is
equivalent, correct the first differing Compost layout, input, text or
rendering behavior. Compare the resulting screens at their original
dimensions; acceptance requires zero differing pixels.

Native windows use the physical client size for layout, drawing and
presentation. Display density converts dp to pixels once. At fractional
scales, resizing must preserve one output pixel per scene pixel. A retained
texture can be larger than the client, but only the active rectangle is
presented. Compare scene captures at equal dimensions separately from
window captures when the reference compositor scales or clips its scene.

The report compares the original Windows client rectangles on all eight
screens. A separate scene comparison captures both renderers at the Kotlin
scene's physical size. On this Windows setup a 1779 × 1145 scene is
presented in a 1778 × 1144 client area. Fine artwork changes during
presentation, particularly on the Heroes grid. Keep both comparisons and
the native window captures when diagnosing a discrepancy.
[Window and scene measurements](../target/tmp/halp-compare/hero-grid-geometry/native-calibration.json).

Use the dated build linked from the report when checking control bounds.
For example, the older Database capture at 17:31 showed a 108 px Ability
button. The 22:18 browser build `52fe7a911f` and the Kotlin capture
both place it at x=369–479 inclusive in client coordinates (x=370–480
in the full framebuffer). Both generation selectors span x=492–1119
in the client. Measure the border separately from its label and caret
when investigating a remaining difference inside either control.
[Dated comparison](../target/tmp/halp-compare/fresh-ui-current/index-2218-52fe7a911f.html).

The generation selector illustrates how corner coverage affects apparent
width. The Kotlin and Compost framebuffers place both borders at the same
coordinates. Using the same coverage for the filled outline during idle
and ripple drawing reduced differing pixels from 180 to zero over the
left 32 × 60 px end of the selector. The Ability button still spans
x=370–480 inclusive in both framebuffers at y=198.
[Kotlin framebuffer](../target/tmp/halp-compare/poke-scene-1779/database.png)
and [Compost framebuffer](../target/tmp/halp-compare/fresh-ui-current/build-2341-5577a17aac/exact/poke-default/backing-canvas/database.png).

On that build, the 119 × 60 px area enclosing the Ability filter differs
from Kotlin at 63 label pixels. The largest channel difference is six on
an eight-bit scale. Every pixel outside the label matches, including the
border and surrounding gap.

The Windows font hinting correction subsequently reduced the maximum
channel error in that crop to one. Preserving fractional glyph coverage
through hardware blending removed the remaining 62 differing pixels on
D3D12, WebGPU and WebGL2. The controlled text paint strip compares the
same foreground, opacity, background and mask levels.
[Text paint samples](../target/tmp/halp-compare/chip-gradient/browser-mask/paint-hw/pixels.json).

In build `69f20aa380`, the generation selector spans 628 physical pixels
in both framebuffers. Its 30 differing pixels lie inside the dropdown
arrow at x=1059–1074 and y=195–202. The label and outline match across
the measured crop on both browser backends.
[Dated comparison](../target/tmp/halp-compare/fresh-ui-current/index-0048-69f20aa380.html).

On encoded sRGB targets, the shared glow filter uses four-byte RGBA
intermediates and combines adjacent Gaussian samples with linear filtering.
On the Teams screen the 22 horizontal and 22 vertical passes sampled 13
times per pixel, down from 25. The 18 measured intermediate allocations
occupied 630,784 bytes, down from 1,261,568. The Tournament button band
dropped from 2,453 differing pixels to 84 on WebGL2 and native D3D12.
[GPU pass trace](../target/tmp/halp-compare/chip-gradient/browser-mask/glow-pass-trace/passes.json).

On Windows, DirectComposition scales the scene raster into the measured
presentation rectangle. Compare a native client against the Kotlin window
to include this step. For a browser scene comparison, read both canvas
backing stores and verify the visible rows against each browser's own
screenshot before scoring. The independently sampled final row can differ
when the CSS viewport ends at a fractional physical pixel.

The Heroes reference illustrates the difference between layout and
presentation. In build `69f20aa380`, the Agility heading was 12 pixels
high relative to Kotlin on both the drawing surface and the Windows
client. Bristleback's 125 × 146 px interior and the top-left 114 × 31 px
of the search field matched exactly on each pair of like surfaces. A
comparison between Kotlin's own window and canvas differed at 14,941
portrait pixels and 214 field-corner pixels. For Status, Settings, Teams,
Table and Database, the best integer displacement in four measured bands
was zero between frameworks on like surfaces. Kotlin's own window and
canvas differed by one row in the two lower bands at this window size.

The Dota Settings screen displays the path to its preferences file. The
Windows Compose fixture shows an absolute path, while the browser port
shows `~/.dotahalp/preferences.properties`. The full-frame score includes
these differing characters. Use labels with identical text when measuring
glyph placement on this screen.
[Measured crop bounds and pixel counts](../target/tmp/halp-compare/offsets-dec11/69f20aa380-regions.json).

Lazy lists lay out sibling roots of an item along the list's scroll
axis. With this behavior, build `a15ea0b7fe` places Agility on rows
1100–1123 in both framebuffers and 1102–1125 in both actual Windows
clients. The enabled Material search placeholder uses the full
on-surface-variant color. The complete 1729 × 86 px Heroes field
matches in both like-for-like comparisons. Of 2,036,955 framebuffer
pixels on Heroes, 568 still differ. The report preserves the separate
cross-presentation comparison for inspecting the effect of display scaling.
[Updated crop measurements](../target/tmp/halp-compare/offsets-dec11/a15ea0b7fe-regions.json)
and [eight-screen comparison](../target/tmp/halp-compare/fresh-ui-current/index-0347-a15ea0b7fe.html).

A shape clip takes effect at its position in the modifier chain. In
particular, a portrait can cast a shadow outside its bounds and then clip
its image to rounded corners. The Windows GPU tests exercise successive
rounded clips with visible backgrounds between them, pointer input, and
one- and four-sample rendering.

On an encoded sRGB render target, elevation shadows blend their
premultiplied paint with the destination using hardware blending.
The Dota Support role repaint used 14 render passes and zero backdrop
copies, down from 64 passes and 26 copies. The native Support scene
matched 99.54% of the Kotlin canvas pixels after correcting the shadow
coverage. Linear targets still need a separate sampled blend.

The Windows Pokédex wheel replay follows the same row positions on both
frameworks through each 12-notch scroll and reversal. Across three
processes and 144 measured input frames per build, median time through
GPU completion was 3.42 ms for Kotlin, 2.14 ms for the earlier Compost
release and 1.61 ms for the subsequent release. This comparison identifies
the measured executables and does not include subsequent rendering changes.
[Wheel measurements and release identities](../target/tmp/halp-compare/scroll-poke/framework-font-quiet/index.html).

For native release `981ebdd5`, both frameworks advanced 521 physical
pixels and returned to their starting position on every measured wheel
reversal. Median GPU-complete latency relative to Kotlin improved by a
factor of 2.77 for Settings, 4.14 for Database, 1.92 for slider drag and
1.97 for the complete scroll gesture. Relative to the previous Compost
executables in the same run, the current Settings, Database and slider
medians increased. Wheel median decreased from 1.854 to 1.773 ms while
its 95th percentile increased from 3.343 to 4.938 ms. The current Kotlin
and Compost database fixtures include 2,587 entries. The earlier scroll
executable uses its bundled fixture. All workloads remain below the 10× goal.
[Timing distributions, binary hashes and input displacement](../target/tmp/halp-compare/final-matched-release/981ebdd5/report.md).

On release `88469179`, the repeated Settings and Database tab visits
spent a median 1.318 and 1.181 ms in measurement, down from 1.548
and 1.215 ms. End-to-end median speedups relative to Kotlin on the
same host were 2.06× for Settings, 3.22× for Database, 3.37× for
slider drag and 1.36× for a full scroll gesture. The previous and
current Compost builds took 64.379 and 100.381 ms per scroll gesture.
The current 95th percentile reached 4.736 seconds. One of three
current scroll processes accounted for every frame over 100 ms. Its
slowest wheel input spent 893 ms before submission and 179 ms waiting
for completion. System CPU utilization was 100% at the median during
that process, with at least 15 GiB of commit headroom. The timings
alone do not distinguish CPU scheduling delay from work inside the
renderer. All gestures advanced 521 px and returned to their origin.
[Before-and-after workload measurements](../target/tmp/halp-compare/lazy-items-matched/88469179/report.md),
[process memory](../target/tmp/halp-compare/lazy-items-matched/88469179/memory-summary.json)
and [tab layout timings](../target/tmp/halp-compare/offsets-dec11/revisit-measure.json).

On the same Windows DX12 adapter, matched Settings and Database tab visits
completed in 4.90 ms and 5.76 ms at the median, compared with 14.04 ms and
27.35 ms for Kotlin. The previous Compost release took 5.95 ms and 7.19 ms.
Database p95 rose from 9.91 ms to 10.06 ms. On the slider, the median rose
from 0.421 ms to 0.458 ms, compared with 1.059 ms for Kotlin. Each tab
destination had 60 measured visits per engine, and the slider had 144
measured input moves per engine. These runs excluded compiler overlap and
retained ordinary host activity.
[GPU-complete timings and executable identities](../target/tmp/halp-compare/matched-encoded-release/index.html).

In the subsequent native slider comparison, the same 144 pointer moves
per engine took 0.477 ms for the previous release, 0.471 ms for native
build `40bac0db` and 0.985 ms for Kotlin at the median. The corresponding
95th percentiles were 1.084, 1.132 and 1.893 ms. The two Compost releases
produced identical checkpoint images. They differed from Kotlin on 156
pixels at the low value and 158 at the high value.
[Slider samples, checkpoint counts and build hashes](../target/tmp/halp-compare/matched-encoded-release/slider-40bac0db/report.json).

The offline Dota status fixture uses the captured service state, cache
counts, patch and update dates. The original Kotlin scene and the Rust
replay receive the same inputs. Replaying a listening or installed state
does not start a service. Asset provenance is checked against the local
Kotlin resources and caches before comparing the rendered pixels.
[HALP asset checks](../target/tmp/halp-compare/chip-gradient/image-provenance.json).

On a return visit to PokéHALP Teams, caching unscaled glyph bounds reduced
font-table bounds lookups from 3,232 to 169. On a return to Database the
count fell from 326 to 41. Hardware WebGPU and CPU SwiftShader produced the
same counts for those visits. Each backend preserved all five screenshots
from its own before-and-after run. These counters isolate font lookup work;
the completed-frame benchmark measures its effect on interaction latency.
[WebGPU work counts](../target/tmp/halp-compare/heroes-web-diagnosis/font-clip/paragraph-work/paired-work.json)
· [SwiftShader work counts and adapter](../target/tmp/halp-compare/heroes-web-diagnosis/font-clip/paragraph-work/paired-software.json).

### Slider source

The settings slider and its numeric readout are implemented in [the Kotlin reference](https://github.com/isycat/dota-halp/blob/e3a975f9741e54d1295289c6d176bc3655286026/app/src/main/kotlin/com/isycat/dotahalp/ui/StatusTab.kt#L1091-L1122) and [the Rust port](../example/src/compose_workflows.rs#L4928-L4972).
