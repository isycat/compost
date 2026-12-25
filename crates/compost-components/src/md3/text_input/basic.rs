//! A text field with nothing drawn round it, whose value its caller holds.

use std::{any::Any, rc::Rc};

use compost_foundation::modifier::{InteractionState, ModifierExt as _};
use compost_ui::{
    CallbackWith, Color, Dp, FocusState, Modifier, Px, PxPosition, RenderSlot, RenderSlotWith,
    State, compost, key, modifier::FocusModifierExt as _, remember,
};

use super::{DisplayTransformText, TextInputController, TextInputValue, text_input};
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

    /// Where a line begins, down the text.
    pub fn line_top(self, line: usize) -> f32 {
        self.line_edge(line, |top, _| top)
    }

    /// Where the line after a line begins, down the text.
    pub fn line_bottom(self, line: usize) -> f32 {
        self.line_edge(line, |top, height| top + height)
    }

    fn line_edge(self, line: usize, edge: impl FnOnce(f32, f32) -> f32) -> f32 {
        self.0.with(|editor| {
            editor.with_drawn_text(|text, _| {
                (text.layout_runs().nth(line)).map_or(0.0, |run| edge(run.line_top, run.line_height))
            })
        })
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
                    ..RectDef::default()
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

/// Draws the text of a [`basic_text_field`] otherwise than it is typed. A field draws it anew where
/// the transformation it is given differs from the last.
pub trait TextTransformation: PartialEq + 'static {
    /// Returns what is drawn for `text`, and how their offsets go together.
    fn filter(&self, text: &str) -> DisplayTransformText;
}

trait AnyTransformation {
    fn filter(&self, text: &str) -> DisplayTransformText;
    fn equals(&self, other: &dyn Any) -> bool;
    fn as_any(&self) -> &dyn Any;
}

impl<T: TextTransformation> AnyTransformation for T {
    fn filter(&self, text: &str) -> DisplayTransformText {
        TextTransformation::filter(self, text)
    }

    fn equals(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<T>() == Some(self)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Any [`TextTransformation`], or none, which draws the text as it is.
#[derive(Clone, Default)]
pub struct VisualTransformation(Option<Rc<dyn AnyTransformation>>);

impl VisualTransformation {
    /// Draws the text as it is.
    pub const NONE: Self = Self(None);

    /// Returns what is drawn for `text`, and how their offsets go together.
    pub fn filter(&self, text: &str) -> DisplayTransformText {
        match &self.0 {
            Some(transformation) => transformation.filter(text),
            None => DisplayTransformText::identity(text.to_owned()),
        }
    }
}

impl<T: TextTransformation> From<T> for VisualTransformation {
    fn from(transformation: T) -> Self {
        Self(Some(Rc::new(transformation)))
    }
}

impl PartialEq for VisualTransformation {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(this), Some(other)) => this.equals(other.as_any()),
            (None, None) => true,
            _ => false,
        }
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
/// - `visual_transformation` — draws the text otherwise than it is.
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
    #[prop(into)] visual_transformation: Option<VisualTransformation>,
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
    let transformation = visual_transformation.unwrap_or_default();
    let drawn = remember(|| (0_u64, transformation.clone()));
    if drawn.with(|(_, before)| *before != transformation) {
        drawn.with_mut(|drawn| *drawn = (drawn.0 + 1, transformation.clone()));
    }
    let display_transform = transformation.0.is_some().then(|| {
        key(drawn.with(|(version, _)| *version), || {
            CallbackWith::new(move |text: String| transformation.filter(&text))
        })
    });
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

    use super::{DisplayTransformText, TextInputValue, TextTransformation, basic_text_field};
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
            field.ui.inject_key_event(compost_ui::KeyboardEvent {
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
    fn a_transformation_draws_anew_where_it_differs() {
        #[derive(PartialEq)]
        struct Behind(&'static str);
        impl TextTransformation for Behind {
            fn filter(&self, text: &str) -> DisplayTransformText {
                DisplayTransformText::from_mapping(text, format!("{text}{}", self.0), |at| at)
            }
        }
        let mut ui = UiTest::new().viewport(200, 60);
        let behind = ui.state("");
        let layout = ui.state(None);
        ui = ui.content(move || {
            material_theme().child(move || {
                let value = TextInputValue {
                    text: "12".into(),
                    ..TextInputValue::default()
                };
                basic_text_field(value, CallbackWith::new(|_| {}))
                    .single_line(true)
                    .visual_transformation(Behind(behind.get()))
                    .on_text_layout(move |now| layout.set(Some(now)));
            });
        });
        let mut wide = |unit| {
            behind.set(unit);
            ui.frames(3);
            layout.get().map(|layout| layout.line_right(0))
        };
        let (plain, long) = (wide(""), wide(" millimetres"));
        assert!(plain > Some(0.0) && long > plain);
        assert_eq!(wide(""), plain);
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
