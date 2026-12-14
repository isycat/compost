use compost_components::{
    alignment::{Alignment, CrossAxisAlignment, MainAxisAlignment},
    boxed::boxed,
    md3::{
        button::button,
        chip::{ChipDefaults, ChipStyle, ChipVariant, chip},
        icon::icon,
        material_icons::filled,
        menus::{MenuController, menu_anchor, menu_item},
        modifier::ModifierExt as _,
        ripple_state::{RippleSpec, RippleState},
        text::{TextOverflow, text},
        theme::{ContentColor, MaterialTheme},
    },
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::{
    ClickableArgs, InteractionState, ModifierExt as _, PointerEventContext,
};
use compost_ui::{
    Callback, CallbackWith, Color, Dp, Modifier, RenderSlot, compost,
    modifier::ModifierCapabilityExt as _, remember, use_context,
};

use crate::decoration::TintGradient;

pub(crate) fn material_click(
    on_click: Callback,
    interaction: compost_ui::State<InteractionState>,
    ripple: compost_ui::State<RippleState>,
) -> Modifier {
    Modifier::new().push_build(MaterialClick {
        on_click,
        interaction,
        ripple,
    })
}

struct MaterialClick {
    on_click: Callback,
    interaction: compost_ui::State<InteractionState>,
    ripple: compost_ui::State<RippleState>,
}

impl compost_ui::BuildModifierNode for MaterialClick {
    fn materialize(&self, context: &mut compost_ui::ModifierBuildContext) -> Option<Modifier> {
        let ripple = self.ripple;
        Some(Modifier::new().clickable(ClickableArgs {
            on_click: self.on_click,
            interaction_state: Some(self.interaction),
            on_press: Some(context.callback_with(move |event: PointerEventContext| {
                ripple.with_mut(|state| {
                    state.start_animation_with_spec(
                        event.normalized_pos,
                        event.size,
                        RippleSpec::default(),
                        event.timestamp,
                    )
                });
            })),
            on_release: Some(context.callback_with(move |_| ripple.with_mut(RippleState::release))),
            ..Default::default()
        }))
    }
}

#[derive(Clone, PartialEq)]
pub struct SelectOption {
    pub label: String,
    pub icon: Option<RenderSlot>,
    pub recommended: bool,
    pub dimmed: bool,
}

impl SelectOption {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            recommended: false,
            dimmed: false,
        }
    }
}

/// A row of exclusive options. Dimmed recommendations remain selectable.
#[compost]
pub fn multi_select(
    options: Vec<SelectOption>,
    selected: usize,
    on_select: CallbackWith<usize>,
    accent: Option<Color>,
    recommended_color: Option<Color>,
    recommended_alpha: Option<f32>,
    modifier: Option<Modifier>,
) {
    row()
        .modifier(modifier.unwrap_or_default())
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item_spacing(Dp(8.0))
        .children(move || {
            for (index, option) in options.iter().enumerate() {
                let change = on_select.clone();
                select_chip(option.clone(), index == selected, move || {
                    change.call(index)
                })
                .accent_optional(accent)
                .recommended_color_optional(recommended_color)
                .recommended_alpha_optional(recommended_alpha);
            }
        });
}

