use std::{
    cell::RefCell,
    future::{Future, poll_fn},
    pin::pin,
    rc::Rc,
    task::{Poll, Waker},
    time::Duration,
};

use compost_components::{
    alignment::{Alignment, CrossAxisAlignment},
    boxed::boxed,
    column::column,
    md3::{
        button::button, modifier::ModifierExt as _, progress::circular_progress_indicator,
        scrollable::ScrollableController, text::text,
    },
    modifier::ModifierExt as _,
};
use compost_compose_lib::BrowserPage;
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    CallbackWith, CursorEventContent, DownRequirement, Dp, Modifier, PointerEventPass, compost,
    remember, time::delay,
};

use super::MaterialTheme;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct HeroFacet {
    pub(super) id: usize,
    pub(super) name: Option<&'static str>,
    pub(super) display_name: Option<&'static str>,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct HeroFacets(pub(super) &'static [(&'static str, &'static [HeroFacet])]);

#[derive(Clone, PartialEq)]
pub(super) enum DotaBrowserPresentation {
    Initializing,
    RestartRequired(Option<String>),
    Failed(Option<String>),
    Loading,
    Ready,
}

#[compost]
pub(super) fn halp_browser(
    #[prop(into)] url: String,
    modifier: Option<Modifier>,
    presentation: Option<DotaBrowserPresentation>,
    on_url_changed: Option<CallbackWith<String>>,
    current_hero: Option<&'static str>,
    selected_position: Option<usize>,
    suggested_facet: Option<usize>,
    game_facet: Option<usize>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let frame = modifier
        .unwrap_or_else(|| {
            Modifier::new().background(material.with(|theme| theme.color_scheme.background))
        })
        .fill_max_size();
    let url = url.trim().to_owned();
    match presentation.unwrap_or(DotaBrowserPresentation::Ready) {
        DotaBrowserPresentation::Initializing => {
            boxed()
                .modifier(frame)
                .alignment(Alignment::Center)
                .children(|| {
                    text("...");
                });
        }
        DotaBrowserPresentation::RestartRequired(details) => {
            dota_browser_error("Browser requires restart.", url)
                .details_optional(details)
                .modifier(frame);
        }
        DotaBrowserPresentation::Failed(details) => {
            dota_browser_error("Browser failed to initialize.", url)
                .details_optional(details)
                .modifier(frame);
        }
        DotaBrowserPresentation::Loading => {
            compost_ui::launch(url.clone(), {
                let url = url.clone();
                async move {
                    if let Some(callback) = on_url_changed {
                        callback.call(url);
                    }
                }
            });
            dota_browser_loading(url).modifier(frame);
        }
        DotaBrowserPresentation::Ready => {
            if compost_compose_lib::platform_browser_available() {
                let visible = remember(|| false);
                let last_scroll_reset_url = remember(|| None::<String>);
                compost_ui::key(url.clone(), || {
                    dota_browser_document(url, visible, last_scroll_reset_url)
                        .modifier(frame)
                        .on_url_changed_optional(on_url_changed)
                        .current_hero_optional(current_hero)
                        .selected_position_optional(selected_position)
                        .suggested_facet_optional(suggested_facet)
                        .game_facet_optional(game_facet);
                });
            } else {
                dota_browser_error("Browser failed to initialize.", url).modifier(frame);
            }
        }
    }
}

#[compost]
fn dota_browser_loading(url: String, modifier: Option<Modifier>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let typography = material.with(|theme| theme.typography.clone());
    column()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_size()
                .pointer_input_once(|mut input| async move {
                    while let Some(down) = input
                        .await_first_down(PointerEventPass::Main, None, DownRequirement::Any)
                        .await
                    {
                        let mut pressed = std::collections::HashSet::from([down.change.pointer_id]);
                        while !pressed.is_empty() {
                            let event = input.await_pointer_event(PointerEventPass::Main).await;
                            if event.is_cancelled() {
                                return;
                            }
                            for mut change in event.changes {
                                if change.content.is_navigation_button() {
                                    continue;
                                }
                                match change.content {
                                    CursorEventContent::Pressed(_) => {
                                        pressed.insert(change.pointer_id);
                                    }
                                    CursorEventContent::Released(_)
                                    | CursorEventContent::Cancelled(_) => {
                                        pressed.remove(&change.pointer_id);
                                    }
                                    _ => {}
                                }
                                change.consume();
                            }
                        }
                    }
                })
                .padding_all(Dp(16.0)),
        )
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text("Loading...").style(typography.title_medium);
            text(url.clone()).style(typography.body_small);
            circular_progress_indicator()
                .diameter(Dp(16.0))
                .stroke_width(Dp(2.0));
        });
}

