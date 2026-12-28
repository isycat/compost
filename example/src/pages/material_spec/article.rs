use std::collections::BTreeMap;

use compost_components::{
    alignment::{Alignment, CrossAxisAlignment},
    boxed::boxed,
    column::column,
    md3::{
        icon::icon,
        icon_button::icon_button,
        material_icons::filled,
        modifier::{ModifierExt as _, ShadowArgs},
        scrollable::ScrollableController,
        surface::surface,
        text::text,
        theme::MaterialTheme,
    },
    modifier::ModifierExt as _,
    row::row,
    shape_def::{RoundedCorner, Shape},
    spacer::spacer,
};
use compost_foundation::modifier::{
    ClickableArgs, InteractionState, ModifierExt as _, Padding, SemanticsArgs,
};
use compost_ui::{
    Callback, Color, Dp, LayoutCoordinates, Modifier, Px, PxPosition, RenderSlot, State,
    accesskit::Role, compost, focus, launch, modifier::FocusModifierExt as _, remember,
    use_context, with_frame_time,
};

use crate::res::I18N;

use super::{
    BACKGROUND, INK,
    article_navigation::{
        ARTICLE_TAB_TITLES, ArticleNavigationState, article_tab_focus_visible,
        article_tab_modifier, article_tablist_modifier, focus_article_tab, focused_article_tab,
        sync_article_navigation,
    },
    article_tab_visual, gap, heading, srgb, type_style,
};

#[path = "article_lazy.rs"]
mod lazy_sections;

#[derive(Clone, PartialEq)]
pub(super) struct ArticleDestination {
    pub title: &'static str,
    pub on_open: Callback,
}

#[derive(Clone, PartialEq)]
pub(super) struct ArticleRoute {
    pub initial_page: &'static str,
    pub previous: Option<ArticleDestination>,
    pub next: Option<ArticleDestination>,
}

#[derive(Clone, PartialEq)]
pub(super) struct SpecSection {
    pub title: &'static str,
    pub content: RenderSlot,
}

#[derive(Clone, PartialEq)]
pub(super) struct ArticlePage {
    pub title: &'static str,
    pub intro: Option<RenderSlot>,
    pub sections: Vec<SpecSection>,
}

#[derive(Clone, PartialEq)]
struct ArticleData {
    title: String,
    description: String,
    hero: Option<RenderSlot>,
    intro: Option<RenderSlot>,
    sections: Vec<SpecSection>,
    compact_content_inset: Option<Dp>,
    page: &'static str,
    section_heading_level: u8,
}

