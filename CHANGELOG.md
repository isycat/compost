# Changelog

## 2026-12-29

### 0.3.6 of compost-ui

- `PopupNode::menu` makes a popup a menu: a press beside it only closes it, and does nothing to what lies there, but one press on the button of another menu goes over to that one. `popup::menu_trigger` marks such a button and says whether its menu is open.

### 0.3.5 of compost-ui

- A drag goes on once the pointer leaves the clip it began in, as in Compose: what a press began in is given the pointer's position wherever it goes. Before, a tab, a panel or a slider in a clipped place stopped following there.
- What a required size makes larger than its place is pressed on all of it where it clips itself to a shape too.
- `focus::is_window_focused` says whether the window has the keyboard, and `focus::save_focus` gives nothing once the focused control is disabled.
- A test that presses near clipped content needs `UiTest::record_scene`, as clips are known once they are drawn.

### 0.3.4 of compost-ui

- With the focus nowhere, an arrow key no longer moves it into the window. Only Tab does, as in Compose.

### 0.3.3 of compost-ui-components and 0.3.1 of compost-ui-platform

- `basic_text_field` opens a menu with Cut, Copy, Paste and Select all under a right press, as in Compose. Before, a right press did nothing. `TextContextMenuColors` sets its colors.
- Paste in a text field's menu works on the web too.
- `clipboard::read_text` reads the clipboard on every platform, the web included, and `clipboard::may_have_text` says whether there may be something to paste.

## 2026-12-28

### 0.3.3 of compost-ui and 0.3.2 of compost-ui-components

- What a required size makes larger than the place around it hears the pointer all over it, as in Compose. Before, it was only pressed within that place. A clip on the node still ends it there.
- A popup stands by its anchor within the anchor's own padding, as in Compose. Before, it stood outside that.
- What lies in a plain wrapper shows once a clip above it opens. Before, it could stay out of sight, as an action of a floating menu that opened again did.
- `text` has `strikethrough`, which draws a line through it.
- Lazy lists and grids have `content_padding_values`, for a padding that differs by side.
- Lazy grids have `whole_line_item`, an item that takes a whole line, as a heading does.
- A shadow keeps its own colour under spans that have theirs.
- A menu no longer cuts off the shadows of its groups, a resting pointer no longer opens the submenu of an item that is enabled again, the content of a compressed button group is sharp, and a tooltip's action lines up with its message.

### 0.1.3 of cargo-compost-ui

- The component checker knows the `whole_line_item` of a lazy grid as a place for components.

### 0.3.2 of compost-ui

- A background thread that writes a state after its window closed, or after the component that remembers it left, no longer panics. `set`, `set_if_changed` and `set_many` drop the value then, and `with` and `with_mut` do not run a callback that returns nothing.
- `State::try_get`, `State::try_with` and `State::try_with_mut` return `None` once the state is gone. Use them where a background thread reads a state that may be gone, as `get` still panics there.

## 2026-12-26

### 0.3.1 of compost-ui, compost-ui-components and compost-ui-foundation

- A gesture or `launch` that ends with its component or window can still use their state as it is dropped. Before, that panicked with "State points to freed slot".
- A `FocusRequester` on a node that takes no focus itself gives it to the first below that does, as in Compose. Before, the request did nothing.
- A finger presses what is smaller than 48 dp from beside it too, up to an area of 48 dp, as in Compose. What lies under the finger goes first, then the nearest. The mouse works as before.
- A press stays a click however far it moves within what it presses, as in Compose. It ends as it leaves that, or as something scrolls or drags with it. Before, 8 pixels ended it, and 5 for a finger. `TapGestureConfig::slop_px` has no limit unless set. A handler that scrolls with a finger tells so with `PointerChange::claim_scroll`, also where it is at its end.

## 2026-12-25

### 0.3.0 of compost-ui, compost-ui-components, compost-ui-foundation, compost-ui-platform and compost-ui-i18n

These follow 0.1. There is no 0.2 of them on crates.io.

- **Breaking:** observers of a node's place and size, such as `on_layout_coordinates`, `on_globally_positioned` and `on_layout_size_changed`, report what lies inside the layout modifiers before them, as in Compose. After padding they leave that padding out. Put the observer first to hear of the whole node.
- **Breaking:** `LazyListState::visible_items` leaves out items that have not been laid out yet.
- **Breaking:** `CompostConfig::sample_count` is 4 unless set, so that clips and slanted shapes have smooth edges.
- **Breaking:** `FileDrag::files` holds `DraggedFile`s, which a browser gives without a path. `LayoutCoordinates` and `TextStyle` have new fields.
- **Breaking:** compute filters get the scene in the encoding of `GraphicsDevice::scene_blend_space`, so blurs average encoded color as Compose does. `AlphaMask` has a new `Kept` variant, and `viewport_end_offset` tells the offered room.
- **Breaking:** `FocusProperties`, `SemanticsArgs`, `TextSpanStyle` and `TextInputProps` have new fields: `keeps_focus`, `on_click`, `font_family` and `leave_on_submit`. Parent coordinates in `LayoutCoordinates` count from inside what the parent scrolls or moves.
- **Breaking:** a focus callback on a node that takes no focus itself hears of the focus nearest below it.
- Two corners of one side share the length of the shortest edge at most, so that a low shape with large corners is round and not pointed.
- `ModifierExt::scrollable` scrolls a controller over a node whose content shows for itself where it is scrolled to.
- A focus group can keep the focus while it has it, as an open dialog does.
- A component that called a `Callback` while it was built is built again when that callback changes.
- What a node draws beyond itself shows even where the node is out of sight or has no size.
- Lines, outlines and shapes between two pixels cover their exact share of each, and a letter wider than its room is drawn whole.
- A page that is left ends its work and keeps its saveable state.
- Basic text fields whose caller holds the value, with undo, transformations that style what is typed, and styled spans.
- Scroll, list and grid states that tell what shows and can be scrolled, bringing nodes into view, and edge fades.
- Canvases draw past their node, take painters, outlined letters and slanted drawing, and keep text sharp at any place.
- Key and focus handling closer to Compose: key events by modifier, focus groups with exits, and focus on every press.
- File drops, backdrop blur, outer shadows, gradients with transparency, graphics layers, animated values, and gestures for several touches and double taps.
- Text wraps, truncates and falls back to other fonts where Compose does.

### 0.2.0 of compost-ui-cosmic-text and compost-ui-glyphon, 0.31.1 of compost-winit

- **Breaking:** cosmic-text's `ShapeGlyph` has a `space`, `LayoutLine` and `LayoutRun` have a `selection_top`, the components' `RectDef` can be `bare`, and winit tells of files moved over a window by `HoveredFileMoved`.
- Lines break and part as Compose breaks them, font axes can be set, and color emoji are scaled to their exact size.

### 0.1.2 of cargo-compost-ui

- New projects start with the 0.3.0 crates.
- The component checker reports animations that are remembered or run outside a component.

### Import

- Imported the native Rust UI framework and pinned source dependencies documented in [UPSTREAM.md](UPSTREAM.md).
- Established Compost package identities, the `#[compost]` macro, the `cargo compost` CLI and Material 3 as the default design system.
- Added local-source scaffolding through `cargo compost new --framework-path`.
- Documented initial capability and platform verification. Per-crate changelogs from the import record upstream releases.