#[compost]
fn dota_browser_document(
    url: String,
    visible: compost_ui::State<bool>,
    last_scroll_reset_url: compost_ui::State<Option<String>>,
    modifier: Option<Modifier>,
    on_url_changed: Option<CallbackWith<String>>,
    current_hero: Option<&'static str>,
    selected_position: Option<usize>,
    suggested_facet: Option<usize>,
    game_facet: Option<usize>,
) {
    use compost_compose_lib::platform_browser;

    let facets = compost_ui::use_context::<HeroFacets>()
        .and_then(|facets| {
            facets.with(|facets| {
                facets
                    .0
                    .iter()
                    .find(|(hero, _)| Some(*hero) == current_hero)
                    .map(|(_, facets)| *facets)
            })
        })
        .unwrap_or_default();
    let document_start = remember(|| None::<(BrowserPage, u64)>);
    let awaiting_initial_document = remember(|| true);
    let document = remember(|| None::<(BrowserPage, u64)>);
    let document_generation = remember(|| 0_u64);
    let current_url = remember(|| url.clone());
    let startup_error = remember(|| None::<String>);
    let ready = remember(|| false);
    let focus_after_load = remember(|| !visible.get()).get();
    if let Some(error) = startup_error.get() {
        dota_browser_error("Browser failed to initialize.", url)
            .details(error)
            .modifier_optional(modifier);
        return;
    }
    let loaded = document.get();
    let reported_url = current_url.get();
    let ready_for_navigation = ready.get();
    if ready_for_navigation {
        compost_ui::launch(reported_url.clone(), {
            let on_url_changed = on_url_changed.clone();
            let reported_url = reported_url.clone();
            async move {
                if let Some(callback) = on_url_changed {
                    callback.call(reported_url);
                }
            }
        });
    }
    if let Some((page, generation)) = document_start.get() {
        let target = url.clone();
        compost_ui::launch(generation, async move {
            run_injections(&page, &target, InjectionPass::Requested).await;
        });
    }
    if let Some((page, generation)) = loaded {
        let reported_url = page.url().unwrap_or_else(|| reported_url.clone());
        compost_ui::launch((generation, reported_url.clone()), {
            let page = page.clone();
            let reported_url = reported_url.clone();
            async move {
                if last_scroll_reset_url.with(|last| last.as_deref() != Some(reported_url.as_str()))
                {
                    last_scroll_reset_url.set(Some(reported_url.clone()));
                    reset_scroll(&page).await;
                }
            }
        });
        compost_ui::launch((generation, reported_url.clone()), {
            let page = page.clone();
            let reported_url = reported_url.clone();
            async move {
                run_injections(&page, &reported_url, InjectionPass::Loaded).await;
            }
        });
        compost_ui::launch(
            (
                generation,
                reported_url.clone(),
                selected_position,
                current_hero,
            ),
            async move {
                if let Some(position) = selected_position.filter(|position| *position < 5) {
                    if is_protracker_hero_url(&reported_url) {
                        apply_hero_choices(&page, position, suggested_facet, game_facet, facets)
                            .await;
                    }
                }
            },
        );
    }

    let show_browser = visible.get();
    boxed()
        .modifier(modifier.unwrap_or_default().fill_max_size())
        .children(move || {
            let frame = if show_browser {
                Modifier::new().fill_max_size()
            } else {
                Modifier::new().size(Dp::ZERO, Dp::ZERO).alpha(0.0)
            };
            platform_browser(url.clone(), || {})
                .modifier(frame)
                .focus_after_first_load(focus_after_load)
                .on_runtime_ready(move || {
                    if ready.is_alive() {
                        ready.set(true);
                    }
                })
                .on_startup_failed(move |error| {
                    if startup_error.is_alive() {
                        startup_error.set(Some(error));
                    }
                })
                .on_url_changed(move |url| {
                    if current_url.is_alive() {
                        current_url.set_if_changed(url);
                    }
                })
                .on_navigation_started(move || {
                    if document.is_alive() {
                        document_start.set(None);
                        document.set(None);
                    }
                })
                .on_document_started(move |page: BrowserPage| {
                    if document_start.is_alive() && awaiting_initial_document.get() {
                        awaiting_initial_document.set(false);
                        let generation = document_generation.with_mut(|generation| {
                            *generation += 1;
                            *generation
                        });
                        document_start.set(Some((page, generation)));
                    }
                })
                .on_document_loaded(move |page: BrowserPage| {
                    if document.is_alive() {
                        let generation = document_generation.with_mut(|generation| {
                            *generation += 1;
                            *generation
                        });
                        document.set(Some((page, generation)));
                        visible.set(true);
                    }
                });
            if !ready_for_navigation {
                boxed()
                    .modifier(Modifier::new().fill_max_size())
                    .alignment(Alignment::Center)
                    .children(|| {
                        text("...");
                    });
            } else if !show_browser {
                dota_browser_loading(url.clone());
            }
        });
}