#[compost]
pub(super) fn article(
    #[prop(into)] title: String,
    #[prop(into)] description: String,
    sections: Vec<SpecSection>,
    hero: Option<RenderSlot>,
    intro: Option<RenderSlot>,
    compact_content_inset: Option<Dp>,
    pages: Option<Vec<ArticlePage>>,
    page_heading_levels: Option<BTreeMap<&'static str, u8>>,
    route: Option<ArticleRoute>,
) {
    let initial_page = route
        .as_ref()
        .map_or("ui-specs", |route| route.initial_page);
    let initial_page = if initial_page == "ui-specs"
        || pages
            .as_ref()
            .is_some_and(|pages| pages.iter().any(|page| page.title == initial_page))
    {
        initial_page
    } else {
        "ui-specs"
    };
    let selected = remember(|| initial_page);
    let chapter = remember(|| initial_page);
    let chapter_motion = remember(|| (1.0_f32, Dp::ZERO));
    let target = selected.get();
    launch(target, async move {
        let from = chapter.get();
        if from == target {
            chapter_motion.set_if_changed((1.0, Dp::ZERO));
            return;
        }
        let index = |page| ARTICLE_TAB_TITLES.iter().position(|title| *title == page);
        let direction = if index(target) > index(from) {
            1.0
        } else {
            -1.0
        };
        let (start_alpha, start_offset) = chapter_motion.get();
        let mut started = None;
        loop {
            let finished = with_frame_time(|now| {
                let elapsed = now.saturating_duration_since(*started.get_or_insert(now));
                let progress = (elapsed.as_secs_f32() / 0.1).min(1.0);
                let eased = article_tab_visual::emphasized_decelerate(progress);
                let end_offset = -10.0 * direction;
                chapter_motion.set_if_changed((
                    start_alpha * (1.0 - eased),
                    Dp(start_offset.0 + (end_offset - start_offset.0) * f64::from(eased)),
                ));
                progress >= 1.0
            })
            .await;
            if finished {
                break;
            }
        }
        chapter.set(target);
        chapter_motion.set((0.0, Dp(10.0 * direction)));
        article_tab_visual::fade_in(|progress| {
            chapter_motion
                .set_if_changed((progress, Dp(10.0 * direction * f64::from(1.0 - progress))));
        })
        .await;
    });
    let chapter = chapter.get();
    let alternate = pages
        .as_ref()
        .and_then(|pages| pages.iter().find(|page| page.title == chapter));
    let (sections, intro, hero) = if let Some(page) = alternate {
        (page.sections.clone(), page.intro, None)
    } else {
        (sections, intro, hero)
    };
    let current = ArticleData {
        title,
        description,
        sections,
        hero,
        intro,
        compact_content_inset,
        page: chapter,
        section_heading_level: page_heading_levels
            .as_ref()
            .and_then(|levels| levels.get(chapter))
            .copied()
            .unwrap_or(2),
    };
    let data = remember(|| current.clone());
    let scroll = remember(ScrollableController::new);
    let width = remember(|| Dp(900.0));
    if data.with(|data| data != &current) {
        if data.with(|data| data.title != current.title) {
            scroll.with_mut(|scroll| scroll.set_scroll_position(PxPosition::ZERO));
        }
        data.set(current);
    }
    let entrance = remember(|| 0.0_f32);
    launch(
        (),
        article_tab_visual::fade_in(move |progress| {
            entrance.set_if_changed(progress);
        }),
    );
    let theme = use_context::<MaterialTheme>().expect("MaterialTheme must be provided");
    let background = theme.with(|theme| {
        if theme.color_scheme.is_dark {
            theme.color_scheme.surface
        } else {
            BACKGROUND
        }
    });
    surface()
        .style(background.into())
        .modifier(Modifier::new().fill_max_size())
        .child(move || {
            let opacity = entrance.get();
            let pages = pages.clone();
            let route = route.clone();
            boxed()
                .modifier(
                    Modifier::new()
                        .fill_max_size()
                        .alpha(opacity)
                        .offset(Dp::ZERO, Dp(10.0 * f64::from(1.0 - opacity))),
                )
                .children(move || {
                    lazy_sections::viewport(data, selected, scroll, width, chapter_motion)
                        .pages_optional(pages.clone())
                        .route_optional(route.clone());
                });
        });
}

#[compost]
fn article_section(index: usize, data: State<ArticleData>, inset: Dp) {
    let section = data.with(|data| data.sections[index].clone());
    column()
        .modifier(Modifier::new().fill_max_width().padding(Padding::new(
            inset,
            Dp(80.0),
            inset,
            Dp(32.0),
        )))
        .children(move || {
            boxed()
                .modifier(Modifier::new().padding_symmetric(Dp(1.0), Dp::ZERO))
                .children(move || {
                    heading(section.title.to_owned())
                        .compact(inset.0 <= 24.0)
                        .level(data.with(|page| page.section_heading_level));
                });
            gap(Dp(80.0));
            section.content.render();
            let page = data.get();
            let live_section = page
                .sections
                .iter()
                .position(|section| {
                    matches!(section.title, "ui-configurations" | "ui-configuration")
                })
                .or_else(|| {
                    page.sections
                        .iter()
                        .position(|section| section.title == "ui-states")
                })
                .unwrap_or(0);
            if index == live_section
                && let Some(hero) = page.hero
            {
                gap(Dp(32.0));
                hero.render();
            }
        });
}

