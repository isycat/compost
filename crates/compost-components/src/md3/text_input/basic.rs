//! A text field with nothing drawn round it, whose value its caller holds.

use compost_foundation::modifier::{InteractionState, ModifierExt as _};
use compost_ui::{
    CallbackWith, Color, Dp, FocusState, Modifier, Px, PxPosition, RenderSlot,
    RenderSlotWith, State, compost, modifier::FocusModifierExt as _, remember,
};

use super::{DisplayTransform, TextInputController, TextInputValue, text_input};
use crate::{
    md3::{text_edit_core::RectDef, theme::TextStyle},
    shape_def::Shape,
};

/// Where the text of a [`basic_text_field`] stands, in pixels from its top left corner. It follows
/// the field as its text changes.
#[derive(Clone, Copy, PartialEq)]
pub struct TextFieldLayout(State<TextInputController>);

impl TextFieldLayout {
    /// How many lines the text takes.
    pub fn line_count(self) -> usize {
        self.0
            .with(|editor| editor.with_drawn_text(|text, _| text.layout_runs().count()))
    }

    /// Where a line ends.
    pub fn line_right(self, line: usize) -> f32 {
        self.0.with(|editor| {
            let right = editor.with_drawn_text(|text, _| {
                text.layout_runs().nth(line).map_or(0.0, |run| run.line_w)
            });
            right - editor.scroll_controller().horizontal()
        })
    }

    /// The offset in the field's value nearest to a point.
    pub fn offset_for_position(self, position: PxPosition) -> usize {
        self.0
            .with(|editor| editor.offset_at(position))
            .unwrap_or_default()
    }

    /// The box round the character at an offset in the field's value.
    pub fn bounding_box(self, offset: usize) -> RectDef {
        self.0.with(|editor| {
            let text = editor.text();
            let next = text
                .get(offset..)
                .and_then(|rest| rest.chars().next())
                .map_or(offset, |character| offset + character.len_utf8());
            let mut boxes = editor.range_bounds(offset..next);
            if boxes.is_empty() {
                RectDef {
                    x: Px::ZERO,
                    y: Px::ZERO,
                    width: Px::ZERO,
                    height: Px::ZERO,
                }
            } else {
                boxes.swap_remove(0)
            }
        })
    }

    /// The length of the text that is laid out, in bytes.
    pub fn len(self) -> usize {
        self.0.with(|editor| editor.text().len())
    }

    /// Whether there is no text.
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
}

/// # basic_text_field
///
/// Renders text that can be typed in, with nothing drawn round it.
///
/// ## Usage
///
/// Build a field of your own look, or one whose text, selection and composition the caller decides.
///
/// ## Parameters
///
/// - `value` — the text, its selection, and what of it an input method is still composing.
/// - `on_value_change` — is given the value an edit asks for. The field goes on showing `value`
///   until the caller passes the new one.
/// - `modifier` — modifier chain applied to the field. A focus requester in it asks the field for the
///   focus.
/// - `enabled` — whether the field can be typed in and take the focus.
/// - `read_only` — whether the text can be selected but not changed.
/// - `style` — typography of the text.
/// - `color` — color of the text.
/// - `cursor_color` — color of the cursor.
/// - `selection_color` — color behind the selected text.
/// - `single_line` — whether the text stays on one line and scrolls sideways.
/// - `display_transform` — draws the text otherwise than it is.
/// - `interaction_source` — is told whether the field is hovered and focused.
/// - `on_text_layout` — is given what tells where the text stands.
/// - `decoration` — draws round the text; render the supplied slot once.
///
/// ## Examples
/// ```rust
/// use compost_components::md3::text_input::{TextInputValue, basic_text_field};
/// use compost_ui::{CallbackWith, compost, remember};
///
/// #[compost]
/// fn note_title() {
///     let title = remember(TextInputValue::default);
///     basic_text_field(title.get(), CallbackWith::new(move |value| title.set(value)))
///         .single_line(true);
/// }
/// ```
#[compost]
pub fn basic_text_field(
    value: TextInputValue,
    on_value_change: CallbackWith<TextInputValue>,
    modifier: Option<Modifier>,
    enabled: Option<bool>,
    read_only: Option<bool>,
    style: Option<TextStyle>,
    color: Option<Color>,
    cursor_color: Option<Color>,
    selection_color: Option<Color>,
    single_line: Option<bool>,
    display_transform: Option<DisplayTransform>,
    interaction_source: Option<State<InteractionState>>,
    on_text_layout: Option<CallbackWith<TextFieldLayout>>,
    decoration: Option<RenderSlotWith<RenderSlot>>,
) {
    let style = style.unwrap_or_default();
    let color = color.unwrap_or(Color::BLACK);
    let editor = remember(|| TextInputController::new(style.font_size, style.line_height));
    // An edit the caller turns down is taken back too.
    let asked = remember(|| 0_u64);
    asked.get();
    if editor.with(|editor| editor.value() != value) {
        editor.with_mut(|editor| editor.set_value(&value));
    }
    let reported = remember(|| false);
    if let Some(on_text_layout) = on_text_layout
        && !reported.get()
    {
        reported.set(true);
        on_text_layout.call(TextFieldLayout(editor));
    }
    let mut modifier = modifier.unwrap_or_default();
    if let Some(source) = interaction_source {
        modifier = modifier
            .hoverable(source, enabled.unwrap_or(true))
            .on_focus_changed(move |focus: FocusState| {
                source.with_mut(|source| source.set_focused(focus.is_focused()));
            });
    }
    let field = text_input()
        .controller(editor)
        .modifier(modifier)
        .enabled(enabled.unwrap_or(true))
        .read_only(read_only.unwrap_or(false))
        .single_line(single_line.unwrap_or(false))
        .leave_on_press_outside(false)
        .on_change_shared(CallbackWith::identity())
        .on_value_change(move |value| {
            asked.with_mut(|asked| *asked += 1);
            on_value_change.call(value);
        })
        .min_width(Dp::ZERO)
        .min_height(Dp::ZERO)
        .padding(Dp::ZERO)
        .border_width(Dp::ZERO)
        .focus_border_width(Dp::ZERO)
        .shape(Shape::RECTANGLE)
        .style(style)
        .text_color(color)
        .cursor_color(cursor_color.unwrap_or(color))
        .selection_color_optional(selection_color)
        .display_transform_optional(display_transform);
    match decoration {
        Some(decoration) => {
            field.decoration_shared(decoration);
        }
        None => drop(field),
    }
}

