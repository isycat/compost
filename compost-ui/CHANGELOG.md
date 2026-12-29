# Changelog

## [v0.3.6] - 2026-12-29

- `PopupNode::menu` makes a popup a menu: a press beside it only closes it, and does nothing to what lies there, but one press on the button of another menu goes over to that one. `popup::menu_trigger` marks such a button and says whether its menu is open.

[v0.3.6]: https://github.com/isycat/compost/releases/tag/compost-ui-v0.3.6

## [v0.3.5] - 2026-12-29

- A drag goes on once the pointer leaves the clip it began in, as in Compose: what a press began in is given the pointer's position wherever it goes. Before, a tab, a panel or a slider in a clipped place stopped following there.
- What a required size makes larger than its place is pressed on all of it where it clips itself to a shape too.
- `focus::is_window_focused` says whether the window has the keyboard, and `focus::save_focus` gives nothing once the focused control is disabled.
- A test that presses near clipped content needs `UiTest::record_scene`, as clips are known once they are drawn.

[v0.3.5]: https://github.com/isycat/compost/releases/tag/compost-ui-v0.3.5

## [v0.3.4] - 2026-12-29

- With the focus nowhere, an arrow key no longer moves it into the window. Only Tab does, as in Compose.

[v0.3.4]: https://github.com/isycat/compost/releases/tag/compost-ui-v0.3.4

## [v0.3.3] - 2026-12-28

- What a required size makes larger than the place around it hears the pointer all over it, as in Compose. Before, it was only pressed within that place. A clip on the node still ends it there.
- A popup stands by its anchor within the anchor's own padding, as in Compose. Before, it stood outside that.
- What lies in a plain wrapper shows once a clip above it opens. Before, it could stay out of sight, as an action of a floating menu that opened again did.

[v0.3.3]: https://github.com/isycat/compost/releases/tag/compost-ui-v0.3.3

## [v0.3.2] - 2026-12-28

- A background thread that writes a state after its window closed, or after the component that remembers it left, no longer panics. `set`, `set_if_changed` and `set_many` drop the value then, and `with` and `with_mut` do not run a callback that returns nothing.
- `State::try_get`, `State::try_with` and `State::try_with_mut` return `None` once the state is gone. Use them where a background thread reads a state that may be gone, as `get` still panics there.

[v0.3.2]: https://github.com/isycat/compost/releases/tag/compost-ui-v0.3.2

## [v0.3.1] - 2026-12-26

- A gesture or `launch` that ends with its component or window can still use their state as it is dropped. Before, that panicked with "State points to freed slot".
- A `FocusRequester` on a node that takes no focus itself gives it to the first below that does, as in Compose. Before, the request did nothing.
- A finger presses what is smaller than 48 dp from beside it too, up to an area of 48 dp, as in Compose. What lies under the finger goes first, then the nearest. The mouse works as before.
- A press stays a click however far it moves within what it presses, as in Compose. It ends as it leaves that, or as something scrolls or drags with it. Before, 8 pixels ended it, and 5 for a finger. `TapGestureConfig::slop_px` has no limit unless set. A handler that scrolls with a finger tells so with `PointerChange::claim_scroll`, also where it is at its end.

[v0.3.1]: https://github.com/isycat/compost/releases/tag/compost-ui-v0.3.1

## [v0.3.0] - 2026-12-25