#[derive(Clone, PartialEq)]
enum FooterAction {
    Page(&'static str),
    Component(Callback),
}

#[derive(Clone, PartialEq)]
struct FooterLink {
    title: String,
    action: FooterAction,
}

#[derive(Clone, PartialEq)]
struct FooterData {
    previous: Option<FooterLink>,
    next: Option<FooterLink>,
}

fn footer_links(
    title: &str,
    selected: &str,
    pages: &[ArticlePage],
    route: Option<&ArticleRoute>,
) -> FooterData {
    let available = ARTICLE_TAB_TITLES
        .into_iter()
        .filter(|label| *label == "ui-specs" || pages.iter().any(|page| page.title == *label))
        .collect::<Vec<_>>();
    let index = available
        .iter()
        .position(|label| *label == selected)
        .unwrap_or(0);
    let local = move |page: &'static str| FooterLink {
        title: I18N.format(
            "ui-value-value-format-1",
            [
                ("v0", I18N.text(title).into()),
                ("v1", I18N.text(page).into()),
            ],
        ),
        action: FooterAction::Page(page),
    };
    let external = move |destination: &ArticleDestination| FooterLink {
        title: I18N.format(
            "ui-value-overview",
            [("v0", I18N.text(destination.title).into())],
        ),
        action: FooterAction::Component(destination.on_open),
    };
    FooterData {
        previous: index
            .checked_sub(1)
            .map(|index| local(available[index]))
            .or_else(|| {
                route
                    .and_then(|route| route.previous.as_ref())
                    .map(external)
            }),
        next: available
            .get(index + 1)
            .copied()
            .map(local)
            .or_else(|| route.and_then(|route| route.next.as_ref()).map(external)),
    }
}

#[compost]
fn article_footer(
    title: String,
    selected: State<&'static str>,
    scroll: State<ScrollableController>,
    pages: Option<Vec<ArticlePage>>,
    route: Option<ArticleRoute>,
) {
    let next = footer_links(
        &title,
        selected.get(),
        pages.as_deref().unwrap_or_default(),
        route.as_ref(),
    );
    let data = remember(|| next.clone());
    if data.with(|data| data != &next) {
        data.set(next);
    }
    row()
        .modifier(
            Modifier::new()
                .fill_max_width()
                .padding_symmetric(Dp(8.0), Dp::ZERO)
                .semantics(SemanticsArgs {
                    role: Some(Role::Group),
                    label: Some(I18N.text("ui-previous-and-up-next-articles")),
                    merge_descendants: true,
                    ..Default::default()
                }),
        )
        .children(move || {
            if data.with(|data| data.previous.is_some()) {
                article_footer_link(true, data, selected, scroll);
            } else {
                spacer().modifier(Modifier::new().weight(1.0));
            }
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            if data.with(|data| data.next.is_some()) {
                article_footer_link(false, data, selected, scroll);
            } else {
                spacer().modifier(Modifier::new().weight(1.0));
            }
        });
}

#[compost]
fn article_footer_link(
    previous: bool,
    data: State<FooterData>,
    selected: State<&'static str>,
    scroll: State<ScrollableController>,
) {
    let link = data
        .with(|data| {
            if previous {
                data.previous.clone()
            } else {
                data.next.clone()
            }
        })
        .expect("article footer destination");
    let label = if previous {
        "ui-previous"
    } else {
        "ui-up-next"
    };
    let scheme = use_context::<MaterialTheme>().unwrap().get().color_scheme;
    let (panel, ink) = if scheme.is_dark {
        if previous {
            (scheme.secondary_container, scheme.on_secondary_container)
        } else {
            (scheme.surface_container_low, scheme.on_surface)
        }
    } else {
        (srgb(248, 241, 246), INK)
    };
    let corner = RoundedCorner::manual(Dp(24.0), 2.0);
    boxed()
        .modifier(
            Modifier::new()
                .weight(1.0)
                .background_with_shape(
                    panel,
                    Shape::RoundedRectangle {
                        top_left: corner,
                        top_right: corner,
                        bottom_left: corner,
                        bottom_right: corner,
                    },
                )
                .clickable(ClickableArgs {
                    role: Some(Role::Link),
                    label: Some(I18N.format(
                        "ui-value-value-format-2",
                        [
                            ("v0", I18N.text(label).into()),
                            ("v1", I18N.text(&link.title).into()),
                        ],
                    )),
                    on_click: Callback::new(move || {
                        let link = data.with(|data| {
                            if previous {
                                data.previous.clone()
                            } else {
                                data.next.clone()
                            }
                        });
                        if let Some(link) = link {
                            focus::clear_focus(false);
                            focus::defer_keyboard_until_layout();
                            match link.action {
                                FooterAction::Page(page) => {
                                    selected.set(page);
                                    scroll.with_mut(|scroll| {
                                        scroll.set_scroll_position(PxPosition::ZERO)
                                    });
                                }
                                FooterAction::Component(on_open) => on_open.call(),
                            }
                        }
                    }),
                    ..Default::default()
                })
                .padding_all(Dp(24.0)),
        )
        .children(move || {
            let title = link.title.clone();
            column().children(move || {
                row()
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .children(move || {
                        if previous {
                            icon()
                                .painter(filled::ARROW_RIGHT_ALT_SVG)
                                .rotation(180.0)
                                .size(Dp(24.0))
                                .tint(ink);
                        }
                        text(I18N.text(label))
                            .style(type_style(16.0, 24.0))
                            .color(ink);
                        if !previous {
                            icon()
                                .painter(filled::ARROW_RIGHT_ALT_SVG)
                                .size(Dp(24.0))
                                .tint(ink);
                        }
                    });
                gap(Dp(8.0));
                text(I18N.text(&(title)))
                    .style(type_style(24.0, 32.0))
                    .color(ink);
            });
        });
}

