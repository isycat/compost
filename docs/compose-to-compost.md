# From Compose to Compost

Port a Compose Multiplatform screen by following its state, layout and actions.
The examples below use Material 3. Start with a working counter, then use the
index to find a particular Kotlin call or add the remaining examples to the
same Rust project.

| If your Kotlin usesâ€¦ | Start here |
| --- | --- |
| `application`, `Window`, `MaterialTheme`, `@Composable` | [Run a counter](#run-a-counter) |
| `remember`, `mutableStateOf`, delegated `by`, `onClick` | [Run a counter](#run-a-counter) |
| `Modifier`, `Box`, `Row`, `Column`, `weight`, `Arrangement` | [Measure and place children](#measure-and-place-children) |
| `content: @Composable () -> Unit`, `onValueChange` | [Pass content and actions](#pass-content-and-actions) |
| `Checkbox`, `Switch`, `Slider`, derived values | [Share a value between controls](#share-a-value-between-controls) |
| `OutlinedTextField`, single-line input, submit | [Edit a draft](#edit-a-draft) |
| `key`, `remember(id)`, `LazyColumn`, `verticalScroll` | [Keep identity when lists change](#keep-identity-when-lists-change) |
| `MaterialTheme.typography`, `CompositionLocalProvider` | [Inherit styles and defaults](#inherit-styles-and-defaults) |
| `LaunchedEffect`, `DisposableEffect`, `rememberSaveable` | [Choose a lifetime](#choose-a-lifetime) |
| `AnimatedVisibility`, `fadeIn`, `fadeOut` | [Animate a change](#animate-a-change) |
| `onNodeWithText`, `performClick`, semantics | [Test the interaction](#test-the-interaction) |
| A port looks right but behaves differently | [Review a port](#review-a-port) |

## Run a counter

The button starts at zero. Each activation increments the count and updates
the button's visible name. The window owns the composition and the counter
owns the state.

### Compose Multiplatform

```kotlin
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.window.Window
import androidx.compose.ui.window.application

@Composable
fun Counter() {
    var count by remember { mutableStateOf(0) }
    Button(onClick = { count++ }) {
        Text("Clicks: $count")
    }
}

fun main() = application {
    Window(onCloseRequest = ::exitApplication) {
        MaterialTheme { Counter() }
    }
}
```

### Compost

Create a Rust binary with `cargo new --edition 2024 counter`. Add these entries
under `[dependencies]` in `counter/Cargo.toml`. The aliases match the Rust
library names. The `testing` feature is for the interaction test below.

```toml
compost-ui = { version = "=0.1.4", features = ["testing"] }
compost-components = { package = "compost-ui-components", version = "=0.1.2" }
compost-foundation = { package = "compost-ui-foundation", version = "=0.1.0" }
```

Replace `src/main.rs` with this file. Run `cargo run` from `counter`.

```rust
use compost_components::{
    ComponentsPackage,
    md3::{button::button, text::text, theme::material_theme},
};
use compost_ui::{EntryPoint, compost, remember};

#[compost]
fn counter() {
    let count = remember(|| 0_u32);
    button()
        .on_click(move || count.set(count.get() + 1))
        .child(move || {
            text(format!("Clicks: {}", count.get()));
        });
}

fn main() {
    EntryPoint::new(|| {
        material_theme().child(|| {
            counter();
        });
    })
    .package(ComponentsPackage::new())
    .run_desktop()
    .expect("open counter window");
}
```

`remember` returns a `State<u32>` handle. Both closures capture a copy of the
same handle. The click handler reads the latest value when it runs. The text
reads the value during composition, so Compost observes that dependency and
updates the readout. Capturing `let old = count.get()` in the handler would
instead capture a number that can go stale.

A call such as `button()` registers a use and returns a builder for that use.
Finish configuring the builder during the same composition. Keep state or a
controller for later changes. A component function can emit several children
without adding a layout node.

**Using the rest of the guide.** Append any of the following Rust blocks to
`src/main.rs`. Each includes its additional imports. To display an example,
replace the `counter();` call inside the theme with the example's entry call.
The Kotlin blocks assume the usual Compose Material 3, runtime, foundation,
layout and UI imports. Each pair focuses on the same observable action.
Platform window chrome, default theme selection and typography can differ.

## Measure and place children

`Summary` gives the title the space left after measuring the action. The row
uses 12 dp of horizontal padding, 8 dp of vertical padding and an 8 dp gap.
Call `summary();` to display it.

```kotlin
@Composable
fun Summary() {
    var saved by remember { mutableStateOf(false) }
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(if (saved) "Saved" else "Draft", Modifier.weight(1f))
        Button(onClick = { saved = true }, enabled = !saved) { Text("Save") }
    }
}
```

```rust
#[compost]
fn summary() {
    use compost_components::{alignment::CrossAxisAlignment, row::row};
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Dp, Modifier};
    let saved = remember(|| false);
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding_symmetric(Dp(12.), Dp(8.)),
        )
        .item_spacing(Dp(8.))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(if saved.get() { "Saved" } else { "Draft" }).modifier(Modifier::new().weight(1.));
            button()
                .enabled(!saved.get())
                .on_click(move || saved.set(true))
                .child(|| {
                    text("Save");
                });
        });
}
```

Keep the modifier chain in source order. The first modifier wraps the next.
In this pair the outer 8 dp stays outside the blue background. The inner
12 dp is blue. Reversing the two padding calls changes the painted bounds
even though the sum stays the same.

```kotlin
@Composable
fun Badge() {
    Box(Modifier.padding(8.dp).background(Color.Blue).padding(12.dp)) {
        Text("New", color = Color.White)
    }
}
```

```rust
#[compost]
fn badge() {
    use compost_components::{boxed::boxed, modifier::ModifierExt as _};
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Color, Dp, Modifier};
    boxed()
        .modifier(
            Modifier::new()
                .padding_all(Dp(8.))
                .background(Color::from_srgba8(0, 0, 255, 255))
                .padding_all(Dp(12.)),
        )
        .children(|| {
            text("New").color(Color::WHITE);
        });
}
```

| Compose | Compost | Check |
| --- | --- | --- |
| `Modifier.size(48.dp)` | `Modifier::new().size(Dp(48.), Dp(48.))` | Parent constraints still apply. |
| `fillMaxSize()` | `fill_max_size()` | The parent must offer a finite size. |
| `weight(1f, fill = false)` | `weight_with_fill(1., false)` | Apply to the direct row or column child. |
| `Arrangement.SpaceBetween` | `MainAxisAlignment::SpaceBetween` | Set with `.main_axis_alignment(...)`. |
| `Box { â€¦ }` | `boxed().children(...)` | Children overlap. Use `column` to stack vertically. |
| `padding(horizontal = x, vertical = y)` | `padding_symmetric(x, y)` | Horizontal comes first. |
| `Modifier.clickable { â€¦ }.padding(...)` | `.clickable(args).padding_all(...)` | Padding is inside the hit area. |

Import `compost_foundation::modifier::ModifierExt` for sizing, layout,
semantics and input. Import `compost_components::modifier::ModifierExt` for
backgrounds and borders. Material scroll modifiers have their own extension
trait in `compost_components::md3::modifier`. `as _` enables methods without
introducing multiple names called `ModifierExt`.

## Pass content and actions

A slot tells the parent **what to render**. An action tells the caller **what
happened**. The parent chooses when to expand the slot. Call `save_action();`.

```kotlin
@Composable
fun Action(onRun: () -> Unit, content: @Composable () -> Unit) {
    Button(onClick = onRun) { content() }
}

@Composable
fun SaveAction() {
    var saved by remember { mutableStateOf(false) }
    Action(onRun = { saved = true }) {
        Text(if (saved) "Saved" else "Save")
    }
}
```

```rust
use compost_ui::{Callback, RenderSlot};

#[compost]
fn action(on_run: Callback, content: RenderSlot) {
    button().on_click_shared(on_run).child_shared(content);
}

#[compost]
fn save_action() {
    let saved = remember(|| false);
    action(
        move || saved.set(true),
        move || {
            text(if saved.get() { "Saved" } else { "Save" });
        },
    );
}
```

| Kotlin parameter | Rust component parameter | Caller |
| --- | --- | --- |
| `label: String` | `#[prop(into)] label: String` | Pass `"Save"` at entry. |
| `enabled: Boolean = true` | `enabled: Option<bool>` | Use `.enabled(false)`. Resolve `enabled.unwrap_or(true)` in the component. |
| `onClick: () -> Unit` | `on_click: Callback` | Pass a closure. Invoke an owned action with `.call()`. |
| `onChange: (Int) -> Unit` | `on_change: CallbackWith<i32>` | Invoke with `.call(next)`. |
| `content: @Composable () -> Unit` | `content: RenderSlot` | Forward an existing slot through `.child_shared(content)`. |
| `item: @Composable (Int) -> Unit` | `item: RenderSlotWith<usize>` | Receive an index in a rendering closure. |

The `#[compost]` macro turns required parameters into entry arguments and
optional parameters into setters. Use `.on_click(...)` for an ordinary closure
and `.on_click_shared(...)` to forward a handle. A click handler can change
state. It cannot call `text`, `remember` or another composition-only function.
Render the resulting UI in the next composition.

## Share a value between controls

This screen has one owner for the enabled flag and the current volume.
Muting hides the slider and preserves the volume. The numeric readout updates
as the thumb moves. Call `volume_panel();`.

```kotlin
@Composable
fun VolumePanel() {
    var enabled by remember { mutableStateOf(true) }
    var volume by remember { mutableStateOf(50f) }
    Column {
        Text(if (enabled) "Sound on" else "Muted")
        Switch(checked = enabled, onCheckedChange = { enabled = it },
            modifier = Modifier.semantics { contentDescription = "Sound" })
        if (enabled) {
            Text("Volume: ${volume.toInt()}")
            Slider(value = volume, onValueChange = { volume = it },
                valueRange = 0f..100f,
                modifier = Modifier.semantics { contentDescription = "Volume" })
        }
    }
}
```

```rust
use compost_components::{
    column::column,
    md3::{slider::slider, switch::switch},
};

#[compost]
fn volume_panel() {
    let enabled = remember(|| true);
    let volume = remember(|| 50_f32);
    column().children(move || {
        text(if enabled.get() { "Sound on" } else { "Muted" });
        switch(enabled.get())
            .accessibility_label("Sound")
            .on_toggle(move |next| enabled.set(next));
        if enabled.get() {
            text(format!("Volume: {}", volume.get() as i32));
            slider(volume)
                .accessibility_label("Volume")
                .value_range(0.0..=100.0)
                .on_change(move |next| volume.set(next));
        }
    });
}
```

`switch` and `checkbox` receive the current Boolean. `slider` accepts a state
handle here. Check each control's signature before deciding whether to pass
`value` or `value.get()`. Derive cheap readouts from the owner. Keeping a
second copy of the label in state creates an extra update path.

## Edit a draft

This field owns a draft that starts empty. Typing updates the preview
immediately. Pressing Apply commits the trimmed string. Call `draft_editor();`.

```kotlin
@Composable
fun DraftEditor() {
    var draft by remember { mutableStateOf("") }
    var applied by remember { mutableStateOf("") }
    Column {
        OutlinedTextField(
            value = draft, onValueChange = { draft = it },
            label = { Text("Name") }, singleLine = true
        )
        Text("Preview: $draft")
        Button(onClick = { applied = draft.trim() }) { Text("Apply") }
        Text("Applied: $applied")
    }
}
```

```rust
use compost_components::md3::text_field::{TextFieldLineLimit, text_field};

#[compost]
fn draft_editor() {
    use compost_components::column::column;
    let draft = remember(String::new);
    let applied = remember(String::new);
    column().children(move || {
        text_field()
            .outlined()
            .label("Name")
            .line_limit(TextFieldLineLimit::SingleLine)
            .on_change(move |next: String| {
                draft.set(next.clone());
                next
            });
        text(draft.with(|s| format!("Preview: {s}")));
        button()
            .on_click(move || applied.set(draft.with(|s| s.trim().to_owned())))
            .child(|| {
                text("Apply");
            });
        text(applied.with(|s| format!("Applied: {s}")));
    });
}
```

The Compost field keeps the editing buffer. Its `on_change` returns the
accepted string. Here the draft mirrors accepted edits and nothing outside
the editor changes it. This distinction matters for a reset button or a
server update. `initial_text` seeds an editor. Use the field's
[controller and value API](../crates/compost-components/src/md3/text_field.rs)
when edits come from elsewhere or selection and IME composition matter.
Test pasting, deleting, selecting and committing composed characters.

## Keep identity when lists change

Insert a row at the front of a list of checkboxes. If the key is the index,
a checked state can move to a different record. Use a stable unique ID and
keep the key provider free of UI calls. Call `tasks(vec![(7, "Read".into()),
(9, "Write".into())]);`.

```kotlin
@Composable
fun Tasks(rows: List<Pair<Int, String>>) {
    LazyColumn(Modifier.height(240.dp)) {
        items(rows, key = { it.first }) { (_, title) ->
            var done by remember { mutableStateOf(false) }
            Row {
                Checkbox(checked = done, onCheckedChange = { done = it },
                    modifier = Modifier.semantics { contentDescription = title })
                Text(title)
            }
        }
    }
}
```

```rust
#[compost]
fn tasks(rows: Vec<(i32, String)>) {
    use compost_components::{
        md3::{checkbox::checkbox, lazy_list::lazy_column},
        row::row,
    };
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Dp, Modifier};

    let ids: Vec<_> = rows.iter().map(|r| r.0).collect();
    lazy_column()
        .modifier(Modifier::new().height(Dp(240.)))
        .items_with_key_shared(
            rows.len(),
            move |i| ids[i],
            move |i: usize| {
                let title = rows[i].1.clone();
                let done = remember(|| false);
                row().children(move || {
                    checkbox(done.get())
                        .accessibility_label(title.clone())
                        .on_toggle(move |next| done.set(next));
                    text(title.clone());
                });
            },
        );
}
```

The two `move` closures own different data. For large collections share an
immutable snapshot instead of copying the records twice. Keys identify a
row while the runtime retains it. For durable completion state, put a set of
completed IDs in the parent or model. Verify the state after scrolling away,
returning, reordering and removing an item.

For a short, eagerly composed list, use a finite viewport and one scroll
controller. Here `key` identifies the subtree and `remember_with_key` would
instead reset a particular remembered value when its key changes.

```kotlin
@Composable
fun Notes(ids: List<Int>) {
    Column(Modifier.height(160.dp).verticalScroll(rememberScrollState())) {
        ids.forEach { id -> key(id) { Text("Note $id") } }
    }
}
```

```rust
#[compost]
fn notes(ids: Vec<i32>) {
    use compost_components::{
        column::column,
        md3::{modifier::ModifierExt as _, scrollable::ScrollableController},
    };
    use compost_foundation::modifier::ModifierExt as _;
    use compost_ui::{Dp, Modifier, key};

    let scroll = remember(ScrollableController::new);
    column()
        .modifier(Modifier::new().height(Dp(160.)).vertical_scroll(scroll))
        .children(move || {
            for &id in &ids {
                key(id, || {
                    text(format!("Note {id}"));
                });
            }
        });
}
```

## Inherit styles and defaults

Use theme roles for appearance and a scoped context for a shared default.
Here a nested group requests compact headings. The default outside that
group is a normal title. Call `compact_heading();`.

```kotlin
val LocalCompact = compositionLocalOf { false }

@Composable
fun Heading() {
    val type = MaterialTheme.typography
    Text("Activity", style = if (LocalCompact.current) type.bodyMedium else type.titleLarge)
}

@Composable
fun CompactHeading() {
    CompositionLocalProvider(LocalCompact provides true) { Heading() }
}
```

```rust
#[derive(Clone, Copy, PartialEq)]
struct Compact(bool);

#[compost]
fn heading() {
    use compost_components::md3::theme::MaterialTheme;
    use compost_ui::use_context;
    let compact = use_context::<Compact>().is_some_and(|c| c.get().0);
    let theme = use_context::<MaterialTheme>().expect("wrap the screen in material_theme");
    text("Activity").style(theme.with(|t| {
        if compact {
            t.typography.body_medium.clone()
        } else {
            t.typography.title_large.clone()
        }
    }));
}

#[compost]
fn compact_heading() {
    compost_ui::provide_context(Compact(true), || {
        heading();
    });
}
```

Compost looks up context by Rust type. Give two independent Boolean defaults
different types. Use props for a particular child's data and actions. To match
an existing design, compare the actual root color scheme, type scale, font
files, weight, locale and user font scaling before adjusting a child.

## Choose a lifetime

A change of account should cancel the previous pending action. A change to an
unrelated UI value should leave it running. This small example waits one
frame before revealing a status. Call `account_status(7);`.

```kotlin
@Composable
fun AccountStatus(id: Int) {
    var ready by remember(id) { mutableStateOf(false) }
    LaunchedEffect(id) {
        withFrameNanos { }
        ready = true
    }
    Text(if (ready) "Account $id" else "Opening")
}
```

```rust
#[compost]
fn account_status(id: i32) {
    use compost_ui::{launch, remember_with_key, with_frame_time};
    let ready = remember_with_key(id, || false);
    launch(id, async move {
        with_frame_time(|_| ()).await;
        ready.set(true);
    });
    text(if ready.get() {
        format!("Account {id}")
    } else {
        "Opening".into()
    });
}
```

The two keys have different jobs. The first discards the old value. The
second replaces the running future. Dropping a future cannot undo work a
remote service has already accepted.

| Need | Compose starting point | Compost choice |
| --- | --- | --- |
| Local value | `remember { mutableStateOf(...) }` | `remember(|| ...)` inside a component |
| Reset on identity change | `remember(id)` | `remember_with_key(id, ...)` |
| One task per mounted call | `LaunchedEffect(Unit)` | `launch_once(async move { ... })` |
| Cancel and restart | `LaunchedEffect(query, filter)` | `launch((query, filter), future)` with owned keys |
| Cleanup on removal | `DisposableEffect` with `onDispose` | Own a registration guard with `Drop` in remembered state. Check `State::is_alive` before accessing other state during teardown. |
| Background thread that may outlive the window | A late read or write of `MutableState` is harmless | A late write is dropped. Read with `State::try_get` or `try_with`, which return `None` once the state is gone. |
| Work owned by a feature | ViewModel and coroutine scope | `ModelInit`, `ModelStore` and an owned `Task`. Dropping a task cancels it. |
| Restore after restart | `rememberSaveable` or saved state | Define what to serialize and restore through the application's persistence layer. `remember` alone supplies no process persistence. |

Use `State::new` only in a model initializer. Never store a component's
remembered state in a longer-lived model. Read large values with `with`,
keep the borrow short, and release it before changing the same state or
awaiting a future. See [state and resources](../crates/cargo-compost/skills/compost-good-taste/references/state-and-resources.md).

## Animate a change

Each click reverses the requested visibility. Both examples explicitly
choose a fade. Matching duration and easing requires checking the motion
specifications too. Call `details();`.

```kotlin
@Composable
fun Details() {
    var open by remember { mutableStateOf(false) }
    Column {
        Button(onClick = { open = !open }) { Text("Details") }
        AnimatedVisibility(open, enter = fadeIn(), exit = fadeOut()) {
            Text("More information")
        }
    }
}
```

```rust
#[compost]
fn details() {
    use compost_components::{
        animated_visibility::{VisibilityTransition, animated_visibility},
        column::column,
    };
    let open = remember(|| false);
    column().children(move || {
        button().on_click(move || open.set(!open.get())).child(|| {
            text("Details");
        });
        animated_visibility(open.get(), || {
            text("More information");
        })
        .enter(VisibilityTransition::fade())
        .exit(VisibilityTransition::fade());
    });
}
```

Keep the visibility component mounted while it runs the exit transition.
An outer `if open` that removes the entire component prevents the exit from
finishing. When a child owns a draft that should survive closing, lift the
draft above the visibility boundary.

## Test the interaction

Run `cargo test` after appending the Rust test. The second click catches a
handler that always writes the value captured on its first composition.

```kotlin
@Test
fun counterAdvancesTwice() = runComposeUiTest {
    setContent { MaterialTheme { Counter() } }
    onNodeWithText("Clicks: 0").performClick()
    onNodeWithText("Clicks: 1").performClick()
    onNodeWithText("Clicks: 2").assertExists()
}
```

```rust
#[test]
fn counter_advances_twice() {
    use compost_ui::testing::UiTest;
    let mut ui = UiTest::new().viewport(320, 120).content(|| {
        material_theme().child(|| {
            counter();
        });
    });
    ui.frame();
    for expected in ["Clicks: 0", "Clicks: 1"] {
        ui.on_node_with_label(expected).assert_exists();
        ui.on_node_matching("counter button", |node| {
            node.role() == compost_ui::accesskit::Role::Button
        })
        .perform_click();
    }
    ui.on_node_with_label("Clicks: 2").assert_exists();
}
```

The visible count belongs to a text node. The button owns the click action.
The Rust test checks the label on the text and clicks the only button by role.
On screens with multiple buttons, also match the button's accessible name.
When the action is icon-only, set a meaningful accessible name. Test a
keyboard action, focus restoration and disabled behavior as well as a tap.
For a checkbox assert its checked state. For a tab assert its selection
and the newly visible content.

In the task list, both the checkbox and its caption expose the task title.
Use `on_node_matching` with both `node.role() == compost_ui::accesskit::Role::CheckBox`
and `node.label() == Some("Clean")` for a task named Clean.

When checking an intermediate state, set `.auto_advance(false)` before
`.content(...)` and step with `ui.frame()` or `ui.frames(n)`. This also lets
you inspect the draft editor while it still schedules frames. Waiting for
idle can time out when a component keeps requesting frames.

`UiTest` exercises state, layout, semantics and input. For rendered pixels
use a [headless session](../crates/cargo-compost/skills/compost-good-taste/references/headless.md).
`EntryPoint::into_cpu_headless` with
`compost_components::pipelines::cpu::SoftwareRenderer::default()` requires
the `headless` feature on native targets. Read and check `read_pixels()` after
stepping a frame. Unsupported effects may return an error. This explicit
offscreen choice does not change how a desktop window or browser renders.

To check the published examples from a Compost checkout, run
`python scripts/check-compose-guide.py`. It assembles the manifest and Rust
blocks from this page under `target` and runs the interaction test. The Kotlin
snippets are independent reference examples.

## Review a port

1. **Start at the caller.** Record the branch conditions, explicit arguments,
   omitted defaults, theme and parent constraints. Follow each shared control
   to its definition. A named wrapper can own padding, semantics or state.
2. **Trace each action.** For every press, drag, scroll or edit, identify the
   owner, the callback, the mutation and the next visible result. Check rapid
   repeats, interrupted animations, cancellation and reselecting the same item.
3. **Compare geometry from the outside in.** Match viewport, density, font
   scale and insets. Compare parent and child bounds, then baselines and clip
   edges. A one-pixel error repeated across columns can begin in the parent's
   width distribution.
4. **Compare pixels after assets settle.** Use the same input data, image
   bytes, fonts and animation time. Inspect focused, empty, loading, error,
   disabled and selected states as well as the initial view.
5. **Fix the responsible layer.** Correct an incorrect translation at the
   call site. If equivalent calls diverge, reproduce the difference in the
   shared control or framework. Keep screen-specific offsets, substituted
   artwork and platform branches out of the translation.

### Where to look next

- [Compose parity and measured limitations](compose-parity.md)
- [Testing and deterministic frames](testing.md)
- [Public API map](../crates/cargo-compost/skills/compost-good-taste/references/public-apis.md)
- [Focus, editing and gestures](../crates/cargo-compost/skills/compost-good-taste/references/interaction.md)
- [Window setup, services and navigation](../crates/cargo-compost/skills/compost-good-taste/references/platform-and-extensions.md)
- [Localization](../crates/cargo-compost/skills/compost-good-taste/references/i18n.md)