#[compost]
pub fn select_chip(
    option: SelectOption,
    selected: bool,
    on_select: Callback,
    accent: Option<Color>,
    recommended_color: Option<Color>,
    recommended_alpha: Option<f32>,
) {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    let scheme = theme.color_scheme.clone();
    let ripple_color = use_context::<ContentColor>().map_or_else(
        || ContentColor::default().current,
        |content| content.with(|color| color.current),
    );
    let opacity = if option.dimmed { 0.45 } else { 1.0 };
    if let Some(accent) = accent {
        let shape = crate::decoration::rounded(Dp(9.0));
        let outer = Modifier::new().alpha(opacity);
        let outline = if selected {
            accent
        } else {
            scheme.outline.with_alpha(0.35)
        };
        let mut frame = Modifier::new().height(Dp(36.0)).clip_shape(shape);
        if selected {
            frame = frame.push_draw(TintGradient::new(accent, 0.55, 0.28).shape(shape));
        } else {
            frame = frame.background_with_shape(scheme.surface_variant.with_alpha(0.3), shape);
        }
        let interaction = remember(InteractionState::new);
        let ripple = remember(RippleState::new);
        let frame = frame
            .border_with_shape(Dp(1.0), outline, shape)
            .then(material_click(on_select, interaction, ripple))
            .ripple_indication(interaction, ripple, ripple_color)
            .padding_symmetric(Dp(16.0), Dp::ZERO);
        boxed().modifier(outer).children(move || {
            if selected {
                boxed().modifier(
                    Modifier::new()
                        .match_parent_size()
                        .blur_unbounded(Dp(12.0))
                        .background_with_shape(accent.with_alpha(0.5), shape),
                );
            }
            let option = option.clone();
            let style = theme.typography.label_large.clone();
            row()
                .modifier(frame.clone())
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if let Some(content) = option.icon {
                        content.render();
                        spacer().modifier(Modifier::new().width(Dp(6.0)));
                    }
                    text(option.label.clone())
                        .style(style.clone())
                        .color(if selected {
                            Color::WHITE
                        } else {
                            scheme.on_surface_variant.with_alpha(0.75)
                        });
                });
        });
    } else {
        let gold = recommended_color.unwrap_or_else(|| {
            Color::from(
                [0xff_u8, 0xd5, 0x4f]
                    .map(|component| ((f32::from(component) / 255.0 + 0.055) / 1.055).powf(2.4)),
            )
        });
        let mut colors = ChipDefaults::colors(&scheme, ChipVariant::Assist, ChipStyle::Flat);
        colors.container_color = match (selected, option.recommended) {
            (true, true) => gold.with_alpha(0.4),
            (false, true) => gold.with_alpha(recommended_alpha.unwrap_or(0.16)),
            (true, false) => scheme.secondary_container,
            _ => scheme.surface_variant.with_alpha(0.55),
        };
        colors.label_color = if selected {
            scheme.on_secondary_container
        } else {
            scheme.on_surface_variant.with_alpha(0.65)
        };
        let mut border =
            ChipDefaults::border(&scheme, ChipVariant::Assist, ChipStyle::Flat).unwrap();
        border.color = if option.recommended {
            gold.with_alpha(if selected { 0.9 } else { 0.7 })
        } else if selected {
            scheme.outline
        } else {
            scheme.outline.with_alpha(0.35)
        };
        let control = chip()
            .assist(option.label)
            .colors(colors)
            .border(border)
            .modifier(Modifier::new().height(Dp(36.0)).alpha(opacity))
            .on_click_shared(on_select);
        if let Some(content) = option.icon {
            control.leading_content_shared(content);
        }
    }
}

#[compost]
pub fn dropdown(
    options: Vec<String>,
    selected: Option<usize>,
    on_select: CallbackWith<usize>,
    placeholder: Option<String>,
    enabled: Option<bool>,
    modifier: Option<Modifier>,
) {
    let caption = selected
        .and_then(|i| options.get(i))
        .cloned()
        .or(placeholder)
        .unwrap_or_else(|| "Select".into());
    choice_menu(options, caption, Vec::new(), false, on_select)
        .enabled_optional(enabled)
        .modifier_optional(modifier);
}

/// Include and exclude filters in the order of the supplied options.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterSelection {
    included: std::collections::BTreeSet<usize>,
    excluded: std::collections::BTreeSet<usize>,
}
impl FilterSelection {
    pub fn included(&self) -> &std::collections::BTreeSet<usize> {
        &self.included
    }
    pub fn excluded(&self) -> &std::collections::BTreeSet<usize> {
        &self.excluded
    }
    pub fn toggle(&mut self, index: usize, exclude: bool) {
        let (target, other) = if exclude {
            (&mut self.excluded, &mut self.included)
        } else {
            (&mut self.included, &mut self.excluded)
        };
        other.remove(&index);
        if !target.remove(&index) {
            target.insert(index);
        }
    }
    pub fn matches(&self, index: usize) -> bool {
        (self.included.is_empty() || self.included.contains(&index))
            && !self.excluded.contains(&index)
    }
    fn caption(&self, options: &[String], all: &str) -> String {
        let labels = |set: &std::collections::BTreeSet<usize>| {
            set.iter()
                .filter_map(|&i| options.get(i))
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        };
        let included = labels(&self.included);
        let excluded = labels(&self.excluded);
        match (included.is_empty(), excluded.is_empty()) {
            (true, true) => all.into(),
            (true, false) => format!("{all} except {excluded}"),
            (false, true) => included,
            (false, false) => format!("{included} · not {excluded}"),
        }
    }
}