fn article_header_width(viewport: Dp) -> Dp {
    Dp(viewport.0.min(1760.0))
}

#[compost]
fn article_tabs(
    selected: State<&'static str>,
    pages: Option<Vec<ArticlePage>>,
    pinned: Option<State<bool>>,
    scroll: Option<State<ScrollableController>>,
) {
    let width = remember(|| Dp(900.0));
    let pinned = if let Some(pinned) = pinned {
        pinned
    } else {
        remember(|| false)
    };
    let scheme = use_context::<MaterialTheme>().unwrap().get().color_scheme;
    let background = if scheme.is_dark {
        scheme.surface
    } else {
        BACKGROUND
    };
    boxed()
        .alignment(Alignment::TopCenter)
        .modifier(
            Modifier::new()
                .fill_max_width()
                .height(Dp(88.0))
                .on_layout_coordinates(move |coordinates: LayoutCoordinates| {
                    let next = Dp::from(coordinates.local_size.width);
                    if width.get() != next {
                        width.set(next);
                    }
                }),
        )
        .children(move || {
            let corner = RoundedCorner::manual(Dp(40.0), 2.0);
            spacer().modifier(
                Modifier::new()
                    .fill_max_width()
                    .height(Dp(if pinned.get() { 72.0 } else { 88.0 }))
                    .background_with_shape(
                        background,
                        Shape::RoundedRectangle {
                            top_left: RoundedCorner::manual(Dp::ZERO, 2.0),
                            top_right: RoundedCorner::manual(Dp::ZERO, 2.0),
                            bottom_left: corner,
                            bottom_right: corner,
                        },
                    ),
            );
            article_tab_row(selected, width, pinned)
                .pages_optional(pages.clone())
                .scroll_optional(scroll);
        });
}