- **Breaking:** observers of a node's place and size, such as `on_layout_coordinates`, `on_globally_positioned` and `on_layout_size_changed`, report what lies inside the layout modifiers before them, as in Compose. After padding they leave that padding out. Put the observer first to hear of the whole node.
- **Breaking:** `CompostConfig::sample_count` is 4 unless set, so that clips and slanted shapes have smooth edges.
- **Breaking:** `FileDrag::files` holds `DraggedFile`s, which a browser gives without a path. `LayoutCoordinates` and `TextStyle` have new fields.
- **Breaking:** compute filters get the scene in the encoding of `GraphicsDevice::scene_blend_space`, so blurs average encoded color as Compose does. `AlphaMask` has a new `Kept` variant, and `viewport_end_offset` tells the offered room.
- **Breaking:** `FocusProperties`, `SemanticsArgs`, `TextSpanStyle` and `TextInputProps` have new fields: `keeps_focus`, `on_click`, `font_family` and `leave_on_submit`. Parent coordinates in `LayoutCoordinates` count from inside what the parent scrolls or moves.
- **Breaking:** a focus callback on a node that takes no focus itself hears of the focus nearest below it.
- A focus group can keep the focus while it has it, as an open dialog does.
- A component that called a `Callback` while it was built is built again when that callback changes.
- What a node draws beyond itself shows even where the node is out of sight or has no size.
- Lines, outlines and shapes between two pixels cover their exact share of each, and a letter wider than its room is drawn whole.
- A page that is left ends its work and keeps its saveable state.
- Key and focus handling closer to Compose: key events by modifier, focus groups with exits, and focus on every press.
- File drops, backdrop blur, outer shadows, gradients with transparency, graphics layers, animated values, and gestures for several touches and double taps.

[v0.3.0]: https://github.com/isycat/compost/releases/tag/compost-ui-v0.3.0

# Upstream release history

This is the historical changelog imported from upstream. See the [Compost changelog](../CHANGELOG.md) for Compost releases.

## [v4.0.0] - 2026-11-24

- Embed native controls with `platform_view` on desktop, mobile, and web. Desktop hosts route input and compose native views in scene order; AppKit now shows mounted views correctly.
- Use `popup` for anchored layers with dismissal, focus handling, and Android predictive back. Pointer input no longer steals focus from a descendant that handled the press.
- **Breaking:** `render::Command` now includes a native platform-view boundary. Update exhaustive matches to handle the new variant; it is not a draw or compute command.

[v4.0.0]: https://github.com/tessera-ui/tessera/compare/tessera-ui-v3.0.0...tessera-ui-v4.0.0

## [v3.0.0] - 2026-11-16

Tessera 3 introduces typed component props, reactive state, and modifiers for
layout, input, and drawing. The breaking changes below explain how to migrate
application and component code from 2.x.

### Breaking changes

- **Components take named props and return builders.** `#[tessera]` functions
  declare owned parameters instead of an args struct and `impl FnOnce()`
  children. Required parameters become entry arguments; `Option<T>` parameters
  become setters, with defaults resolved in the body (`#[default(...)]` and
  `derive(Prop)` are gone). Child content is a `RenderSlot` /
  `RenderSlotWith<T>` and actions are `Callback` / `CallbackWith<T, R>`; each
  gets a closure setter and a `*_shared` setter. Configure a call through its
  returned builder; setters panic after that call has been built.
  `#[tessera]` no longer accepts arguments.

  ```rust
  // 2.x
  #[tessera]
  fn card(args: impl Into<CardArgs>, child: impl FnOnce()) { /* ... */ }
  card(CardArgs { padding: Dp(8.0), ..Default::default() }, || { /* ... */ });

  // 3.0
  #[tessera]
  pub fn card(#[prop(into)] title: String, padding: Option<Dp>, child: Option<RenderSlot>) {
      let padding = padding.unwrap_or(Dp(8.0));
      // ...
      if let Some(child) = child {
          child.render();
      }
  }
  card("Title").padding(Dp(8.0)).child(|| { /* ... */ });
  ```

- **Layout uses policies and modifiers.** `measure_node`, `place_node`,
  injected `measure` / `input_handler` closures, `DimensionValue`, and
  `width` / `height` args fields are replaced by
  `tessera_ui::layout::layout(policy)`, which emits a layout node configured
  with `.modifier(..)`, `.draw(..)`, and `.child(..)`. Implement
  `LayoutPolicy::measure` with `MeasureScope` / `LayoutChild` and return a
  `LayoutResult`; constraints are interval-based `AxisConstraint`s. Size,
  padding, and alignment come from `Modifier` chains (see
  `tessera_foundation::modifier::ModifierExt`). `group()` attaches semantics,
  focus, or input to content laid out by an enclosing layout. A component that
  emits nodes must use one of these primitives; modifiers attach only to the
  node it emits. `PxPosition` coordinates are now `f32`.