fn is_protracker_hero_url(url: &str) -> bool {
    protracker_path(url).is_some_and(|path| path.starts_with("hero/"))
}

fn protracker_path(url: &str) -> Option<&str> {
    let (scheme, address) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let (host, path) = address.split_once('/')?;
    matches!(host, "dota2protracker.com" | "www.dota2protracker.com").then_some(path)
}

#[derive(Clone, Copy)]
enum InjectionPass {
    Requested,
    Loaded,
}

impl InjectionPass {
    fn timeout(self) -> Duration {
        Duration::from_millis(match self {
            Self::Requested => 350,
            Self::Loaded => 1500,
        })
    }

    fn delay(self, attempt: u64) -> Duration {
        Duration::from_millis(match self {
            Self::Requested => 25 + attempt * 20,
            Self::Loaded => 50 + attempt * 35,
        })
    }
}

fn registered_scripts(url: &str) -> Vec<String> {
    let mut scripts = Vec::new();
    if url.starts_with("https://dota2.com/patches")
        || url.starts_with("https://www.dota2.com/patches")
    {
        scripts.push(inject_css_script(
            "dota2-patches-scrollbar-scrollbar",
            include_str!("../assets/halp/dota-webview/dota2-patches-scrollbar.css"),
        ));
    }
    if protracker_path(url).is_some() {
        scripts.push(inject_css_script(
            "dota2protracker-hero-hero",
            include_str!("../assets/halp/dota-webview/dota2protracker-hero.css"),
        ));
        scripts.push(run_js_once_script(
            "dotahalp_js_dota2protracker-hero_facet",
            include_str!("../assets/halp/dota-webview/dota2protracker-hero-facet.js"),
        ));
    }
    scripts
}

async fn run_injections(page: &BrowserPage, url: &str, pass: InjectionPass) {
    let scripts = registered_scripts(url);
    if scripts.is_empty() {
        return;
    }
    for attempt in 0..10 {
        if !page.can_evaluate_script() {
            return;
        }
        let mut present = false;
        for script in &scripts {
            let result = evaluate(page, script, pass.timeout()).await;
            present |= matches!(
                normalize_script_result(result.as_deref()),
                "injected" | "ran" | "already"
            );
        }
        if present {
            return;
        }
        delay(pass.delay(attempt)).await;
    }
}

async fn evaluate(page: &BrowserPage, script: &str, timeout: Duration) -> Option<String> {
    let result = Rc::new(RefCell::new((None, None::<Waker>)));
    let pending = Rc::downgrade(&result);
    if !page.evaluate_script_with_result(script, move |value| {
        if let Some(result) = pending.upgrade() {
            let wake = {
                let mut pending = result.borrow_mut();
                pending.0 = Some(value);
                pending.1.take()
            };
            if let Some(wake) = wake {
                wake.wake();
            }
        }
    }) {
        return None;
    }
    let mut timer = pin!(delay(timeout));
    poll_fn(|cx| {
        let mut pending = result.borrow_mut();
        if let Some(value) = pending.0.take() {
            return Poll::Ready(value);
        }
        if !page.can_evaluate_script() || timer.as_mut().poll(cx).is_ready() {
            return Poll::Ready(None);
        }
        pending.1 = Some(cx.waker().clone());
        Poll::Pending
    })
    .await
}

fn normalize_script_result(raw: Option<&str>) -> &str {
    let raw = raw.unwrap_or_default().trim();
    match raw.as_bytes() {
        [first @ (b'"' | b'\''), .., last] if first == last => &raw[1..raw.len() - 1],
        _ => raw,
    }
}

#[cfg(test)]
mod tests {
    use super::{normalize_script_result, registered_scripts};

    #[test]
    fn browser_injection_results_accept_plain_and_wrapped_tokens() {
        assert_eq!(
            normalize_script_result(Some("  \"injected\"\n")),
            "injected"
        );
        assert_eq!(normalize_script_result(Some("'already'")), "already");
        assert_eq!(normalize_script_result(Some("ran")), "ran");
        assert_eq!(normalize_script_result(Some("'\"")), "'\"");
        assert_eq!(normalize_script_result(None), "");
    }

    #[test]
    fn bundled_browser_rules_cover_patch_and_protracker_routes() {
        assert_eq!(
            registered_scripts("https://www.dota2.com/patches/7.40").len(),
            1
        );
        assert_eq!(
            registered_scripts("https://dota2protracker.com/heroes").len(),
            2
        );
        assert_eq!(
            registered_scripts("http://www.dota2protracker.com/hero/Axe").len(),
            2
        );
        assert!(registered_scripts("https://dota2protracker.com.invalid/hero/Axe").is_empty());
    }
}

