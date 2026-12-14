use compost_components::{
    alignment::{Alignment, CrossAxisAlignment},
    animated_visibility::{VisibilityTransition, animated_visibility},
    boxed::boxed,
    column::column,
    flow_row::flow_row,
    md3::{
        divider::horizontal_divider,
        icon::icon,
        material_icons::filled,
        modifier::ModifierExt as _,
        ripple_state::RippleState,
        scaffold::scaffold,
        scrollable::ScrollableController,
        surface::surface,
        tabs::{TabsMotion, TabsVariant, tab, tabs},
        text::text,
        theme::MaterialTheme,
    },
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::{InteractionState, ModifierExt as _, Padding};
use compost_ui::{
    Callback, CallbackWith, Color, CursorEventContent, DownRequirement, Dp, Modifier,
    PointerEventPass, PressKeyEventType, RenderSlot, RenderSlotWith, State, compost,
    pointer_input::PointerWait, remember, use_context,
};

/// Scrolls vertically while the middle button is held away from its press position.
pub fn middle_click_auto_scroll(
    modifier: Modifier,
    controller: State<ScrollableController>,
) -> Modifier {
    modifier.pointer_input(controller, move |mut scope| async move {
        const DEAD_ZONE_PX: f32 = 12.0;
        const SPEED_PER_SEC: f32 = 3.6;
        while let Some(mut down) = scope
            .await_first_down(
                PointerEventPass::Initial,
                Some(PressKeyEventType::Middle),
                DownRequirement::Unconsumed,
            )
            .await
        {
            let Some(anchor) = down.local_position else {
                continue;
            };
            // Claim the press before the default Material autoscroll can start.
            down.change.consume();
            let mut cursor_y = anchor.y;
            let mut previous_frame: Option<compost_ui::time::Instant> = None;
            loop {
                match scope
                    .await_pointer_event_or_frame(PointerEventPass::Main)
                    .await
                {
                    PointerWait::Event(event) => {
                        if event.is_cancelled() {
                            return;
                        }
                        if let Some(position) = event.cursor_position {
                            cursor_y = position.y;
                        }
                        if let Some(mut change) = event.changes.into_iter().find(|change| {
                            change.pointer_id == down.change.pointer_id
                                && !change.content.is_navigation_button()
                        }) {
                            if let Some(position) = change.position() {
                                cursor_y = event.local_to_window.inverse_point(position).y;
                            }
                            change.consume();
                            if matches!(
                                change.content,
                                CursorEventContent::Released(PressKeyEventType::Middle)
                                    | CursorEventContent::Cancelled(PressKeyEventType::Middle)
                            ) {
                                break;
                            }
                        }
                    }
                    PointerWait::Frame(now) => {
                        let dt = previous_frame.replace(now).map_or(0.0, |previous| {
                            now.saturating_duration_since(previous)
                                .as_secs_f32()
                                .min(0.05)
                        });
                        let delta = cursor_y - anchor.y;
                        if delta.abs() > DEAD_ZONE_PX && dt > 0.0 {
                            let next = controller.with(|scroll| {
                                let mut position = scroll.child_position();
                                let y = (position.y - delta * SPEED_PER_SEC * dt)
                                    .clamp(-scroll.scroll_extent().height.to_f32(), 0.0);
                                if y == position.y {
                                    return None;
                                }
                                position.y = y;
                                Some(position)
                            });
                            if let Some(position) = next {
                                controller.with_mut(|scroll| scroll.set_scroll_position(position));
                            }
                        }
                    }
                }
            }
        }
    })
}

#[derive(Clone, PartialEq)]
pub struct AppTab {
    pub title: Option<String>,
    pub icon: Option<RenderSlot>,
}

/// Tracks the last observed state so automatic tab selection happens on transitions.
pub struct AutoTabSwitchController<S> {
    previous: Option<S>,
}

impl<S: PartialEq> AutoTabSwitchController<S> {
    pub fn new() -> Self {
        Self { previous: None }
    }

    pub fn select_on_change<T>(
        &mut self,
        state: S,
        select: impl FnOnce(&S) -> Option<T>,
    ) -> Option<T> {
        let tab = if self.previous.as_ref() == Some(&state) {
            None
        } else {
            select(&state)
        };
        self.previous = Some(state);
        tab
    }

    pub fn reset(&mut self) {
        self.previous = None;
    }
}

impl<S: PartialEq> Default for AutoTabSwitchController<S> {
    fn default() -> Self {
        Self::new()
    }
}

#[compost]
fn glow_when_selected(selected: bool, content: RenderSlot) {
    if selected {
        boxed().alignment(Alignment::Center).children(move || {
            let glow = content.clone();
            boxed()
                .modifier(Modifier::new().blur_unbounded(Dp(8.0)))
                .children(move || glow.render());
            content.render();
        });
    } else {
        content.render();
    }
}

#[compost]
pub fn app_layout(
    items: Vec<AppTab>,
    selected: usize,
    on_select: CallbackWith<usize>,
    content: RenderSlotWith<usize>,
    top_bar: Option<RenderSlot>,
    bottom_bar: Option<RenderSlot>,
    accent: Option<Color>,
    container: Option<Color>,
    modifier: Option<Modifier>,
) {
    let scheme = use_context::<MaterialTheme>().unwrap().get().color_scheme;
    let show_accent_indicator = selected < items.len();
    let app = scaffold()
        .modifier(modifier.unwrap_or_default().fill_max_size())
        .container_color(scheme.background)
        .top_bar(move || {
            if let Some(top) = &top_bar {
                top.render();
            }
            let items = items.clone();
            let bar = tabs(selected)
                .variant(TabsVariant::Secondary)
                .motion(TabsMotion::Tween)
                .modifier(Modifier::new().fill_max_width())
                .indicator_height(Dp(3.0))
                .container_color(accent.and(container).unwrap_or(scheme.surface))
                .active_content_color(accent.unwrap_or(scheme.primary))
                .inactive_content_color(if accent.is_some() {
                    scheme.on_surface_variant
                } else {
                    scheme.primary
                })
                .indicator_color(accent.unwrap_or(scheme.primary))
                .divider_color(scheme.outline_variant)
                .on_select_shared(on_select.clone())
                .content(move |scope| {
                    for (index, item) in items.iter().enumerate() {
                        let tab = tab(scope);
                        if let Some(title) = item.title.clone() {
                            tab.text_content(move || {
                                let title = title.clone();
                                glow_when_selected(
                                    accent.is_some() && index == selected,
                                    move || {
                                        text(title.clone());
                                    },
                                );
                            });
                        }
                        if let Some(icon) = item.icon.clone() {
                            tab.icon_content(move || {
                                glow_when_selected(
                                    accent.is_some() && index == selected,
                                    icon.clone(),
                                );
                            });
                        }
                        if item.title.is_none() && item.icon.is_none() {
                            tab.title(|| {});
                        }
                    }
                });
            if let Some(accent) = accent {
                bar.indicator(move || {
                    if show_accent_indicator {
                        let shape = crate::decoration::rounded(Dp(2.0));
                        boxed()
                            .modifier(
                                Modifier::new()
                                    .fill_max_size()
                                    .padding_symmetric(Dp(12.0), Dp::ZERO),
                            )
                            .children(move || {
                                boxed().modifier(
                                    Modifier::new()
                                        .match_parent_size()
                                        .blur_unbounded(Dp(7.0))
                                        .background_with_shape(accent, shape),
                                );
                                boxed().modifier(
                                    Modifier::new()
                                        .match_parent_size()
                                        .background_with_shape(accent, shape),
                                );
                            });
                    }
                });
            }
        })
        .content(move || {
            column()
                .modifier(Modifier::new().fill_max_size())
                .children({
                    let content = content.clone();
                    move || content.render(selected)
                });
        });
    if let Some(bottom) = bottom_bar {
        app.bottom_bar_shared(bottom);
    }
}

#[compost]
pub fn collapsible_section(
    title: RenderSlot,
    content: RenderSlot,
    initial_collapsed: Option<bool>,
    on_change: Option<CallbackWith<bool>>,
    dividers: Option<bool>,
    title_padding: Option<Padding>,
    accent: Option<Color>,
    modifier: Option<Modifier>,
) {
    let collapsed = remember(|| initial_collapsed.unwrap_or(false));
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let scheme = use_context::<MaterialTheme>().unwrap().get().color_scheme;
    column()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .children(move || {
            if dividers.unwrap_or(true) {
                horizontal_divider();
            }
            let title = title.clone();
            let on_change = on_change.clone();
            let is_collapsed = collapsed.get();
            let click = Callback::new(move || {
                let next = !collapsed.get();
                collapsed.set(next);
                if let Some(callback) = &on_change {
                    callback.call(next);
                }
            });
            row()
                .modifier(
                    Modifier::new()
                        .fill_max_width()
                        .hoverable(interaction, true)
                        .background(scheme.surface)
                        .clickable(crate::selection::material_click_args(
                            click,
                            interaction,
                            ripple,
                        ))
                        .ripple_indication(interaction, ripple, accent.unwrap_or(scheme.primary))
                        .padding(title_padding.unwrap_or(Padding::new(
                            Dp(16.0),
                            Dp(8.0),
                            Dp(16.0),
                            Dp(12.0),
                        ))),
                )
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    boxed()
                        .modifier(Modifier::new().weight(1.0))
                        .children_shared(title.clone());
                    icon()
                        .painter(if is_collapsed {
                            filled::EXPAND_MORE_SVG
                        } else {
                            filled::EXPAND_LESS_SVG
                        })
                        .content_description(if is_collapsed { "Expand" } else { "Collapse" })
                        .size(Dp(24.0));
                });
            if dividers.unwrap_or(true) {
                horizontal_divider();
            }
            let transition =
                VisibilityTransition::fade().resize_vertically(0.0, Alignment::BottomCenter, true);
            animated_visibility(!is_collapsed, content.clone())
                .enter(transition)
                .exit(transition);
        });
}