- **State is remembered per call.** Use `remember` / `remember_with_key`
  (returning copyable `State<T>` handles) instead of passing `Arc` state
  through args; `retain` keeps state while its call is absent. Screen-level
  data lives in models: implement `ModelInit`, take a `Model<T>` parameter, and
  access it with `with` / `with_mut`. `State::new` is only valid in model
  initializers.
- **Context.** `provide_context(value, || ..)` takes a value (`T: PartialEq`).
  `use_context::<T>()` returns `Option<Context<T>>` and consumers see updates
  when the provided value changes.
- **Async and time.** Use `Task` handles (cancelled on drop) with
  `spawn(Dispatcher::{Ui, Io, Default}, future)`, `on(dispatcher, future)`,
  `spawn_local`, and composition-scoped `launch(key, future)` /
  `launch_once(future)`. Animations await `with_frame_time(|now| ..)` in a
  launched task; builds and input handlers do not read a clock.
- **Entry points.** Replace `Renderer::run(app, |registry| ..register_pipelines..)`
  and per-platform setup with one shared entry function. The attribute
  generates the Android entry point; `main` calls `run().run_desktop()`
  (`run_ios()` on iOS) and web builds call `run().run_web()`:

  ```rust
  #[tessera_ui::entry]
  pub fn run() -> EntryPoint {
      EntryPoint::new(app).package(tessera_components::ComponentsPackage)
  }
  ```

  Plugins are registered as instances on the entry, are session-local (no
  `Send + Sync`), and are accessed through `with_plugin`.
- **Input and focus.** Event handling attaches through modifiers with typed
  `PointerInput`, `KeyboardInput`, `ImeInput`, and `ClipboardInput` contexts.
  `Focus` is replaced by `FocusRequester`, focus groups and scopes, and the
  free functions in `tessera_ui::focus`; `FocusModifierExt` and
  `CursorModifierExt` are imported from `tessera_ui::modifier`.
- **Custom rendering uses `tessera_ui::render`.** Draw and compute commands
  describe geometry and sampling regions. Register them through a
  `RenderModule` or `TesseraPackage`; UI draw pipelines use
  `tessera_ui::render::ui_stencil_state()` for clipping.
- **Assets.** Generated assets are `tessera_ui::Asset` values loaded
  asynchronously with `Resource::load(source, decode)`; `Source` is `Asset` or
  `Memory` bytes, and decoders receive `tessera_ui::asset::Bytes`.
- **Moved out of `tessera-ui`.** The router is in `tessera-shard`; the
  `Clipboard` service is `tessera_platform::Clipboard`; the `shard` macro and
  `tessera_ui_shard` are no longer re-exported.
- **Dependencies.** wgpu 30, AccessKit 0.25 types in the accessibility API,
  and Tessera's maintained `winit` fork (re-exported as `tessera_ui::winit`).
  Android uses `GameActivity` instead of `NativeActivity`.
- `TesseraConfig` gained fields such as `window`, `web`, and
  `max_non_sampler_bindings`; build it with `..Default::default()` or from the
  generated `res::application()`.

### Added

- `key` for stable identity in dynamic lists, and `retain` /
  `retain_with_key` for state that survives navigation.
- Shape clipping for rounded and elliptical masks (exposed as the
  `clip_shape` modifier in `tessera-foundation`); hit testing honors the same
  shapes.
- Accessibility semantics with roles, actions, and modal, selected, invalid,
  disclosure, and orientation states, published through AccessKit.
- Web (WebAssembly) support with `EntryPoint::run_web`, iOS support with
  UIKit integration, and Android system and predictive back
  (`tessera_ui::system_back`).
- Window insets for safe areas and keyboard occlusion
  (`tessera_ui::window_insets`), and `WindowConfig` options for
  undecorated windows, integrated title bars, application IDs, and icons.
- IME sessions synchronized across native and web platforms, and clipboard
  actions routed to focused editors.
