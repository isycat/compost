use compost_components::{
    alignment::{CrossAxisAlignment, MainAxisAlignment},
    column::column,
    flow_row::flow_row,
    md3::{
        button::{ButtonSize, button},
        checkbox::checkbox,
        chip::chip,
        icon::icon,
        lazy_list::lazy_column,
        material_icons::filled,
        menus::{MenuController, menu_anchor, menu_item},
        slider::{SliderSize, slider},
        split_buttons::{
            SplitButtonSize, split_button_layout, split_leading_button, split_trailing_button,
        },
        surface::surface,
        switch::switch,
        text::text,
        theme::MaterialTheme,
    },
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::ModifierExt as _;
use compost_shard::{shard, use_router};
use compost_ui::{Dp, Modifier, compost, modifier::FocusModifierExt as _, remember, use_context};

use crate::{pages::material_components::MaterialComponentsPageDestination, res::I18N};

#[shard]
pub fn home_page() {
    let router = use_router();
    let sessions = use_context::<crate::app::AppLiveSessions>().map(|sessions| sessions.get());
    let width = remember(|| Dp(1000.0));
    lazy_column()
        .modifier(Modifier::new().fill_max_size().on_layout_coordinates(
            move |coordinates: compost_ui::LayoutCoordinates| {
                width.set_if_changed(Dp::from(coordinates.local_size.width));
            },
        ))
        .content_padding(Dp(32.0))
        .item_spacing(Dp(36.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .item(move || {
            let available = (width.get().0 - 64.0).max(0.0);
            let wide = available >= 820.0;
            let pane = Dp(if wide {
                ((available - 32.0) / 2.0).min(510.0)
            } else {
                available.min(540.0)
            });
            flow_row()
                .modifier(Modifier::new().fill_max_width())
                .main_axis_alignment(MainAxisAlignment::Center)
                .item_spacing(Dp(32.0))
                .line_spacing(Dp(32.0))
                .children(move || {
                    let theme = use_context::<MaterialTheme>()
                        .expect("MaterialTheme must be provided")
                        .get();
                    column()
                        .modifier(Modifier::new().width(pane))
                        .children(move || {
                            icon()
                                .painter(crate::COMPOST_ICON)
                                .size(Dp(56.0))
                                .tint(theme.color_scheme.primary);
                            spacer().modifier(Modifier::new().height(Dp(20.0)));
                            text("Compost").style(if wide {
                                theme.typography.display_large
                            } else {
                                theme.typography.display_medium
                            });
                            spacer().modifier(Modifier::new().height(Dp(12.0)));
                            text(I18N.text("ui-compost-home-title"))
                                .style(theme.typography.headline_small);
                            spacer().modifier(Modifier::new().height(Dp(16.0)));
                            text(I18N.text("ui-compost-home-description"))
                                .style(theme.typography.body_large)
                                .color(theme.color_scheme.on_surface_variant);
                            spacer().modifier(Modifier::new().height(Dp(24.0)));
                            button()
                                .filled()
                                .on_click(move || {
                                    router.with_mut(|router| {
                                        router.push(MaterialComponentsPageDestination { sessions })
                                    })
                                })
                                .child(|| text(I18N.text("ui-compost-home-browse")));
                        });
                    live_preview(pane);
                });
        });
}

#[compost]
fn live_preview(width: Dp) {
    let amount = remember(|| 0.6_f32);
    let enabled = remember(|| true);
    let show_value = remember(|| true);
    let size = remember(|| 1usize);
    let menu = remember(MenuController::new);
    let activations = remember(|| 0u32);
    let theme = use_context::<MaterialTheme>()
        .expect("MaterialTheme must be provided")
        .get();
    surface()
        .style(theme.color_scheme.surface_container_high.into())
        .shape(theme.shapes.extra_large)
        .modifier(Modifier::new().width(width))
        .child(move || {
            column()
                .modifier(Modifier::new().fill_max_width().padding_all(Dp(24.0)))
                .children(move || {
                    text(I18N.text("ui-compost-home-preview"))
                        .style(theme.typography.headline_small);
                    spacer().modifier(Modifier::new().height(Dp(20.0)));
                    text(I18N.text("ui-compost-home-preview-size"))
                        .style(theme.typography.title_small);
                    flow_row()
                        .item_spacing(Dp(8.0))
                        .line_spacing(Dp(4.0))
                        .children(move || {
                            for (index, label) in
                                ["XS", "S", "M", "L", "XL"].into_iter().enumerate()
                            {
                                chip()
                                    .filter(label)
                                    .selected(size.get() == index)
                                    .on_click(move || size.set(index));
                            }
                        });
                    spacer().modifier(Modifier::new().height(Dp(12.0)));
                    row()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            let label = I18N.text("ui-compost-home-preview-enabled");
                            switch(enabled.get())
                                .accessibility_label(label.clone())
                                .on_toggle(move |value| enabled.set(value));
                            spacer().modifier(Modifier::new().width(Dp(12.0)));
                            text(label);
                        });
                    row()
                        .cross_axis_alignment(CrossAxisAlignment::Center)
                        .children(move || {
                            let label = I18N.text("ui-compost-home-preview-show-value");
                            checkbox(show_value.get())
                                .accessibility_label(label.clone())
                                .on_toggle(move |value| show_value.set(value));
                            text(label);
                        });
                    spacer().modifier(Modifier::new().height(Dp(12.0)));
                    let strength = I18N.text("ui-compost-home-preview-amount");
                    if show_value.get() {
                        text(format!("{strength} · {:.0}%", amount.get() * 100.0));
                    } else {
                        text(strength.clone());
                    }
                    slider(amount.get())
                        .size(SliderSize::ALL[size.get()])
                        .modifier(Modifier::new().fill_max_width())
                        .accessibility_label(strength)
                        .disabled(!enabled.get())
                        .on_change(move |value| amount.set(value));
                    spacer().modifier(Modifier::new().height(Dp(12.0)));
                    let button_size = ButtonSize::ALL[size.get()];
                    let split_size = SplitButtonSize::ALL[size.get()];
                    let count = activations.get();
                    flow_row()
                        .item_spacing(Dp(12.0))
                        .line_spacing(Dp(12.0))
                        .children(move || {
                            button()
                                .filled()
                                .size(button_size)
                                .on_click(move || activations.with_mut(|count| *count += 1))
                                .child(|| text(I18N.text("ui-compost-home-try-button")));
                            menu_anchor()
                                .controller(menu)
                                .anchor_content(move || {
                                    split_button_layout()
                                        .leading_button(move || {
                                            split_leading_button()
                                                .size(split_size)
                                                .on_click(move || {
                                                    amount.set((amount.get() + 0.1).min(1.0))
                                                })
                                                .content(|| {
                                                    text(I18N.text("ui-compost-home-increase"))
                                                });
                                        })
                                        .trailing_button(move || {
                                            split_trailing_button()
                                                .size(split_size)
                                                .expanded(menu.with(MenuController::is_open))
                                                .accessibility_label(
                                                    I18N.text("ui-compost-home-value-options"),
                                                )
                                                .on_click(move || {
                                                    menu.with_mut(MenuController::toggle)
                                                })
                                                .content(|| {
                                                    icon().painter(filled::ARROW_DROP_DOWN_SVG)
                                                });
                                        });
                                })
                                .menu_content(move |scope| {
                                    for (label, value) in
                                        [("25%", 0.25), ("50%", 0.5), ("75%", 0.75)]
                                    {
                                        menu_item()
                                            .menu(scope)
                                            .label(label)
                                            .on_click(move || amount.set(value));
                                    }
                                });
                        });
                    text(I18N.format("ui-compost-home-activations", [("count", count.into())]));
                    button()
                        .text()
                        .on_click(move || {
                            amount.set(0.6);
                            enabled.set(true);
                            show_value.set(true);
                            activations.set(0);
                        })
                        .child(|| text(I18N.text("ui-compost-home-preview-reset")));
                });
        });
}