#[compost]
pub fn multi_select_dropdown(
    options: Vec<String>,
    selected: compost_ui::State<FilterSelection>,
    all_label: Option<String>,
    short_labels: Option<Vec<String>>,
    allow_exclusion: Option<bool>,
    on_change: Option<CallbackWith<FilterSelection>>,
    summary: Option<CallbackWith<std::collections::BTreeSet<usize>, String>>,
    enabled: Option<bool>,
    modifier: Option<Modifier>,
) {
    let state = selected.get();
    let allow_exclusion = allow_exclusion.unwrap_or(false);
    let all_label = all_label.as_deref().unwrap_or("All");
    let caption = if allow_exclusion {
        state.caption(short_labels.as_deref().unwrap_or(&options), all_label)
    } else if let Some(summary) = summary {
        summary.call(state.included.clone())
    } else if state.included.is_empty() {
        all_label.into()
    } else {
        format!("{} selected", state.included.len())
    };
    let toggle = move |index, exclude| {
        selected.with_mut(|state| state.toggle(index, exclude));
        if let Some(callback) = on_change.as_ref() {
            callback.call(selected.get());
        }
    };
    let include = toggle.clone();
    let menu = choice_menu(
        options,
        caption,
        state.included.into_iter().collect(),
        true,
        move |i| include(i, false),
    )
    .enabled_optional(enabled)
    .modifier_optional(modifier);
    if allow_exclusion {
        menu.excluded(state.excluded.into_iter().collect::<Vec<_>>())
            .on_exclude(move |i| toggle(i, true));
    }
}