#[derive(Clone, PartialEq)]
pub struct Breadcrumb {
    pub label: String,
    pub icon: Option<RenderSlot>,
    pub activate: Callback,
}

#[compost]
pub fn breadcrumbs(
    items: Vec<Breadcrumb>,
    #[prop(into)] root_text: String,
    on_root_click: Callback,
    modifier: Option<Modifier>,
    show_root: Option<bool>,
) {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    let scheme = theme.color_scheme;
    let mut style = theme.typography.body_large;
    style.letter_spacing = Dp(style.font_size.0 * 0.15);
    let show_root = show_root.unwrap_or(true);
    column()
        .modifier(modifier.unwrap_or_default())
        .children(move || {
            let items = items.clone();
            let root_text = root_text.clone();
            row()
                .modifier(
                    Modifier::new()
                        .background(scheme.background)
                        .fill_max_width()
                        .padding_symmetric(Dp(16.0), Dp(12.0)),
                )
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if show_root {
                        let interaction = remember(InteractionState::new);
                        let ripple = remember(RippleState::new);
                        let click = crate::selection::material_click_args(
                            on_root_click,
                            interaction,
                            ripple,
                        );
                        text(root_text.to_uppercase())
                            .style(style)
                            .color(scheme.primary)
                            .modifier(
                                Modifier::new()
                                    .height(Dp(32.0))
                                    .clickable(click)
                                    .ripple_indication(interaction, ripple, scheme.on_surface)
                                    .padding_symmetric(Dp(8.0), Dp(4.0)),
                            );
                    }
                    for (i, item) in items.iter().enumerate() {
                        if show_root || i > 0 {
                            spacer().modifier(Modifier::new().width(Dp(8.0)));
                            text(">").style(style).color(scheme.on_surface_variant);
                            spacer().modifier(Modifier::new().width(Dp(8.0)));
                        }
                        let item = item.clone();
                        let interaction = remember(InteractionState::new);
                        let ripple = remember(RippleState::new);
                        let click = crate::selection::material_click_args(
                            item.activate,
                            interaction,
                            ripple,
                        );
                        row()
                            .modifier(
                                Modifier::new()
                                    .height(Dp(32.0))
                                    .clickable(click)
                                    .ripple_indication(interaction, ripple, scheme.on_surface)
                                    .padding_symmetric(Dp(8.0), Dp::ZERO),
                            )
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || {
                                text(item.label.to_uppercase())
                                    .style(style)
                                    .color(scheme.primary);
                                if let Some(icon) = &item.icon {
                                    spacer().modifier(Modifier::new().width(Dp(4.0)));
                                    icon.render();
                                }
                            });
                    }
                });
            horizontal_divider().modifier(Modifier::new().height(Dp(1.7)));
        });
}

