# Public API map

Read the relevant public module documentation for signatures, defaults, feature
gates, and platform support. Use `cargo doc --open` in the application workspace.

| Task | Public API entry points |
| --- | --- |
| Startup and configuration | `compost_ui::EntryPoint`, `RuntimeSession`, `WeakRuntimeSession`, `EntryRegistry`, `CompostPackage`, `renderer::CompostConfig`; `compost_components::ComponentsPackage` |
| Composition and configuration | `compost_ui::compost`, generated component handles, `Callback`, `CallbackWith`, `RenderSlot`, `RenderSlotWith`; component module entrypoints |
| State and inherited visual defaults | `compost_ui::{State, Model, ModelInit, ModelStore, ModelStoreScope, remember, remember_with_key, retain, retain_with_key, key, Context, provide_context, use_context}` |
| Layout and geometry | `compost_components::{row, column, boxed, flow_row, flow_column, modifier}`; `compost_ui::{Dp, Px, AxisConstraint, Constraint, geometry}`; `compost_foundation::{modifier, alignment, shape_def}` |
| Controls and virtualization | Material control modules and their controller types in `compost_components::md3`, including `lazy_list`, `lazy_grid`, `lazy_staggered_grid`, and `scrollable`; `compost_components::pager`; experimental `compost_components::experiment::hig::glass` |
| Visuals and assets | `compost_components::{painter, image, image_vector}`; `compost_components::md3::{theme, icon, material_icons, shadow}`; `compost_ui::{color, asset}`; `compost_build` asset generation |
| Input, focus, and semantics | `compost_ui::{PointerInput, KeyboardInput, ImeInput, ClipboardInput, focus, accessibility}`; `compost_foundation::modifier` interaction, input, and semantics extensions |
| Text editing | `compost_components::md3::{text, text_input, text_field}`; editor controllers and documented transforms |
| Localization | `compost_i18n::{Catalog, I18n, FluentValue, LanguageIdentifier, langid}`; generated `res::{I18N, i18n}` |
| Overlays and navigation | `compost_ui::popup::{popup, PopupPositionPolicy}`; `compost_components::md3::{dialog, menus, tooltip, bottom_sheet, side_sheet, snackbar, navigation_bar, navigation_rail, navigation_drawer}`; `compost_shard::{shard, router}` |
| Tasks and animation | `compost_ui::{launch, launch_once, spawn, spawn_local, on, Task, Dispatcher, with_frame_time, with_input_frame_time}` |
| Platform integration | `compost_platform::{PlatformPackage, clipboard, window}`; `compost_ui::{Plugin, PluginContext, with_plugin}`; native views via `compost_ui::platform_view::{platform_view, PlatformViewFactory}` |
| Public extensions | `compost_ui::{modifier, Plugin}`; `compost_ui::render::{RenderModule, PipelineContext, DrawCommand, DrawablePipeline, ComputeCommand, ComputablePipeline}`; documented sampling, clipping, and resource contracts |
| Build and verification | `cargo compost-ui` commands; `compost_ui::{testing, headless, profiler}` with their feature gates |