- `testing` feature with `testing::UiTest` for layout-only or GPU-rendered
  frames with virtual time, input injection, accessibility queries, and pixel
  readback.
- `headless` feature with `headless::HeadlessRenderer` and
  `EntryPoint::into_headless` for offscreen rendering and scripted sessions.
- `profiling` feature with per-component build, layout, and render timings
  and opt-in GPU timestamps; `debug-dirty-overlay` feature to visualize
  rebuilt regions.
- Wheel scrolling normalized across platforms, nested scroll dispatch, and
  touch inertia.
- Modifier-owned asynchronous pointer input with `pointer_input(key, detector)`
  and `pointer_input_once(detector)`. A key change or detachment cancels the
  task; unchanged keys retain the running closure, so capture state handles for
  live values. `PointerInputScope` supports sampled events, same-dispatch
  consumption across Initial/Main/Final passes, and frame-clock long presses.
  Use the shared detectors in `tessera_foundation::pointer_gestures` for common
  gestures.

### Fixed

- Improved app startup across Linux systems and graphics adapters.
- Nested clip rectangles intersect correctly.
- Child taps do not activate ancestor click handlers, while drag and scroll
  observers still receive the press. Ordinary focus changes preserve held
  pointer presses.
- Passive input barriers stop propagation without canceling descendant gestures,
  including taps followed by a final position update on the web.

### Performance

- Less rendering work for idle interfaces, small updates, and effects that
  sample a limited area.
- Lower GPU memory use and less memory overhead when loading packaged assets.
- Smoother window resizing on Windows.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v2.5.0...tessera-ui-v3.0.0)

## [v2.5.0] - 2025-11-18 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v2.4.1...tessera-ui-v2.5.0)

## [v2.4.1] - 2025-11-17 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v2.4.0...tessera-ui-v2.4.1)

## [v2.4.0] - 2025-11-15 +08:00

### Changes

- Screen readers can navigate Tessera interfaces through AccessKit.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v2.3.0...tessera-ui-v2.4.0)

## [v2.3.0] - 2025-11-08 +08:00

### Changes

- Inertial scrolling now has a speed limit.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v2.2.0...tessera-ui-v2.3.0)

## [v2.2.0] - 2025-11-03 +08:00

### Changes

- `Dp` supports multiplication and division by floating-point values.
- Improved touch responsiveness and blur rendering.
- Fixed Android apps freezing after returning from the background.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v2.1.0...tessera-ui-v2.2.0)

## [v2.1.0] - 2025-09-22 +08:00

### Changes

- Draw and compute pipelines can be registered directly with the renderer.
- Rendering recovers when a window surface is lost or outdated.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v2.0.0...tessera-ui-v2.1.0)

## [v2.0.0] - 2025-09-17 +08:00

### Changes

- Rounded rectangle corner radii use `Dp`.
- Clipping applies consistently to drawing and input.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.13.2...tessera-ui-v2.0.0)

## [v1.13.2] - 2025-09-15 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.13.1...tessera-ui-v1.13.2)

## [v1.13.1] - 2025-09-13 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.13.0...tessera-ui-v1.13.1)

## [v1.13.0] - 2025-09-12 +08:00

### Changes

- Added `TEAL` and `ORANGE` color constants.
- Clipping now applies to custom drawing and fluid-glass effects.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.12.1...tessera-ui-v1.13.0)

## [v1.12.1] - 2025-09-07 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.12.0...tessera-ui-v1.12.1)

## [v1.12.0] - 2025-09-06 +08:00

### Changes

- Added a bottom navigation component and simplified the routing API.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.11.2...tessera-ui-v1.12.0)

## [v1.11.2] - 2025-09-05 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.11.1...tessera-ui-v1.11.2)

## [v1.11.1] - 2025-09-04 +08:00

### Changes

- Improved frame synchronization and window resizing behavior.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.11.0...tessera-ui-v1.11.1)

## [v1.11.0] - 2025-09-04 +08:00

### Changes

- Added a shared entry-point API for starting Tessera apps.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.10.2...tessera-ui-v1.11.0)