#[compost]
fn choice_menu(
    options: Vec<String>,
    caption: String,
    selected: Vec<usize>,
    multiple: bool,
    on_select: CallbackWith<usize>,
    excluded: Option<Vec<usize>>,
    on_exclude: Option<CallbackWith<usize>>,
    enabled: Option<bool>,
    modifier: Option<Modifier>,
) {
    let controller = remember(MenuController::default);
    let theme = use_context::<MaterialTheme>().unwrap().get();
    let hint_style = theme.typography.label_small;
    let scheme = theme.color_scheme;
    boxed()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let caption = caption.clone();
            let options = options.clone();
            let selected = selected.clone();
            let on_select = on_select.clone();
            let on_exclude = on_exclude.clone();
            let excluded = excluded.clone().unwrap_or_default();
            let hint_style = hint_style.clone();
            menu_anchor()
                .controller(controller)
                .standard_dropdown(true)
                .anchor_content(move || {
                    let caption = caption.clone();
                    button()
                        .outlined()
                        .enabled(enabled.unwrap_or(true))
                        .accessibility_label(caption.clone())
                        .modifier(Modifier::new().fill_max_width())
                        .on_click(move || controller.with_mut(|menu| menu.open()))
                        .child(move || {
                            text(caption.clone())
                                .max_lines(1)
                                .overflow(TextOverflow::Ellipsis)
                                .modifier(Modifier::new().weight(1.0));
                            icon().painter(filled::ARROW_DROP_DOWN_SVG);
                        });
                })
                .menu_content(move |scope| {
                    for (index, label) in options.iter().enumerate() {
                        let on_select = on_select.clone();
                        let mut modifier = Modifier::new();
                        if let Some(exclude) = on_exclude.clone() {
                            modifier = modifier.pointer_input(
                                (index, exclude.clone()),
                                move |mut scope| {
                                    let exclude = exclude.clone();
                                    async move {
                                        while let Some(mut down) = scope.await_first_down(
                                    compost_ui::PointerEventPass::Main,
                                    Some(compost_ui::PressKeyEventType::Right),
                                    compost_ui::pointer_input::DownRequirement::Unconsumed,
                                ).await {
                                    down.change.consume();
                                    exclude.call(index);
                                }
                                    }
                                },
                            );
                        }
                        let label = label.clone();
                        let active = selected.contains(&index);
                        let excluded = excluded.contains(&index);
                        let item = menu_item()
                            .menu(scope)
                            .label(label.clone())
                            .modifier(modifier)
                            .close_on_click(!multiple)
                            .on_click(move || on_select.call(index));
                        if multiple {
                            item.text_content(move || {
                                let label = label.clone();
                                row()
                                    .cross_axis_alignment(CrossAxisAlignment::Center)
                                    .children(move || {
                                        boxed()
                                            .modifier(Modifier::new().width(Dp(24.0)))
                                            .alignment(Alignment::CenterStart)
                                            .children(move || {
                                                if active {
                                                    icon().painter(filled::CHECK_SVG);
                                                } else if excluded {
                                                    icon()
                                                        .painter(filled::CLOSE_SVG)
                                                        .tint(scheme.error);
                                                }
                                            });
                                        spacer().modifier(Modifier::new().width(Dp(4.0)));
                                        text(label.clone());
                                    });
                            });
                        }
                    }
                    if on_exclude.is_some() {
                        text("Right-click to exclude")
                            .style(hint_style.clone())
                            .color(scheme.on_surface_variant)
                            .modifier(Modifier::new().padding_symmetric(Dp(12.0), Dp(6.0)));
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use compost_ui::{
        MOUSE_POINTER_ID, PressKeyEventType, PxPosition, State, accesskit::Role, provide_context,
        testing::UiTest, winit::keyboard::NamedKey,
    };

    use super::*;

    #[compost]
    fn format_filter(selected: State<FilterSelection>) {
        provide_context(MaterialTheme::default(), move || {
            boxed().children(move || {
                multi_select_dropdown(vec!["M-B".into(), "M-C".into()], selected)
                    .all_label("All formats".into())
                    .allow_exclusion(true)
                    .modifier(Modifier::new().width(Dp(200.0)));
            });
        });
    }

    fn option_position(ui: &UiTest<'_>, label: &str) -> PxPosition {
        let snapshot = ui.inspect_accessibility().expect("dropdown accessibility");
        let (_, item) = snapshot
            .find(label, Role::MenuItem)
            .expect("dropdown option");
        let bounds = item.bounds().expect("option geometry");
        assert_eq!(bounds.y1 - bounds.y0, 48.0);
        assert!(
            bounds.x1 - bounds.x0 < 200.0,
            "popup measures its content width"
        );
        PxPosition::from_f32_xy(
            ((bounds.x0 + bounds.x1) * 0.5) as f32,
            ((bounds.y0 + bounds.y1) * 0.5) as f32,
        )
    }

    #[test]
    fn compact_filter_secondary_press_excludes_and_primary_click_includes_without_closing() {
        let ui = UiTest::new().viewport(360, 360);
        let selected = ui.state(FilterSelection::default());
        let mut ui = ui.content(|| format_filter(selected));
        ui.frame();
        ui.on_node_matching("All formats button", |node| {
            node.role() == Role::Button && node.label() == Some("All formats")
        })
        .perform_click();
        ui.frames(16);
        let row = option_position(&ui, "M-B");

        ui.pointer_press(MOUSE_POINTER_ID, row, PressKeyEventType::Right);
        ui.frame();
        assert!(ui.run(|| selected.with(|value| value.excluded().contains(&0))));
        assert!(ui.run(|| selected.with(|value| value.included().is_empty())));
        ui.pointer_release(MOUSE_POINTER_ID, row, PressKeyEventType::Right);
        ui.frame();
        assert_eq!(option_position(&ui, "M-B"), row);

        ui.click_at(row);
        assert!(ui.run(|| selected.with(|value| value.included().contains(&0))));
        assert!(ui.run(|| selected.with(|value| value.excluded().is_empty())));
        assert_eq!(option_position(&ui, "M-B"), row);

        ui.press_key(NamedKey::Tab);
        ui.frames(16);
        assert_eq!(option_position(&ui, "M-B"), row);
        ui.click_at(row);
        assert!(ui.run(|| selected.with(|value| value.included().is_empty())));

        ui.press_key(NamedKey::Escape);
        ui.frames(16);
        assert!(
            ui.inspect_accessibility()
                .unwrap()
                .find("M-B", Role::MenuItem)
                .is_none()
        );
    }
}