#[derive(Clone, PartialEq)]
pub struct StatusItem {
    pub label: String,
    pub value: String,
    pub color: Option<Color>,
    pub icon: Option<RenderSlot>,
    pub activate: Option<Callback>,
}

#[compost]
pub fn status_dashboard(
    items: Vec<StatusItem>,
    columns: Option<usize>,
    modifier: Option<Modifier>,
) {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    surface()
        .modifier(modifier.unwrap_or_default().fill_max_width())
        .style(theme.color_scheme.surface_variant.with_alpha(0.3).into())
        .shape(theme.shapes.medium)
        .child(move || {
            let items = items.clone();
            flow_row()
                .modifier(Modifier::new().padding_all(Dp(16.0)))
                .item_spacing(Dp(24.0))
                .line_spacing(Dp(16.0))
                .max_items_per_line(columns.unwrap_or(3).max(1))
                .children(move || {
                    for item in &items {
                        status_box(item.clone());
                    }
                });
        });
}

#[compost]
fn status_box(item: StatusItem) {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    let scheme = theme.color_scheme;
    let mut label_style = theme.typography.label_small;
    label_style.font_weight = 700;
    let mut value_style = theme.typography.body_large;
    value_style.font_weight = 500;
    let frame = crate::clickable_modifier(Modifier::new(), item.activate);
    let value_color = item.color.unwrap_or(scheme.on_surface);
    column().children(move || {
        text(item.label.to_uppercase())
            .style(label_style)
            .color(scheme.on_surface_variant.with_alpha(0.7));
        spacer().modifier(Modifier::new().height(Dp(4.0)));
        let frame = frame.clone();
        let item = item.clone();
        boxed()
            .modifier(Modifier::new().offset(Dp(-4.0), Dp::ZERO))
            .children(move || {
                let item = item.clone();
                row()
                    .modifier(frame.clone().padding_symmetric(Dp(4.0), Dp::ZERO))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        if let Some(icon) = &item.icon {
                            icon.render();
                            spacer().modifier(Modifier::new().width(Dp(4.0)));
                        }
                        text(item.value.clone())
                            .style(value_style)
                            .color(value_color)
                            .modifier(Modifier::new().padding(compost_ui::Insets::new(
                                Dp::ZERO,
                                Dp::ZERO,
                                Dp::ZERO,
                                Dp(2.0),
                            )));
                    });
            });
    });
}