#[compost]
fn article_tab_row(
    selected: State<&'static str>,
    width: State<Dp>,
    pinned: State<bool>,
    pages: Option<Vec<ArticlePage>>,
    scroll: Option<State<ScrollableController>>,
) {
    let horizontal = remember(ScrollableController::new);
    let contents = remember(|| [Dp(160.0); 4]);
    let density = compost_ui::dp::scale_factor();
    let content_density = remember(|| density);
    if content_density.get() != density {
        content_density.set(density);
        contents.set([Dp(160.0); 4]);
    }
    let available = ARTICLE_TAB_TITLES.map(|label| {
        label == "ui-specs"
            || pages
                .as_ref()
                .is_some_and(|pages| pages.iter().any(|page| page.title == label))
    });
    let navigation = remember(ArticleNavigationState::default);
    sync_article_navigation(navigation, available, selected.get());
    let targets = ARTICLE_TAB_TITLES.map(|title| if selected.get() == title { 1.0 } else { 0.0 });
    let motions = remember(|| targets.map(article_tab_visual::SelectionMotion::new));
    launch(targets, async move {
        let settled = motions.with(|motions| {
            motions
                .iter()
                .zip(targets)
                .all(|(motion, target)| motion.target() == target && !motion.is_running())
        });
        if settled {
            return;
        }
        let mut retarget = true;
        loop {
            let running = with_frame_time(|now| {
                motions.with_mut(|motions| {
                    for (motion, target) in motions.iter_mut().zip(targets) {
                        if retarget {
                            motion.retarget(target, now);
                        }
                        motion.advance(now);
                    }
                    motions.iter().any(|motion| motion.is_running())
                })
            })
            .await;
            retarget = false;
            if !running {
                break;
            }
        }
    });
    let progress = motions.with(|motions| motions.map(|motion| motion.value()));
    let full_width = article_tab_width(width.get(), pinned.get());
    let minimums = article_tab_minimums(contents);
    let minimum: i32 = minimums
        .iter()
        .enumerate()
        .filter(|(index, _)| available[*index])
        .map(|(_, width)| width.0)
        .sum();
    let overflow = minimum > full_width.0;
    let previous = overflow && adjacent_article_tab(selected.get(), available, true).is_some();
    let next = overflow && adjacent_article_tab(selected.get(), available, false).is_some();
    let control_width = Dp(48.0).to_px().0 + Dp(8.0).to_px().0;
    let viewport_width =
        Px((full_width.0 - control_width * (i32::from(previous) + i32::from(next))).max(0));
    row()
        .modifier(
            Modifier::new()
                .width(Dp::from(full_width))
                .offset(Dp::ZERO, Dp(9.0)),
        )
        .children(move || {
            if previous {
                article_navigation_arrow(
                    selected, horizontal, width, pinned, contents, navigation, true,
                );
                spacer().modifier(Modifier::new().width(Dp(8.0)));
            }
            boxed()
                .modifier(
                    Modifier::new()
                        .width(Dp::from(viewport_width))
                        .height(article_tab_height(pinned.get())),
                )
                .children(move || {
                    let scheme = use_context::<MaterialTheme>().unwrap().get().color_scheme;
                    spacer().modifier(
                        Modifier::new()
                            .fill_max_size()
                            .shadow(
                                &scheme,
                                &ShadowArgs {
                                    elevation: if pinned.get() { Dp(1.0) } else { Dp::ZERO },
                                    shape: Shape::CAPSULE,
                                    ..Default::default()
                                },
                            )
                            .background_with_shape(
                                if scheme.is_dark {
                                    scheme.surface_container_low
                                } else {
                                    srgb(248, 241, 246)
                                },
                                Shape::CAPSULE,
                            ),
                    );
                    article_tab_strip(
                        selected,
                        horizontal,
                        pinned,
                        contents,
                        navigation,
                        available,
                        progress,
                        viewport_width,
                    )
                    .scroll_optional(scroll);
                });
            if next {
                spacer().modifier(Modifier::new().width(Dp(8.0)));
                article_navigation_arrow(
                    selected, horizontal, width, pinned, contents, navigation, false,
                );
            }
        });
}

fn article_tab_height(pinned: bool) -> Dp {
    Dp(if pinned { 63.0 } else { 79.0 })
}

fn article_tab_width(width: Dp, pinned: bool) -> Px {
    let available = (article_header_width(width).0 - 16.0).max(0.0);
    Dp(if pinned {
        available.min(1024.0)
    } else {
        available
    })
    .to_px()
}

fn article_tab_minimums(contents: State<[Dp; 4]>) -> [Px; 4] {
    let side_padding = Dp(24.0).to_px();
    contents.with(|contents| contents.map(|width| Px(width.to_px().0 + 2 * side_padding.0)))
}

fn article_tab_sizes(minimums: [Px; 4], available: [bool; 4], viewport: Px) -> [Px; 4] {
    let minimum: i32 = minimums
        .iter()
        .enumerate()
        .filter(|(index, _)| available[*index])
        .map(|(_, width)| width.0)
        .sum();
    let mut remaining = available.iter().filter(|value| **value).count() as i32;
    let mut extra = (viewport.0 - minimum).max(0);
    std::array::from_fn(|index| {
        if !available[index] {
            return Px::ZERO;
        }
        let share = extra / remaining;
        extra -= share;
        remaining -= 1;
        Px(minimums[index].0 + share)
    })
}

fn reveal_article_tab(
    horizontal: State<ScrollableController>,
    sizes: [Px; 4],
    target: usize,
    viewport: Px,
    reset: bool,
) {
    let start: i32 = sizes.iter().take(target).map(|width| width.0).sum();
    let end = start + sizes[target].0;
    let position = horizontal.with(|scroll| scroll.child_position());
    let offset = if reset { 0.0 } else { position.x };
    let offset = if start as f32 + offset < 0.0 {
        -(start as f32)
    } else if end as f32 + offset > viewport.0 as f32 {
        (viewport.0 - end) as f32
    } else {
        offset
    };
    let next = PxPosition::from_f32_xy(offset, position.y);
    if next != position {
        horizontal.with_mut(|scroll| scroll.set_scroll_position(next));
    }
}