#[cfg(test)]
mod tests {
    use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
    use compost_ui::{
        CallbackWith, FocusRequester, FocusState, Modifier, State, modifier::FocusModifierExt as _,
        testing::UiTest, winit,
    };
    use winit::event::ElementState;
    use winit::keyboard::{Key, ModifiersState, NamedKey};

    use super::{TextInputValue, basic_text_field};
    use crate::md3::theme::material_theme;

    struct Field {
        ui: UiTest<'static>,
        value: State<TextInputValue>,
        focused: State<bool>,
    }

    /// A focused field that takes no digits.
    fn field() -> Field {
        let ui = UiTest::new().viewport(200, 60);
        let (value, focused) = (ui.state(TextInputValue::default()), ui.state(false));
        let requester = ui.run(FocusRequester::new);
        let mut ui = ui.content(move || {
            material_theme().child(move || {
                let keep = CallbackWith::new(move |typed: TextInputValue| {
                    if !typed.text.contains(|letter: char| letter.is_ascii_digit()) {
                        value.set(typed);
                    }
                });
                basic_text_field(value.get(), keep)
                    .single_line(true)
                    .modifier(
                        Modifier::new()
                            .focus_requester(requester)
                            .semantics(SemanticsArgs {
                                label: Some("Name".into()),
                                ..SemanticsArgs::default()
                            })
                            .on_focus_changed(move |now: FocusState| focused.set(now.is_focused())),
                    );
            });
        });
        ui.frames(2);
        ui.run(|| requester.request_focus());
        ui.frames(2);
        Field { ui, value, focused }
    }

    fn typed(field: &mut Field, text: &str) {
        for letter in text.chars() {
            field
                .ui
                .inject_key_event(compost_ui::KeyboardEvent {
                    logical_key: Key::Character(letter.to_string().into()),
                    text: Some(letter.to_string()),
                    ..compost_ui::KeyboardEvent::named(NamedKey::Space, ElementState::Pressed)
                });
            field.ui.frames(2);
        }
    }

    #[test]
    fn a_basic_field_shows_only_what_its_caller_keeps() {
        let mut field = field();
        assert!(field.focused.get());
        typed(&mut field, "ab1c");
        let value = field.value.get();
        assert_eq!((value.text.as_str(), value.caret), ("abc", 3));
        assert_eq!(field.ui.accessibility_node("Name").1.value(), Some("abc"));

        field.value.set(TextInputValue {
            text: "word".into(),
            anchor: 0,
            caret: 4,
            composition: None,
        });
        field.ui.frames(2);
        typed(&mut field, "x");
        assert_eq!(field.value.get().text, "x");
    }

    #[test]
    fn what_was_typed_can_be_undone_and_done_again() {
        let mut field = field();
        typed(&mut field, "one");
        field.ui.press_key(NamedKey::Backspace);
        field.ui.frames(2);
        typed(&mut field, "x");
        let mut control = |keys, letter: &str| {
            field.ui.set_key_modifiers(keys);
            typed(&mut field, letter);
            field.value.get().text
        };
        assert_eq!(control(ModifiersState::CONTROL, "z"), "on");
        assert_eq!(control(ModifiersState::CONTROL, "z"), "");
        assert_eq!(control(ModifiersState::CONTROL, "z"), "");
        assert_eq!(control(ModifiersState::CONTROL, "y"), "on");
        let both = ModifiersState::CONTROL | ModifiersState::SHIFT;
        assert_eq!(control(both, "z"), "onx");
    }
}