fn inject_css_script(id: &str, css: &str) -> String {
    let id = js_string(&format!("dotahalp-css-{id}"));
    let css = browser_asset_string(css);
    format!(
        r#"
        (() => {{
            try {{
                const id = {id};
                if (document.getElementById(id)) return 'already';
                const style = document.createElement('style');
                style.type = 'text/css';
                style.id = id;
                style.appendChild(document.createTextNode({css}));
                (document.head || document.documentElement).appendChild(style);
                return 'injected';
            }} catch (error) {{
                return 'error';
            }}
        }})()
        "#
    )
}

fn run_js_once_script(key: &str, script: &str) -> String {
    let key = js_string(key);
    let script = browser_asset_string(script);
    format!(
        r#"
        (() => {{
            try {{
                window.__dotahalp = window.__dotahalp || {{}};
                const injected = window.__dotahalp.injected ||= {{}};
                const key = {key};
                if (injected[key]) return 'already';
                injected[key] = true;
                (0, eval)({script});
                return 'ran';
            }} catch (error) {{
                return 'error';
            }}
        }})()
        "#
    )
}

fn browser_asset_string(asset: &str) -> String {
    // The browser receives a binary string from the Kotlin atob call.
    let bytes: String = asset.bytes().map(char::from).collect();
    js_string(&bytes)
}

async fn reset_scroll(page: &BrowserPage) {
    for attempt in 0..8 {
        delay(Duration::from_millis(if attempt == 0 { 50 } else { 75 })).await;
        if !page.can_evaluate_script() {
            return;
        }
        let _ = page.evaluate_script(
            r#"
            try {
                history.scrollRestoration = 'manual';
                window.scrollTo(0, 0);
                'ok';
            } catch (error) {
                'error';
            }
            "#,
        );
    }
}

async fn apply_hero_choices(
    page: &BrowserPage,
    position: usize,
    suggested_facet: Option<usize>,
    game_facet: Option<usize>,
    facets: &[HeroFacet],
) {
    delay(Duration::from_millis(500)).await;
    if !page.can_evaluate_script() {
        return;
    }
    let position = position + 1;
    let suggested = suggested_facet.unwrap_or(0);
    let game = game_facet.unwrap_or(0);
    let metadata = facets
        .iter()
        .map(|facet| {
            format!(
                "{{id:{},name:{},displayName:{}}}",
                facet.id,
                js_string(facet.name.unwrap_or_default()),
                js_string(facet.display_name.unwrap_or_default()),
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let apply_position =
        include_str!("../assets/halp/dota-webview/dota2protracker-hero-position.js");
    let _ = page.evaluate_script(&format!(
        r#"
        (() => {{
            window.__dotahalpPosition = {position};
            window.__dotahalpSuggestedFacet = {suggested};
            window.__dotahalpGameSelectedFacet = {game};
            window.__dotahalpFacetData = [{metadata}];
            {apply_position}
        }})();
        "#
    ));
    delay(Duration::from_millis(800)).await;
    let _ = page.evaluate_script(
        r#"
        if (window.__dotahalp?.injected) {
            delete window.__dotahalp.injected['dotahalp_js_dota2protracker-hero_facet'];
        }
        "#,
    );
}

fn js_string(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t")
    )
}

#[compost]
fn dota_browser_error(
    #[prop(into)] title: String,
    url: String,
    #[prop(into)] details: Option<String>,
    modifier: Option<Modifier>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let scroll = remember(ScrollableController::new);
    let theme = material.get();
    boxed()
        .modifier(modifier.unwrap_or_default().fill_max_size())
        .alignment(Alignment::Center)
        .children(move || {
            let title = title.clone();
            let url = url.clone();
            let details = details.clone();
            column()
                .modifier(Modifier::new().fill_max_size().vertical_scroll(scroll))
                .item_spacing(Dp(12.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    text(title.clone())
                        .style(theme.typography.title_medium)
                        .color(theme.color_scheme.error);
                    let url = url.clone();
                    button()
                        .text()
                        .on_click(move || {
                            compost_platform::window::open_external_url(&url);
                        })
                        .child(|| {
                            text("Open in external browser");
                        });
                    if let Some(details) = details
                        .as_ref()
                        .filter(|details| !details.trim().is_empty())
                    {
                        let copied = details.clone();
                        button()
                            .text()
                            .on_click(move || compost_platform::clipboard::set_text(&copied))
                            .child(|| {
                                text("Copy error details");
                            });
                        let details = details.clone();
                        compost_components::md3::selection_container::selection_container(
                            move || {
                                text(details.clone()).style(theme.typography.body_small);
                            },
                        )
                        .scroll_controller(scroll);
                    }
                });
        });
}