#[derive(Clone, Copy, PartialEq)]
struct ArticleTabReveal {
    selected: &'static str,
    minimums: [Px; 4],
    available: [bool; 4],
    viewport: Px,
}

fn adjacent_article_tab(selected: &str, available: [bool; 4], previous: bool) -> Option<usize> {
    let current = ARTICLE_TAB_TITLES
        .iter()
        .position(|title| *title == selected)?;
    if previous {
        (0..current).rev().find(|index| available[*index])
    } else {
        (current + 1..4).find(|index| available[*index])
    }
}

#[compost]
fn article_navigation_arrow(
    selected: State<&'static str>,
    horizontal: State<ScrollableController>,
    width: State<Dp>,
    pinned: State<bool>,
    contents: State<[Dp; 4]>,
    navigation: State<ArticleNavigationState>,
    previous: bool,
) {
    let scheme = use_context::<MaterialTheme>().unwrap().get().color_scheme;
    icon_button()
        .standard()
        .modifier(Modifier::new().size(Dp(48.0), article_tab_height(pinned.get())))
        .shape(Shape::CAPSULE)
        .color(if scheme.is_dark {
            scheme.surface_container_low
        } else {
            srgb(248, 241, 246)
        })
        .content_color(if scheme.is_dark {
            scheme.on_surface_variant
        } else {
            srgb(77, 66, 86)
        })
        .icon(if previous {
            filled::ARROW_BACK_SVG
        } else {
            filled::ARROW_FORWARD_SVG
        })
        .accessibility_label(I18N.text(if previous {
            "ui-go-to-previous-tab"
        } else {
            "ui-go-to-next-tab"
        }))
        .on_click(move || {
            let available = navigation.with(|navigation| navigation.available);
            let Some(target) = adjacent_article_tab(selected.get(), available, previous) else {
                return;
            };
            let minimums = article_tab_minimums(contents);
            let first = available.iter().position(|value| *value).unwrap();
            let last = available.iter().rposition(|value| *value).unwrap();
            let controls = i32::from(target > first) + i32::from(target < last);
            let viewport = article_tab_width(width.get(), pinned.get()).0
                - controls * (Dp(48.0).to_px().0 + Dp(8.0).to_px().0);
            let sizes = article_tab_sizes(minimums, available, Px(viewport));
            reveal_article_tab(horizontal, sizes, target, Px(viewport), false);
            selected.set(ARTICLE_TAB_TITLES[target]);
            if (previous && target == first) || (!previous && target == last) {
                focus_article_tab(navigation, target);
            } else {
                focus::defer_keyboard_until_layout();
            }
        });
}

