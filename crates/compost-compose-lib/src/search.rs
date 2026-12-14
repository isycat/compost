use compost_components::{
    alignment::CrossAxisAlignment,
    boxed::boxed,
    md3::{
        icon::icon,
        material_icons::filled,
        text::text,
        text_input::{TextInputController, TextInputValue, text_input},
        theme::MaterialTheme,
    },
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::{InteractionState, ModifierExt as _};
use compost_ui::{
    Callback, CallbackWith, Color, Dp, Modifier, RenderSlot, State, compost,
    modifier::ModifierCapabilityExt as _, remember, use_context,
};

use crate::decoration::TintGradient;

/// Value controlled by a search field.
#[derive(Clone, Copy, PartialEq)]
pub enum SearchValue {
    /// Text with selection and composition managed by the editor.
    Text(State<String>),
    /// Text, directional selection, and IME composition.
    Editing(State<TextInputValue>),
}

impl From<State<String>> for SearchValue {
    fn from(value: State<String>) -> Self {
        Self::Text(value)
    }
}

impl From<State<TextInputValue>> for SearchValue {
    fn from(value: State<TextInputValue>) -> Self {
        Self::Editing(value)
    }
}

impl SearchValue {
    fn is_empty(self) -> bool {
        match self {
            Self::Text(value) => value.with(String::is_empty),
            Self::Editing(value) => value.with(|value| value.text.is_empty()),
        }
    }

    fn synchronize(self, controller: State<TextInputController>) {
        match self {
            Self::Text(value) => value.with(|value| {
                if controller.with(|editor| editor.text() != *value) {
                    controller.with_mut(|editor| editor.set_text(value));
                }
            }),
            Self::Editing(value) => value.with(|value| {
                if controller.with(|editor| editor.value() != *value) {
                    controller.with_mut(|editor| editor.set_value(value));
                }
            }),
        }
    }
}

/// Single-line editor with a centered hint and a clear action.
#[compost]
pub fn search_field(
    #[prop(into)] value: SearchValue,
    #[prop(into)] placeholder: String,
    #[prop(into)] accessibility_label: Option<String>,
    accent: Option<Color>,
    height: Option<Dp>,
    enabled: Option<bool>,
    controller: Option<State<TextInputController>>,
    on_change: Option<CallbackWith<String>>,
    on_value_change: Option<CallbackWith<TextInputValue>>,
    on_clear: Option<Callback>,
    modifier: Option<Modifier>,
) {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    let style = theme.typography.body_medium;
    let scheme = theme.color_scheme;
    let controller = if let Some(controller) = controller {
        controller
    } else {
        remember(|| TextInputController::new(style.font_size, style.line_height))
    };
    value.synchronize(controller);
    let focused = controller.with(TextInputController::is_focused);
    let clear = if let Some(clear) = on_clear {
        clear
    } else {
        Callback::new(move || {
            let next = TextInputValue::default();
            match value {
                SearchValue::Text(value) => value.set(String::new()),
                SearchValue::Editing(value) => value.set(next.clone()),
            }
            controller.with_mut(|editor| editor.set_value(&next));
            if let Some(callback) = on_value_change {
                callback.call(next);
            }
            if let Some(callback) = on_change {
                callback.call(String::new());
            }
        })
    };
    let editor = text_input()
        .controller(controller)
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_width()
                .height(height.unwrap_or(Dp(40.0))),
        )
        .single_line(true)
        .enabled(enabled.unwrap_or(true))
        .show_scrollbar(false)
        .style(style)
        .min_width(Dp::ZERO)
        .min_height(Dp::ZERO)
        .padding(Dp::ZERO)
        .border_width(Dp::ZERO)
        .focus_border_width(Dp::ZERO)
        .cursor_color(scheme.primary)
        .text_color(scheme.on_surface)
        .background_color(Color::TRANSPARENT)
        .focus_background_color(Color::TRANSPARENT)
        .accessibility_label_optional(accessibility_label)
        .on_change(move |s| {
            if let SearchValue::Text(value) = value {
                value.set(s.clone());
            }
            if let Some(callback) = on_change {
                callback.call(s.clone());
            }
            s
        })
        .decoration(move |inner| {
            search_decoration(value.is_empty(), placeholder.clone(), clear, focused, inner)
                .accent_optional(accent);
        });
    if matches!(value, SearchValue::Editing(_)) || on_value_change.is_some() {
        editor.on_value_change(move |next: TextInputValue| {
            if let SearchValue::Editing(value) = value {
                value.set(next.clone());
            }
            if let Some(callback) = on_value_change {
                callback.call(next);
            }
        });
    }
}

#[compost]
fn search_decoration(
    empty: bool,
    placeholder: String,
    clear: Callback,
    focused: bool,
    inner: RenderSlot,
    accent: Option<Color>,
) {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    let scheme = theme.color_scheme;
    let style = theme.typography.body_medium;
    let shape = crate::decoration::rounded(Dp(8.0));
    let mut frame = Modifier::new().fill_max_size().clip_shape(shape);
    if let Some(color) = accent.filter(|_| focused) {
        frame = frame.push_draw(TintGradient::new(color, 0.07, 0.02).shape(shape));
    } else {
        frame = frame.background_with_shape(scheme.surface_variant.with_alpha(0.40), shape);
    }
    let border = match accent {
        Some(color) if focused => color,
        Some(color) => color.with_alpha(0.40),
        None => scheme.outline.with_alpha(0.50),
    };
    let tint = accent
        .filter(|_| focused)
        .unwrap_or(scheme.on_surface_variant);
    boxed()
        .modifier(Modifier::new().fill_max_size())
        .children(move || {
            if let Some(color) = accent.filter(|_| focused) {
                boxed().modifier(
                    Modifier::new()
                        .match_parent_size()
                        .blur_unbounded(Dp(10.0))
                        .background_with_shape(color.with_alpha(0.13), shape),
                );
            }
            let style = style.clone();
            let placeholder = placeholder.clone();
            row()
                .modifier(
                    frame
                        .clone()
                        .border_with_shape(
                            Dp(if focused && accent.is_some() {
                                1.5
                            } else {
                                1.0
                            }),
                            border,
                            shape,
                        )
                        .padding_symmetric(Dp(10.0), Dp::ZERO),
                )
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    icon().painter(filled::SEARCH_SVG).size(Dp(18.0)).tint(tint);
                    spacer().modifier(Modifier::new().width(Dp(8.0)));
                    boxed().modifier(Modifier::new().weight(1.0)).children({
                        let placeholder = placeholder.clone();
                        move || {
                            if empty {
                                text(placeholder.clone())
                                    .style(style)
                                    .color(scheme.on_surface_variant);
                            }
                            inner.render();
                        }
                    });
                    if !empty {
                        use compost_components::md3::{
                            modifier::ModifierExt as _, ripple_state::RippleState,
                        };

                        let interaction = remember(InteractionState::new);
                        let ripple = remember(RippleState::new);
                        spacer().modifier(Modifier::new().width(Dp(6.)));
                        icon()
                            .painter(filled::CLEAR_SVG)
                            .content_description("Clear search")
                            .tint(scheme.on_surface_variant)
                            .modifier(
                                Modifier::new()
                                    .size(Dp(18.0), Dp(18.0))
                                    .then(crate::selection::material_click(
                                        clear,
                                        interaction,
                                        ripple,
                                    ))
                                    .ripple_indication(interaction, ripple, scheme.on_surface),
                            );
                    }
                });
        });
}
