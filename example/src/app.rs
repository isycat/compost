use compost_components::{
    alignment::{Alignment, CrossAxisAlignment},
    boxed::boxed,
    column::column,
    md3::{
        app_bar::top_app_bar,
        button::button,
        dialog::{DialogController, basic_dialog, dialog},
        icon::icon,
        icon_button::icon_button,
        material_icons::{filled, outlined},
        menus::{MenuController, MenuItemSelectionMode, menu_anchor, menu_item},
        navigation_drawer::navigation_drawer_item,
        scaffold::scaffold,
        side_sheet::{SideSheetController, modal_side_sheet},
        surface::surface,
        text::text,
        theme::{MaterialTheme, material_theme},
    },
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::ModifierExt as _;
use compost_i18n::{I18n, langid};
use compost_shard::{RouterController, RouterDestination, shard_home};
use compost_ui::{
    Asset, Color, Dp, Modifier, RenderSlotWith, State, WindowInsets, compost, launch,
    modifier::FocusModifierExt as _, provide_context, remember, use_context, with_frame_time,
};

use crate::{
    pages::{
        custom_shader::CustomShaderPageDestination,
        glass_components::GlassComponentsPageDestination,
        home::HomePageDestination,
        material_components::{MaterialComponentsPageDestination, current_article},
    },
    res::I18N,
};

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct AppLiveSessions {
    pub drawer: crate::pages::LiveDrawerSession,
    pub rail: crate::pages::LiveRailSession,
    pub side_sheet: crate::pages::LiveSideSheetSession,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct AppNavigationHandles {
    pub router: State<RouterController>,
    pub directory: State<SideSheetController>,
    pub sessions: Option<AppLiveSessions>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct GalleryAppearance(pub(crate) State<usize>);

#[compost]
pub(crate) fn app(
    navigation: Option<AppNavigationHandles>,
    on_navigation_ready: Option<compost_ui::CallbackWith<AppNavigationHandles>>,
) {
    let appearance = remember(|| 0);
    let content = compost_ui::RenderSlot::new(move || {
        let handles = if let Some(navigation) = navigation {
            navigation
        } else {
            AppNavigationHandles {
                directory: remember(|| SideSheetController::new(false)),
                router: remember(|| RouterController::with_root(HomePageDestination {})),
                sessions: None,
            }
        };
        let side_sheet_controller = handles.directory;
        let nav_controller = handles.router;
        let content = RenderSlotWith::new(move |sessions: AppLiveSessions| {
            if let Some(on_ready) = on_navigation_ready {
                on_ready.call(AppNavigationHandles {
                    sessions: Some(sessions),
                    ..handles
                });
            }
            let wide = remember(|| false);
            let article_navigation = cfg!(target_family = "wasm")
                && wide.get()
                && nav_controller.with(|router| current_article(router).is_some());
            let layout = scaffold().window_insets(WindowInsets::SafeDrawing);
            if !article_navigation {
                layout.top_bar(move || {
                    let app_bar = top_app_bar()
                        .title(I18N.text(
                            if nav_controller.with(|router| {
                                router.current_is::<MaterialComponentsPageDestination>()
                                    || current_article(router).is_some()
                            }) {
                                "Material Design 3"
                            } else {
                                "ui-examples"
                            },
                        ))
                        .navigation_icon(move || {
                            navigation_button(nav_controller, side_sheet_controller);
                        });
                    app_bar.action(move || gallery_settings(appearance));
                    app_bar.action(|| {
                        gallery_language_button();
                    });
                });
            }
            layout.content(move || {
                surface()
                    .modifier(Modifier::new().fill_max_size().on_layout_coordinates(
                        move |coordinates: compost_ui::LayoutCoordinates| {
                            let next = Dp::from(coordinates.local_size.width).0 >= 840.0;
                            if cfg!(target_family = "wasm") && wide.get() != next {
                                wide.set(next);
                            }
                        },
                    ))
                    .child(move || {
                        row()
                            .modifier(Modifier::new().fill_max_size())
                            .children(move || {
                                if article_navigation {
                                    column()
                                        .modifier(
                                            Modifier::new()
                                                .width(Dp(88.0))
                                                .padding_symmetric(Dp::ZERO, Dp(8.0)),
                                        )
                                        .cross_axis_alignment(CrossAxisAlignment::Center)
                                        .children(move || {
                                            navigation_button(
                                                nav_controller,
                                                side_sheet_controller,
                                            );
                                            gallery_settings(appearance);
                                            gallery_language_button();
                                        });
                                }
                                boxed()
                                    .modifier(Modifier::new().weight(1.0).fill_max_height())
                                    .children(move || {
                                        provide_context(sessions, move || {
                                            shard_home().controller(nav_controller)
                                        });
                                    });
                            });
                        modal_side_sheet(side_sheet_controller).side_sheet_content(move || {
                            column()
                                .modifier(Modifier::new().fill_max_width())
                                .children(move || {
                                    drawer_header();
                                    nav_item(
                                        "ui-home",
                                        HomePageDestination {},
                                        nav_controller,
                                        side_sheet_controller,
                                    )
                                    .icon_asset(outlined::HOME_SVG)
                                    .selected_icon_asset(filled::HOME_SVG);
                                    nav_item(
                                        "ui-material-components",
                                        MaterialComponentsPageDestination {
                                            sessions: Some(sessions),
                                        },
                                        nav_controller,
                                        side_sheet_controller,
                                    )
                                    .icon_asset(outlined::WIDGETS_SVG)
                                    .selected_icon_asset(filled::WIDGETS_SVG);
                                    nav_item(
                                        "ui-glass-components",
                                        GlassComponentsPageDestination {},
                                        nav_controller,
                                        side_sheet_controller,
                                    )
                                    .icon_asset(outlined::WATER_DROP_SVG)
                                    .selected_icon_asset(filled::WATER_DROP_SVG);
                                    nav_item(
                                        "ui-custom-shader",
                                        CustomShaderPageDestination {},
                                        nav_controller,
                                        side_sheet_controller,
                                    )
                                    .icon_asset(outlined::PALETTE_SVG)
                                    .selected_icon_asset(filled::PALETTE_SVG);
                                });
                        });
                    });
            });
        });
        crate::pages::live_drawer_host(
            side_sheet_controller,
            nav_controller,
            RenderSlotWith::new(move |drawer| {
                crate::pages::live_side_sheet_host(
                    side_sheet_controller,
                    nav_controller,
                    RenderSlotWith::new(move |side_sheet| {
                        crate::pages::live_rail_host(
                            side_sheet_controller,
                            nav_controller,
                            RenderSlotWith::new(move |rail| {
                                content.render(AppLiveSessions {
                                    drawer,
                                    rail,
                                    side_sheet,
                                });
                            }),
                        );
                    }),
                );
            }),
        );
    });
    material_theme()
        .theme(move || match appearance.get() {
            1 => MaterialTheme::for_appearance(false),
            2 => MaterialTheme::for_appearance(true),
            _ => MaterialTheme::following_system(),
        })
        .child(move || {
            let content = content.clone();
            provide_context(GalleryAppearance(appearance), move || content.render());
        });
}

#[compost]
fn gallery_language_button() {
    if let Some(locale) = I18n::try_current() {
        button()
            .text()
            .accessibility_label(
                I18N.format(
                    "ui-switch-language",
                    [(
                        "language",
                        I18N.text(if locale.locale() == langid!("zh-CN") {
                            "ui-english"
                        } else {
                            "ui-language-chinese"
                        })
                        .into(),
                    )],
                ),
            )
            .on_click(move || {
                let chinese = locale.locale() == langid!("zh-CN");
                locale.set_locale(if chinese {
                    langid!("en")
                } else {
                    langid!("zh-CN")
                });
            })
            .child(move || {
                text(if locale.locale() == langid!("zh-CN") {
                    "English"
                } else {
                    "简体中文"
                });
            });
    }
}

#[compost]
fn gallery_settings(appearance: State<usize>) {
    const MODES: [&str; 3] = ["ui-gallery-system-theme", "ui-glass-light", "ui-glass-dark"];
    let menu = remember(MenuController::default);
    let about = remember(|| DialogController::new(false));
    menu_anchor()
        .controller(menu)
        .anchor_content(move || {
            button()
                .text()
                .accessibility_label(I18N.text("ui-gallery-appearance"))
                .on_click(move || menu.with_mut(MenuController::toggle))
                .child(move || text(I18N.text(MODES[appearance.get()])));
        })
        .menu_content(move |scope| {
            for (index, label) in MODES.into_iter().enumerate() {
                menu_item()
                    .menu(scope)
                    .label(I18N.text(label))
                    .selection_mode(MenuItemSelectionMode::Radio)
                    .selected(appearance.get() == index)
                    .on_click(move || appearance.set(index));
            }
            menu_item()
                .menu(scope)
                .label(I18N.text("ui-gallery-about"))
                .on_click(move || about.with_mut(DialogController::open));
        });
    dialog(move || about.with_mut(DialogController::close))
        .controller(about)
        .accessibility_label(I18N.text("ui-gallery-about"))
        .content(move || {
            basic_dialog()
                .headline(I18N.text("ui-gallery-about"))
                .supporting_text(I18N.text("ui-gallery-about-goal"))
                .content(|| {
                    let theme = use_context::<MaterialTheme>().unwrap().get();
                    column().children(move || {
                        text(I18N.text("ui-gallery-about-references"))
                            .style(theme.typography.title_medium);
                        use crate::pages::external_link;
                        external_link("Compost on GitHub", "https://github.com/isycat/compost");
                        external_link("Tessera", "https://github.com/tessera-ui/tessera");
                        external_link(
                            "Compose Multiplatform",
                            "https://github.com/JetBrains/compose-multiplatform",
                        );
                        external_link("Material Design 3", "https://m3.material.io/");
                        external_link("Cranpose", "https://github.com/samoylenkodmitry/Cranpose");
                        external_link("FerroUI", "https://github.com/wieslawsoltes/FerroUI");
                        spacer().modifier(Modifier::new().height(Dp(12.0)));
                        text(I18N.text("ui-gallery-about-credit"))
                            .style(theme.typography.body_small);
                        external_link(
                            "Noun Project / CC BY 3.0",
                            "https://thenounproject.com/icon/compostable-107010/",
                        );
                    });
                })
                .confirm_button(move || {
                    button()
                        .text()
                        .on_click(move || about.with_mut(DialogController::close))
                        .child(|| text(I18N.text("ui-gallery-close")));
                });
        });
}

#[compost]
fn drawer_header() {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(Dp(56.0))
                .padding_symmetric(Dp(16.0), Dp::ZERO),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            icon().painter(crate::COMPOST_ICON).size(Dp(28.0));
            spacer().modifier(Modifier::new().width(Dp(12.0)));
            text("Compost")
                .style(theme.typography.title_large)
                .color(theme.color_scheme.on_surface);
        });
}

#[compost]
fn nav_item<D: RouterDestination + Clone + PartialEq>(
    #[prop(into)] headline: String,
    destination: D,
    nav_controller: State<RouterController>,
    side_sheet_controller: State<SideSheetController>,
    icon_asset: Option<Asset>,
    selected_icon_asset: Option<Asset>,
) {
    let selected = nav_controller.with(RouterController::current_is::<D>);
    let item = navigation_drawer_item()
        .label(I18N.text(headline))
        .on_click(move || {
            nav_controller.with_mut(|router| router.reset(destination.clone()));
            side_sheet_controller.with_mut(|c| {
                if c.is_open() {
                    c.close();
                }
            });
        })
        .selected(selected);
    let asset = if selected {
        selected_icon_asset.or(icon_asset)
    } else {
        icon_asset
    };
    if let Some(asset) = asset {
        item.icon(move || {
            icon().painter(asset).size(Dp(24.0));
        });
    }
}

#[compost]
pub(crate) fn navigation_button(
    router: State<RouterController>,
    drawer: State<SideSheetController>,
) {
    let back = router.with(current_article).is_some();
    let target = if back { 1.0 } else { 0.0 };
    let fade = remember(|| target);
    launch(back, async move {
        if fade.get() == target {
            return;
        }
        let from = fade.get();
        let mut start = None;
        loop {
            let done = with_frame_time(|now| {
                let start = *start.get_or_insert(now);
                let t = (now.saturating_duration_since(start).as_secs_f32() / 0.2).clamp(0.0, 1.0);
                let eased = t * t * (3.0 - 2.0 * t);
                fade.set(if t == 1.0 {
                    target
                } else {
                    from + (target - from) * eased
                });
                t == 1.0
            })
            .await;
            if done {
                break;
            }
        }
    });
    let color = use_context::<MaterialTheme>()
        .unwrap()
        .get()
        .color_scheme
        .on_surface;
    boxed()
        .modifier(Modifier::new().size(Dp(48.0), Dp(48.0)))
        .alignment(Alignment::Center)
        .children(move || {
            icon_button()
                .standard()
                .icon(filled::MENU_OPEN_SVG)
                .content_color(Color::TRANSPARENT)
                .accessibility_label(I18N.text(if back {
                    "ui-back-to-components"
                } else {
                    "ui-open-navigation-drawer"
                }))
                .on_click(move || {
                    if router.with(current_article).is_some() {
                        router.with_mut(RouterController::pop);
                    } else {
                        drawer.with_mut(|drawer| {
                            if drawer.is_open() {
                                drawer.close();
                            } else {
                                drawer.open();
                            }
                        });
                    }
                });
            icon()
                .painter(filled::MENU_OPEN_SVG)
                .tint(color.with_alpha(1.0 - fade.get()));
            icon()
                .painter(filled::ARROW_BACK_SVG)
                .tint(color.with_alpha(fade.get()));
        });
}

#[cfg(test)]
#[compost]
pub(crate) fn app_fixture(
    navigation: compost_ui::testing::TestProbe<Option<AppNavigationHandles>>,
) {
    let handles = AppNavigationHandles {
        directory: remember(|| SideSheetController::new(true)),
        router: remember(|| RouterController::with_root(HomePageDestination {})),
        sessions: None,
    };
    app()
        .navigation(handles)
        .on_navigation_ready(move |handles| navigation.set(Some(handles)));
}

#[cfg(test)]
mod tests {
    use compost_ui::{
        accesskit::{Action, Role},
        testing::{TestProbe, UiTest},
    };

    use super::*;

    fn click_action(
        snapshot: &compost_ui::testing::AccessibilitySnapshot,
        label: &str,
    ) -> compost_ui::accesskit::NodeId {
        snapshot
            .nodes()
            .iter()
            .find(|(_, node)| crate::has_label(node, label) && node.supports_action(Action::Click))
            .unwrap_or_else(|| panic!("missing action {label}"))
            .0
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    #[ignore = "requires a native GPU adapter for pointer-driven app navigation"]
    fn leaving_material_directory_through_the_app_drawer_keeps_destinations_live() {
        fn click(renderer: &mut compost_ui::testing::UiTest, label: &str) {
            let snapshot = renderer.inspect_accessibility().unwrap();
            let (_, node) = snapshot
                .reading_order()
                .find(|(_, node)| {
                    crate::has_label(node, label)
                        && node.supports_action(Action::Click)
                        && !node.is_hidden()
                        && node.bounds().is_some()
                })
                .unwrap_or_else(|| panic!("missing visible navigation action {label}"));
            let bounds = node.bounds().unwrap();
            let point = compost_ui::PxPosition::from_f32_xy(
                ((bounds.x0 + bounds.x1) * 0.5) as f32,
                ((bounds.y0 + bounds.y1) * 0.5) as f32,
            );
            renderer.pointer_press(
                compost_ui::MOUSE_POINTER_ID,
                point,
                compost_ui::PressKeyEventType::Left,
            );
            renderer.frames(1);
            renderer.pointer_move(compost_ui::MOUSE_POINTER_ID, point);
            renderer.pointer_release(
                compost_ui::MOUSE_POINTER_ID,
                point,
                compost_ui::PressKeyEventType::Left,
            );
            renderer.frames(1);
            renderer.frames(24);
        }

        let session = compost_ui::RuntimeSession::new();
        let _session = session.enter();
        let mut registry = compost_ui::EntryRegistry::new();
        registry.register_package(compost_components::ComponentsPackage);
        registry.register_package(crate::res::i18n());
        registry.register_package(crate::pages::FONTS);
        registry.register_package(crate::pages::custom_shader::CustomShaderPackage);
        let navigation = TestProbe::default();
        let observed = navigation.clone();
        let mut renderer = compost_ui::testing::UiTest::new()
            .viewport(1200, 800)
            .rendered(registry.finish())
            .content(move || app_fixture(observed.clone()));
        renderer.frames(8);
        let handles = navigation.get().unwrap();
        for label in [
            "Home",
            "Glass components",
            "Custom shader",
            "Material components",
        ] {
            if !handles.directory.with(SideSheetController::is_open) {
                click(&mut renderer, "Open navigation drawer");
            }
            click(&mut renderer, "Material components");
            assert!(
                handles
                    .router
                    .with(RouterController::current_is::<MaterialComponentsPageDestination>)
            );
            assert!(!handles.directory.with(SideSheetController::is_open));
            click(&mut renderer, "Open navigation drawer");
            click(&mut renderer, label);
            assert!(handles.router.with(|router| match label {
                "Home" => router.current_is::<HomePageDestination>(),
                "Glass components" => router.current_is::<GlassComponentsPageDestination>(),
                "Custom shader" => router.current_is::<CustomShaderPageDestination>(),
                "Material components" => router.current_is::<MaterialComponentsPageDestination>(),
                _ => unreachable!(),
            }));
            assert!(!handles.directory.with(SideSheetController::is_open));
            assert!(
                renderer
                    .read_pixels()
                    .chunks_exact(4)
                    .any(|pixel| pixel[3] > 0)
            );
        }
    }

    #[test]
    fn system_back_returns_from_a_component_article_to_the_directory() {
        use compost_ui::system_back::{BackSwipeEdge, SystemBackEvent};

        let navigation = TestProbe::default();
        let mut session = UiTest::new()
            .content(|| app_fixture(navigation.clone()))
            .viewport(1200, 1600);
        session.run(|| compost_ui::EntryRegistry::new().register_package(crate::res::i18n()));
        session.frame();
        let router = navigation.get().unwrap().router;
        let directory = click_action(
            &session.inspect_accessibility().unwrap(),
            "Material components",
        );
        assert!(session.accessibility_action(directory, Action::Click));
        session.advance(std::time::Duration::from_millis(1_000));
        session.advance(std::time::Duration::from_millis(500));
        session.advance(std::time::Duration::from_millis(500));
        let article = click_action(
            &session.inspect_accessibility().unwrap(),
            "Open Button groups specifications",
        );
        assert!(session.accessibility_action(article, Action::Click));
        session.advance(std::time::Duration::from_millis(100));
        assert!(session.run(|| router.with(current_article).is_some()));

        session.dispatch_system_back(SystemBackEvent::Started(BackSwipeEdge::Left));
        session.dispatch_system_back(SystemBackEvent::Progress {
            progress: 0.5,
            edge: BackSwipeEdge::Left,
        });
        let preview = session.advance(std::time::Duration::from_millis(100));
        assert!(preview.node("component-article-18").bounds().x.0 > 0);
        assert!(session.run(|| router.with(current_article).is_some()));
        session.dispatch_system_back(SystemBackEvent::Cancelled);
        session.advance(std::time::Duration::from_millis(200));
        assert!(session.run(|| router.with(current_article).is_some()));

        session.dispatch_system_back(SystemBackEvent::Committed);
        session.advance(std::time::Duration::from_millis(100));
        assert!(session.run(|| {
            router.with(RouterController::current_is::<MaterialComponentsPageDestination>)
        }));
        let article = click_action(
            &session.inspect_accessibility().unwrap(),
            "Open Button groups specifications",
        );
        assert!(session.accessibility_action(article, Action::Click));
    }

    #[test]
    fn language_switch_preserves_route_and_edited_control_state_in_both_directions() {
        let navigation = TestProbe::default();
        let mut session = UiTest::new()
            .content(|| app_fixture(navigation.clone()))
            .viewport(1200, 1600);
        session.run(|| compost_ui::EntryRegistry::new().register_package(crate::res::i18n()));
        session.frame();
        let handles = navigation.get().unwrap();
        session.run(|| {
            handles.directory.with_mut(SideSheetController::close);
            handles
                .router
                .with_mut(|router| router.replace(GlassComponentsPageDestination {}));
        });
        session.advance(std::time::Duration::from_millis(1_000));
        session.advance(std::time::Duration::from_millis(500));
        session.advance(std::time::Duration::from_millis(500));
        let language = session.run(|| {
            I18N.format(
                "ui-switch-language",
                [("language", I18N.text("ui-language-chinese").into())],
            )
        });
        let (blur_override, blur_radius) = session.run(|| {
            (
                I18N.text("ui-glass-custom-blur"),
                I18N.text("ui-blur-radius"),
            )
        });
        let accessibility = session.inspect_accessibility().unwrap();
        let language = accessibility
            .find(&language, Role::Button)
            .expect("language action")
            .0;
        let blur_override = accessibility
            .find(&blur_override, Role::Switch)
            .expect("glass blur override after navigation")
            .0;
        assert!(session.accessibility_action(blur_override, Action::Click));
        session.frames(1);
        let accessibility = session.inspect_accessibility().unwrap();
        let (slider, initial_value) = accessibility
            .find(&blur_radius, Role::Slider)
            .map(|(id, node)| (id, node.numeric_value().unwrap()))
            .expect("glass blur slider after enabling the override");
        assert!(session.accessibility_action(slider, Action::Increment));
        session.frames(1);
        let accessibility = session.inspect_accessibility().unwrap();
        let value = accessibility
            .nodes()
            .iter()
            .find(|(id, _)| *id == slider)
            .unwrap()
            .1
            .numeric_value()
            .unwrap();
        assert!(value > initial_value);
        let labels = |snapshot: &compost_ui::testing::AccessibilitySnapshot| {
            snapshot
                .nodes()
                .iter()
                .filter_map(|(_, node)| node.label().map(str::to_owned))
                .collect::<Vec<_>>()
        };
        let english = labels(&accessibility);
        for index in 0..2 {
            assert!(session.accessibility_action(language, Action::Click));
            session.frames(1);
            assert!(session.run(|| {
                handles
                    .router
                    .with(RouterController::current_is::<GlassComponentsPageDestination>)
            }));
            let current = session.inspect_accessibility().unwrap();
            assert_eq!(
                current
                    .nodes()
                    .iter()
                    .find(|(id, _)| *id == slider)
                    .unwrap()
                    .1
                    .numeric_value(),
                Some(value)
            );
            let current = labels(&current);
            assert!(current.iter().all(|label| !label.contains("ui-")));
            if index == 0 {
                assert_ne!(current, english);
            } else {
                assert_eq!(current, english);
            }
        }
        for _ in 0..2 {
            assert!(session.accessibility_action(language, Action::Click));
        }
        session.frames(1);
        assert_eq!(labels(&session.inspect_accessibility().unwrap()), english);
    }
}