#[compost]
fn article_tab_strip(
    selected: State<&'static str>,
    horizontal: State<ScrollableController>,
    pinned: State<bool>,
    contents: State<[Dp; 4]>,
    navigation: State<ArticleNavigationState>,
    available: [bool; 4],
    progress: [f32; 4],
    viewport_width: Px,
    scroll: Option<State<ScrollableController>>,
) {
    let minimums = article_tab_minimums(contents);
    let reveal = ArticleTabReveal {
        selected: selected.get(),
        minimums,
        available,
        viewport: viewport_width,
    };
    let last_reveal = remember(|| None::<ArticleTabReveal>);
    let previous_reveal = last_reveal.get();
    if previous_reveal != Some(reveal) {
        last_reveal.set(Some(reveal));
        let selected_index = ARTICLE_TAB_TITLES
            .iter()
            .position(|title| *title == selected.get())
            .unwrap_or(1);
        let target = if previous_reveal.is_none_or(|previous| previous.selected != reveal.selected)
        {
            selected_index
        } else {
            focused_article_tab(navigation).unwrap_or(selected_index)
        };
        let sizes = article_tab_sizes(minimums, available, viewport_width);
        reveal_article_tab(
            horizontal,
            sizes,
            target,
            viewport_width,
            previous_reveal.is_some_and(|previous| previous.minimums != minimums),
        );
    }
    row()
        .modifier(
            article_tablist_modifier(Modifier::new(), navigation)
                .width(Dp::from(viewport_width))
                .clip_shape(Shape::CAPSULE)
                .horizontal_scroll(horizontal)
                .semantics(SemanticsArgs {
                    role: Some(Role::TabList),
                    label: Some(I18N.text("ui-article-sections")),
                    merge_descendants: true,
                    ..Default::default()
                }),
        )
        .children(move || {
            let sizes =
                article_tab_sizes(article_tab_minimums(contents), available, viewport_width);
            let scheme = use_context::<MaterialTheme>().unwrap().get().color_scheme;
            for (index, label) in ARTICLE_TAB_TITLES.into_iter().enumerate() {
                if !available[index] {
                    continue;
                }
                let active = selected.get() == label;
                let interaction = remember(InteractionState::default);
                let (hovered, pressed) =
                    interaction.with(|value| (value.is_hovered(), value.is_pressed()));
                let focus_visible = article_tab_focus_visible(navigation, index);
                let foreground = if scheme.is_dark {
                    if active {
                        scheme.on_secondary_container
                    } else {
                        scheme.on_surface_variant
                    }
                } else {
                    article_tab_visual::foreground(active, hovered, pressed)
                };
                let opacity = if pressed {
                    0.12
                } else if hovered {
                    0.08
                } else {
                    0.0
                };
                let background = if scheme.is_dark {
                    Color::new(foreground.r, foreground.g, foreground.b, opacity)
                } else {
                    article_tab_visual::background(false, hovered, pressed)
                };
                let selection = if scheme.is_dark {
                    let color = scheme.secondary_container;
                    Color::new(color.r, color.g, color.b, progress[index])
                } else {
                    article_tab_visual::pill_color(progress[index], hovered, pressed)
                };
                boxed()
                    .alignment(Alignment::Center)
                    .modifier(article_tab_visual::focus_modifier(
                        article_tab_modifier(
                            Modifier::new()
                                .width(Dp::from(sizes[index]))
                                .height(article_tab_height(pinned.get()))
                                .background_with_shape(background, Shape::CAPSULE)
                                .background_with_scaled_shape(
                                    selection,
                                    Shape::CAPSULE,
                                    [0.32 + 0.68 * progress[index], 1.0],
                                ),
                            navigation,
                            index,
                            Callback::new(move || {
                                super::article_navigation::focus_article_tab(navigation, index);
                                if selected.get() == label
                                    && let Some(scroll) = scroll
                                {
                                    scroll.with_mut(|scroll| {
                                        scroll.set_scroll_position(PxPosition::ZERO)
                                    });
                                }
                                selected.set(label);
                                focus::defer_keyboard_until_layout();
                            }),
                            Some(interaction),
                        ),
                        focus_visible,
                        hovered,
                    ))
                    .children(move || {
                        row()
                            .modifier({
                                let modifier = Modifier::new().on_layout_coordinates(
                                    move |coordinates: LayoutCoordinates| {
                                        let next = Dp::from(coordinates.local_size.width);
                                        if contents.with(|contents| contents[index]) != next {
                                            contents.with_mut(|contents| contents[index] = next);
                                        }
                                    },
                                );
                                modifier.semantics(SemanticsArgs {
                                    test_tag: Some(format!("article-tab-content-{index}")),
                                    merge_descendants: true,
                                    ..Default::default()
                                })
                            })
                            .cross_axis_alignment(CrossAxisAlignment::Center)
                            .children(move || {
                                icon()
                                    .painter(article_tab_visual::asset(index, active))
                                    .size(Dp(24.0))
                                    .tint(foreground);
                                spacer().modifier(Modifier::new().width(Dp(8.0)));
                                text(I18N.text(label))
                                    .style(compost_components::md3::theme::TextStyle {
                                        font_family: Some(article_tab_visual::font_family(
                                            active, hovered, pressed,
                                        )),
                                        font_weight: 500,
                                        ..type_style(16.0, 24.0)
                                    })
                                    .color(foreground);
                            });
                    });
            }
        });
}

#[cfg(all(test, not(target_family = "wasm")))]
#[path = "article_tabs_tests.rs"]
mod visual_tests;
