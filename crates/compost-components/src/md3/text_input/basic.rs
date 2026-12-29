//! A text field with nothing drawn round it, whose value its caller holds.

use std::{any::Any, rc::Rc};

use compost_foundation::modifier::{InteractionState, ModifierExt as _};
use compost_ui::{
    Callback, CallbackWith, Color, Dp, FocusState, Modifier, Px, PxPosition, RenderSlot,
    RenderSlotWith, State, compost, key, modifier::FocusModifierExt as _, remember,
    winit::window::ImePurpose,
};

use crate::{
    md3::{text_edit_core::RectDef, theme::TextStyle},
    shape_def::Shape,
};

use super::{
    DisplayTransformText, TextInputController, TextInputValue,
    context_menu::{ContextMenu, text_context_menu},
    text_input,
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
                (text.layout_runs().nth(line))
                    .map_or(0.0, |run| edge(run.line_top, run.line_height))
            })
        })
    }

    /// How wide the text is, as far as its longest line, also where the field is too narrow for it.
    pub fn width(self) -> f32 {
        self.0.with(|editor| {
            editor.with_drawn_text(|text, _| {
                text.layout_runs().map(|run| run.line_w).fold(0.0, f32::max)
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

/// Draws every character as the same one, as the text of a password is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasswordTransformation(pub char);

impl Default for PasswordTransformation {
    fn default() -> Self {
        Self('•')
    }
}

impl TextTransformation for PasswordTransformation {
    fn filter(&self, text: &str) -> DisplayTransformText {
        let drawn = |text: &str| text.chars().count() * self.0.len_utf8();
        let masked = text.chars().map(|_| self.0).collect::<String>();
        DisplayTransformText::from_mapping(text, masked, |at| drawn(&text[..at]))
    }
}

/// # basic_text_field
///
/// Renders text that can be typed in, with nothing drawn round it.
///
/// ## Usage
///
/// Build a field of your own look, or one whose text, selection and composition the caller decides.
/// A right press opens a menu to cut, copy, paste and select all, in the colors of the
/// [`TextContextMenuColors`](super::TextContextMenuColors) provided around it.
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
/// - `on_done` — called for the Enter key on a single line, and for the key in its place on a
///   screen's keyboard. The field keeps the focus. Without it the Enter key goes on to what the
///   field stands in.
/// - `secure` — whether the text is a secret, kept from screen readers and from what an input method
///   learns. How it is drawn is up to `visual_transformation`.
/// - `ime_purpose` — what is typed, for an input method to go by.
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
    on_done: Option<Callback>,
    secure: Option<bool>,
    ime_purpose: Option<ImePurpose>,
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
    let display_transform = if transformation.0.is_some() {
        Some(key(drawn.with(|(version, _)| *version), || {
            CallbackWith::new(move |text: String| transformation.filter(&text))
        }))
    } else {
        None
    };
    let edited = CallbackWith::new(move |value| {
        asked.with_mut(|asked| *asked += 1);
        on_value_change.call(value);
    });
    let mut modifier = modifier.unwrap_or_default();
    if let Some(source) = interaction_source {
        modifier = modifier
            .hoverable(source, enabled.unwrap_or(true))
            .on_focus_changed(move |focus: FocusState| {
                source.with_mut(|source| source.set_focused(focus.is_focused()));
            });
    }
    let menu = ContextMenu {
        open: remember(|| None),
        lit: remember(|| None),
        editor,
        on_value_change: edited,
        read_only: read_only.unwrap_or(false),
        secure: secure.unwrap_or(false),
    };
    if enabled.unwrap_or(true) {
        modifier = menu.opened_by(menu.keyed().then(modifier));
        text_context_menu(menu);
    }
    let field = text_input()
        .controller(editor)
        .modifier(modifier)
        .enabled(enabled.unwrap_or(true))
        .read_only(read_only.unwrap_or(false))
        .single_line(single_line.unwrap_or(false))
        .leave_on_press_outside(false)
        .leave_on_submit(false)
        .on_submit_optional(on_done)
        .secure(secure.unwrap_or(false))
        .ime_purpose_optional(ime_purpose)
        .on_change_shared(CallbackWith::identity())
        .on_value_change_shared(edited)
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
        CallbackWith, FocusRequester, FocusState, MOUSE_POINTER_ID, Modifier, PressKeyEventType,
        PxPosition, State, accesskit::Role, modifier::FocusModifierExt as _, testing::UiTest,
        winit,
    };
    use winit::event::ElementState;
    use winit::keyboard::{Key, ModifiersState, NamedKey};

    use super::{
        DisplayTransformText, PasswordTransformation, TextInputValue, TextTransformation,
        basic_text_field,
    };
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
    fn enter_is_done_where_the_caller_hears_it_and_the_focus_stays() {
        let mut ui = UiTest::new().viewport(200, 60);
        let (heard, focused) = (ui.state(0), ui.state(false));
        let requester = ui.run(FocusRequester::new);
        ui =
            ui.content(move || {
                material_theme().child(move || {
                    basic_text_field(TextInputValue::default(), |_| {})
                        .single_line(true)
                        .on_done(move || heard.set(heard.get() + 1))
                        .modifier(Modifier::new().focus_requester(requester).on_focus_changed(
                            move |now: FocusState| focused.set(now.is_focused()),
                        ));
                });
            });
        ui.frames(2);
        ui.run(|| requester.request_focus());
        ui.frames(2);
        ui.inject_key_event(compost_ui::KeyboardEvent {
            logical_key: Key::Named(NamedKey::Enter),
            state: ElementState::Pressed,
            ..compost_ui::KeyboardEvent::named(NamedKey::Enter, ElementState::Pressed)
        });
        ui.frames(2);
        assert_eq!((heard.get(), focused.get()), (1, true));
    }

    #[test]
    fn a_password_shows_as_dots_in_the_places_of_its_letters() {
        let drawn = PasswordTransformation::default().filter("né");
        assert_eq!(drawn.text(), "••");
        assert_eq!(drawn.original_to_transformed(3), 6);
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

    /// As in Compose, where only Tab moves the focus into a window that has none.
    #[test]
    fn with_the_focus_nowhere_an_arrow_does_not_enter_the_field() {
        let ui = UiTest::new().viewport(200, 60);
        let focused = ui.state(false);
        let mut ui = ui.content(move || {
            material_theme().child(move || {
                basic_text_field(TextInputValue::default(), |_| {}).modifier(
                    Modifier::new()
                        .on_focus_changed(move |now: FocusState| focused.set(now.is_focused())),
                );
            });
        });
        ui.frames(2);
        for (key, enters) in [(NamedKey::ArrowUp, false), (NamedKey::Tab, true)] {
            ui.press_key(key);
            ui.frames(2);
            assert_eq!(focused.get(), enters, "{key:?}");
        }
    }

    fn entries(ui: &UiTest<'_>) -> Vec<(String, bool)> {
        let tree = ui.accessibility_snapshot().expect("a tree");
        (tree.nodes.iter())
            .filter(|(_, node)| node.role() == Role::MenuItem)
            .map(|(_, node)| {
                let name = node.label().unwrap_or_default().to_owned();
                (name, !node.is_disabled())
            })
            .collect()
    }

    fn right_press(ui: &mut UiTest<'_>, x: f32, y: f32) {
        let at = PxPosition::from_f32_xy(x, y);
        ui.pointer_press(MOUSE_POINTER_ID, at, PressKeyEventType::Right);
        ui.frames(1);
        ui.pointer_release(MOUSE_POINTER_ID, at, PressKeyEventType::Right);
        ui.frames(2);
    }

    #[test]
    fn a_right_press_opens_the_menu_and_the_field_keeps_the_focus() {
        let mut field = field();
        field.ui = field.ui.viewport(300, 300);
        typed(&mut field, "word");
        right_press(&mut field.ui, 10.0, 10.0);
        let all = |able: [bool; 4]| {
            let names = ["Cut", "Copy", "Paste", "Select All"];
            names
                .map(str::to_owned)
                .into_iter()
                .zip(able)
                .collect::<Vec<_>>()
        };
        assert_eq!(entries(&field.ui), all([false, false, false, true]));
        // Its keys are the menu's: nothing is typed, and Down comes to what can be done.
        typed(&mut field, "x");
        field.ui.press_key(NamedKey::ArrowDown);
        field.ui.frames(1);
        field.ui.press_key(NamedKey::Enter);
        field.ui.frames(2);
        assert!(entries(&field.ui).is_empty() && field.focused.get());
        let value = field.value.get();
        assert_eq!((value.text.as_str(), value.selection()), ("word", 0..4));

        right_press(&mut field.ui, 10.0, 10.0);
        assert_eq!(entries(&field.ui), all([true, true, false, false]));
        field.ui.click_at(PxPosition::from_f32_xy(30.0, 30.0));
        field.ui.frames(2);
        assert!(entries(&field.ui).is_empty() && field.focused.get());
        assert_eq!(field.value.get().text, "");
    }

    #[test]
    fn a_press_elsewhere_or_escape_only_closes_the_menu() {
        let mut field = field();
        field.ui = field.ui.viewport(300, 300);
        typed(&mut field, "word");
        right_press(&mut field.ui, 10.0, 10.0);
        field.ui.press_key(NamedKey::Escape);
        field.ui.frames(2);
        assert!(entries(&field.ui).is_empty() && field.focused.get());
        let before = field.value.get();
        right_press(&mut field.ui, 20.0, 10.0);
        assert_eq!(entries(&field.ui).len(), 4);
        field.ui.click_at(PxPosition::from_f32_xy(3.0, 10.0));
        field.ui.frames(2);
        assert!(entries(&field.ui).is_empty() && field.focused.get());
        assert_eq!(field.value.get(), before);
    }
}