#[compost]
pub fn overlay_box(
    content: RenderSlot,
    overlay: RenderSlot,
    passthrough: Option<bool>,
    modifier: Option<Modifier>,
) {
    boxed()
        .modifier(modifier.unwrap_or_default().fill_max_size())
        .children(move || {
            content.render();
            let frame = Modifier::new().match_parent_size();
            boxed()
                .modifier(if passthrough.unwrap_or(true) {
                    frame
                } else {
                    frame.pointer_input_once(|mut scope| async move {
                        loop {
                            let event = scope.await_pointer_event(PointerEventPass::Initial).await;
                            if event.is_cancelled() {
                                break;
                            }
                            for mut change in event.changes {
                                change.consume();
                            }
                        }
                    })
                })
                .children_shared(overlay.clone());
        });
}

#[cfg(test)]
mod tab_tests {
    use std::time::Duration;

    use compost_components::md3::theme::material_theme;
    use compost_ui::{MOUSE_POINTER_ID, PxPosition, accesskit::Role, testing::UiTest};

    use super::*;

    #[test]
    fn tab_selection_and_body_follow_pointer_reversals_across_late_frames() {
        let mut ui = UiTest::new().viewport(300, 180).content(|| {
            material_theme().child(|| {
                let selected = remember(|| 0usize);
                let tabs = ["Database", "Teams"].map(|title| AppTab {
                    title: Some(title.into()),
                    icon: None,
                });
                app_layout(
                    tabs.into(),
                    selected.get(),
                    move |index| selected.set(index),
                    |index: usize| {
                        text(["Abomasnow", "Tournament"][index]);
                    },
                )
                .accent(Color::BLUE);
            });
        });
        ui.frames(2);
        for (index, gap_ms) in [(1, 16), (0, 750), (1, 16), (0, 16), (1, 1250)] {
            let point = PxPosition::from_f64_arr2([75.0 + index as f64 * 150.0, 24.0]);
            ui.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            ui.advance(Duration::from_millis(gap_ms));
            ui.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            ui.advance(Duration::from_millis(16));
            let tree = ui.accessibility_snapshot().unwrap();
            let visible: Vec<_> = tree
                .nodes
                .iter()
                .map(|(_, node)| node)
                .filter(|node| !node.is_hidden())
                .collect();
            let mut tabs: Vec<_> = visible
                .iter()
                .filter(|node| node.role() == Role::Tab)
                .collect();
            tabs.sort_by(|a, b| a.bounds().unwrap().x0.total_cmp(&b.bounds().unwrap().x0));
            assert_eq!(tabs.len(), 2);
            let labels = ["Abomasnow", "Tournament"];
            for tab in 0..2 {
                assert_eq!(tabs[tab].is_selected(), Some(tab == index));
                assert_eq!(
                    visible
                        .iter()
                        .any(|node| { [node.label(), node.value()].contains(&Some(labels[tab])) }),
                    tab == index
                );
            }
        }
    }
}