## [v1.10.2] - 2025-08-26 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.10.1...tessera-ui-v1.10.2)

## [v1.10.1] - 2025-08-25 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.10.0...tessera-ui-v1.10.1)

## [v1.10.0] - 2025-08-15 +08:00

### Changes

- Components gained clipping to prevent content from drawing outside their bounds.
- The calculator example gained switchable visual styles.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.9.1...tessera-ui-v1.10.0)

## [v1.9.1] - 2025-08-08 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.9.0...tessera-ui-v1.9.1)

## [v1.9.0] - 2025-08-08 +08:00

### Changes

- Added declarative routing with route-scoped state.
- `TesseraConfig` supports a custom window title.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.8.1...tessera-ui-v1.9.0)

## [v1.8.1] - 2025-08-03 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.8.0...tessera-ui-v1.8.1)

## [v1.8.0] - 2025-08-02 +08:00

### Changes

- Glass component borders gained a beveled highlight.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.7.0...tessera-ui-v1.8.0)

## [v1.7.0] - 2025-07-31 +08:00

### Changes

- Unified cursor position APIs and added event-blocking modifiers.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.6.0...tessera-ui-v1.7.0)

## [v1.6.0] - 2025-07-29 +08:00

### Changes

- Scrollbars support overlay and alongside layouts, with an always-visible default.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v1.5.2...tessera-ui-v1.6.0)

## [v1.5.2] - 2025-07-28 +08:00

[Compare with previous release](https://github.com/shadow3aaa/tessera/compare/tessera-ui-v1.5.1...tessera-ui-v1.5.2)

## [v1.5.1] - 2025-07-25 +08:00

[Compare with previous release](https://github.com/shadow3aaa/tessera/compare/tessera-ui-v1.5.0...tessera-ui-v1.5.1)

## [v1.5.0] - 2025-07-25 +08:00

### Changes

- Added color interpolation, `Dp::ZERO`, and arithmetic operations for `Dp` and `Px`.

[Compare with previous release](https://github.com/shadow3aaa/tessera/compare/tessera-ui-v1.4.0...tessera-ui-v1.5.0)

## [v1.4.0] - 2025-07-25 +08:00

### Changes

- Added clipboard clearing and Android clipboard support.

[Compare with previous release](https://github.com/shadow3aaa/tessera/compare/tessera-ui-v1.3.0...tessera-ui-v1.4.0)

## [v1.3.0] - 2025-07-24 +08:00

### Changes

- Added convenient `DimensionValue` constants.

[Compare with previous release](https://github.com/shadow3aaa/tessera/compare/tessera-ui-v1.2.0...tessera-ui-v1.3.0)

## [v1.2.0] - 2025-07-24 +08:00

### Changes

- Added a cross-platform clipboard API.

[Compare with previous release](https://github.com/shadow3aaa/tessera/compare/tessera-ui-v1.1.0...tessera-ui-v1.2.0)

## [v1.1.0] - 2025-07-23 +08:00

### Changes

- Added helpers for implementing custom measurement behavior.

[Compare with previous release](https://github.com/shadow3aaa/tessera/compare/tessera-ui-v1.0.0...tessera-ui-v1.1.0)

## [v1.0.0] - 2025-07-21 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v0.5.0...tessera-ui-v1.0.0)

## [v0.5.0] - 2025-07-21 +08:00

### Changes

- Keyboard modifier state is available for shortcut handling.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v0.4.0...tessera-ui-v0.5.0)

## [v0.4.0] - 2025-07-20 +08:00

### Changes

- Added a callback for window close requests.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v0.3.0...tessera-ui-v0.4.0)

## [v0.3.0] - 2025-07-20 +08:00

### Changes

- Added window minimize notifications and close callbacks.
- Window managers handle resize cursors at window edges.

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v0.2.1...tessera-ui-v0.3.0)

## [v0.2.1] - 2025-07-19 +08:00

[Compare with previous release](https://github.com/tessera-ui/tessera/compare/tessera-ui-v0.2.0...tessera-ui-v0.2.1)
