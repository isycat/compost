use compost_components::md3::{
    icon::icon,
    material_icons::filled,
    menus::{MenuController, MenuScope, menu_anchor},
    text_field::{TextFieldDropdownAnchor, TextFieldLineLimit, text_field},
    text_input::TextInputController,
    theme::MaterialTheme,
};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{Callback, Modifier, RenderSlotWith, compost, remember, use_context};

/// An outlined read-only field that opens a menu sized to its anchor.
#[compost]
pub fn exposed_dropdown(
    #[prop(into)] label: String,
    #[prop(into)] value: String,
    enabled: Option<bool>,
    line_limit: Option<TextFieldLineLimit>,
    modifier: Option<Modifier>,
    menu_content: Option<RenderSlotWith<MenuScope>>,
) {
    let enabled = enabled.unwrap_or(true);
    let menu = remember(MenuController::default);
    let on_toggle = Callback::new(move || {
        menu.with_mut(MenuController::toggle);
    });
    let theme = use_context::<MaterialTheme>()
        .expect("MaterialTheme must be provided")
        .get();
    let field = remember(|| {
        let style = &theme.typography.body_large;
        let mut controller = TextInputController::new(style.font_size, style.line_height);
        controller.set_text(&value);
        controller
    });
    let expanded = menu.with(MenuController::is_open);
    if field.with(|controller| controller.text() != value) {
        field.with_mut(|controller| controller.set_text(&value));
    }
    let popup = menu_anchor()
        .controller(menu)
        .match_anchor_width(true)
        .shape(theme.shapes.extra_small)
        .container_color(theme.color_scheme.surface_container)
        .anchor_content(move || {
            text_field()
                .outlined()
                .read_only(true)
                .enabled(enabled)
                .line_limit(line_limit.unwrap_or(TextFieldLineLimit::SingleLine))
                .label(label.clone())
                .controller(field)
                .dropdown_anchor(TextFieldDropdownAnchor {
                    expanded,
                    on_toggle,
                })
                .trailing_icon(move || {
                    icon().painter(if expanded {
                        filled::ARROW_DROP_UP_SVG
                    } else {
                        filled::ARROW_DROP_DOWN_SVG
                    });
                })
                .modifier(modifier.clone().unwrap_or_default().fill_max_width());
        });
    if let Some(menu_content) = menu_content {
        popup.menu_content_shared(menu_content);
    }
}

#[cfg(test)]
mod tests {
    use compost_components::md3::{menus::menu_item, theme::MaterialTheme};
    use compost_ui::{
        State,
        accesskit::{Action, Role},
        provide_context,
        testing::UiTest,
        winit,
    };

    use super::*;

    #[compost]
    fn settings_choice(value: State<String>) {
        provide_context(MaterialTheme::default(), move || {
            exposed_dropdown("Engine", value.get()).menu_content(move |scope| {
                menu_item()
                    .menu(scope)
                    .label("Alternative")
                    .close_on_click(true)
                    .on_click(move || value.set("Alternative".to_owned()));
            });
        });
    }

    fn is_engine_combobox(node: &compost_ui::accesskit::Node) -> bool {
        node.role() == Role::ComboBox && node.label() == Some("Engine")
    }

    fn engine_combobox(
        session: &UiTest<'_>,
    ) -> (compost_ui::accesskit::NodeId, compost_ui::accesskit::Node) {
        let snapshot = session.inspect_accessibility().expect("published dropdown");
        let (id, node) = snapshot
            .find("Engine", Role::ComboBox)
            .expect("engine combo box");
        (id, node.clone())
    }

    #[test]
    fn exposed_field_owns_focus_and_restores_it_after_selecting_a_value() {
        let session = UiTest::new().viewport(320, 320).auto_advance(false);
        let value = session.state("Default".to_owned());
        let mut session = session.content(|| settings_choice(value));
        session.frame();
        let (id, closed) = engine_combobox(&session);
        assert_eq!(closed.role(), Role::ComboBox);
        assert_eq!(closed.value(), Some("Default"));
        assert_eq!(closed.is_expanded(), Some(false));
        assert!(session.accessibility_action(id, Action::Focus));
        session
            .on_node_matching("Engine combo box", is_engine_combobox)
            .assert_focused();
        assert_eq!(engine_combobox(&session).1.is_expanded(), Some(false));

        session.press_key(winit::keyboard::NamedKey::Enter);
        session.inject_key_event(compost_ui::KeyboardEvent::named(
            winit::keyboard::NamedKey::Enter,
            winit::event::ElementState::Released,
        ));
        session.frames(20);
        assert_eq!(engine_combobox(&session).1.is_expanded(), Some(true));
        session
            .on_node_matching("Alternative menu item", |node| {
                node.role() == Role::MenuItem && node.label() == Some("Alternative")
            })
            .perform_click();
        session.frames(20);
        let (after_id, closed) = engine_combobox(&session);
        assert_eq!(after_id, id);
        assert_eq!(closed.value(), Some("Alternative"));
        assert_eq!(closed.is_expanded(), Some(false));
        session
            .on_node_matching("Engine combo box", is_engine_combobox)
            .assert_focused();
    }
}