#[cfg(test)]
mod overlay_tests {
    use compost_ui::{
        Callback, PxPosition,
        testing::{TestProbe, UiTest},
    };

    use super::*;

    #[test]
    fn overlay_passthrough_dispatches_to_the_hit_child_and_modal_overlay_consumes_the_press() {
        for passthrough in [true, false] {
            let clicks = TestProbe::new(Vec::new());
            let mut view = UiTest::new().viewport(120, 80).content(|| {
                let under = clicks.clone();
                let over = clicks.clone();
                overlay_box(
                    move || {
                        let under = under.clone();
                        boxed().modifier(crate::clickable_modifier(
                            Modifier::new().fill_max_size(),
                            Some(Callback::new(move || {
                                under.with_mut(|log| log.push("under"))
                            })),
                        ));
                    },
                    move || {
                        let over = over.clone();
                        boxed().modifier(crate::clickable_modifier(
                            Modifier::new().size(Dp(40.0), Dp(40.0)),
                            Some(Callback::new(move || over.with_mut(|log| log.push("over")))),
                        ));
                    },
                )
                .passthrough(passthrough);
            });
            view.frames(2);
            view.click_at(PxPosition::from_f32_xy(16.0, 16.0));
            view.click_at(PxPosition::from_f32_xy(100.0, 64.0));
            let expected: &[&str] = if passthrough { &["over", "under"] } else { &[] };
            assert_eq!(clicks.get(), expected);
        }
    }
}
