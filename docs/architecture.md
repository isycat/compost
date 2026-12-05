# Architecture

Compost provides declarative UI in ordinary Rust. `#[compost]` generates builders and runtime call records from function signatures. The component tree tracks observable reads, reuses local state and schedules recomposition through `compost-ui`. Platform hosts translate input and lifecycle events into runtime operations.

| Layer | Responsibility |
|---|---|
| [compost-ui](../compost-ui/src) | Composition, observable state, layout tree, rendering contracts, focus, semantics and headless tests |
| [compost-macros](../crates/compost-macros/src) | Local Rust syntax lowering and builder generation |
| [compost-foundation](../crates/compost-foundation/src) | Shared layout, interaction and semantics modifiers |
| [compost-components](../crates/compost-components/src) | Layout primitives, Material 3 UI, text shaping and drawing pipelines |
| [compost-platform](../crates/compost-platform/src) and [compost-mobile](../crates/compost-mobile/src) | Platform services, plugins and mobile hosts |
| [compost-build](../crates/compost-build/src), [compost-i18n](../crates/compost-i18n/src) and [cargo-compost](../crates/cargo-compost/src) | Assets, localization, diagnostics, scaffolding and builds |
| [compost-shard](../crates/compost-shard/src) | Route and component boundaries |

## Defaults and scaling

Material 3 is the default look and interaction model for official controls, templates, and examples. Material 3 Expressive is part of the component roadmap. Applications may supply their own color, type and shape tokens through [MaterialTheme](../crates/compost-components/src/md3/theme.rs) and tune spacing, visible control size and layout density using modifiers and component parameters. Choose values for the target window, information density, input modes and accessibility settings. Keep legibility, focus indication and sufficient interaction target sizes while tuning visible density. Device DPI and user font scaling are independent of these design choices.

Foundation and runtime APIs remain design-system independent. Keep platform infrastructure in framework integration crates. Browser visuals use GPU-rendered canvas. Browser accessibility may expose an accessibility-only DOM bridge.

## Rendering constraints

The imported renderer uses wgpu and registered pipelines. [Frame encoding](../compost-ui/src/renderer/core/frame.rs) and [graphics contracts](../compost-ui/src/graphics/frame.rs) permit compute work. Browser adapter initialization and downlevel limits alone cannot establish that the registered pipelines will execute on WebGL2. Inventory supported pipeline requirements before adding fallback objects or changing render contracts. Preserve hardware-accelerated, on-demand rendering and ordinary Rust authoring.
