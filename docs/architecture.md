# Architecture

Compost provides declarative UI in ordinary Rust. `#[compost]` generates builders and runtime call records from function signatures. The component tree tracks observable reads, reuses local state and schedules recomposition through `compost-ui`. Platform hosts translate input and lifecycle events into runtime operations.

| Layer | Responsibility |
|---|---|
| [compost-ui](../compost-ui/src) | Composition, observable state, layout tree, rendering contracts, focus, semantics and headless tests |
| [compost-macros](../crates/compost-macros/src) | Local Rust syntax lowering and builder generation |
| [compost-foundation](../crates/compost-foundation/src) | Shared layout, interaction and semantics modifiers |
| [compost-components](../crates/compost-components/src) | Layout primitives, Material 3 UI, text shaping and drawing pipelines |
| [compost-compose-lib](../crates/compost-compose-lib/src) | Reusable application components for navigation, search, selection, overlays, and embedded browser hosts |
| [compost-platform](../crates/compost-platform/src) and [compost-mobile](../crates/compost-mobile/src) | Platform services, plugins and mobile hosts |
| [compost-build](../crates/compost-build/src), [compost-i18n](../crates/compost-i18n/src) and [cargo-compost](../crates/cargo-compost/src) | Assets, localization, diagnostics, scaffolding and builds |
| [compost-shard](../crates/compost-shard/src) | Route and component boundaries |

## Defaults and scaling

Material 3 is the default look and interaction model for official controls, templates, and examples. Comprehensive Material 3 Expressive support is a core framework requirement. Applications may supply their own color, type and shape tokens through [MaterialTheme](../crates/compost-components/src/md3/theme.rs) and tune spacing, visible control size and layout density using modifiers and component parameters. Choose values for the target window, information density, input modes and accessibility settings. Keep legibility, focus indication and sufficient interaction target sizes while tuning visible density. Device DPI and user font scaling are independent of these design choices.

Foundation and runtime APIs remain design-system independent. Keep platform infrastructure in framework integration crates. Browser visuals use GPU-rendered canvas. Browser accessibility may expose an accessibility-only DOM bridge.

## Rendering constraints

`compost_ui::geometry::rotated_box(degrees)` rotates its content clockwise around
the measured center. Its outer modifier retains its layout space. Descendants
keep their local sizes, pointer input maps back into local coordinates, and
accessibility publishes their enclosing window rectangles. Images and canvas
drawings map their quads through the rotation. Other drawing pipelines can
opt in or use the isolated target supplied by the renderer. Embedded native
views are outside this compositing path.

Draw modifiers delimit the content they affect. A group opacity modifier composites the enclosed drawing and its descendants once, including where children overlap. A vertical alpha mask fades that same enclosed content. Drawing outside the modifier keeps its original coverage. These effects use the shared renderer on each graphics backend.

UI colors are linear RGB values. The official pipelines composite into a premultiplied sRGB scene on hardware that supports its attachment. Images and glyph atlases keep their own input encodings. The renderer converts the scene once for native or headless presentation, and its compute intermediates keep the encoding of the scene, so a blur averages the same values as in Compose.

Custom render modules keep their linear framebuffer and sampled-scene contract by default, including when installed alongside the official components. Modules that handle both scene encodings can opt in with `RenderModule::supports_srgb_scene` and inspect the selected encoding through `RenderResources::scene_blend_space`. Sampled drawing reads the encoding of its samples from `DrawContext::scene_sample_space`, and compute pipelines ask `GraphicsDevice::scene_blend_space`.

The renderer leaves disk pipeline caching disabled by default. To enable it, set `COMPOST_PIPELINE_CACHE_DIR` to an explicit location, such as a directory under the project's Cargo target directory.

The imported renderer uses wgpu and registered pipelines. [Frame encoding](../compost-ui/src/renderer/core/frame.rs) and [graphics contracts](../compost-ui/src/graphics/frame.rs) permit compute work. Browser adapter initialization and downlevel limits alone cannot establish that the registered pipelines will execute on WebGL2. Inventory supported pipeline requirements before adding fallback objects or changing render contracts. Preserve hardware-accelerated, on-demand rendering and ordinary Rust authoring.
