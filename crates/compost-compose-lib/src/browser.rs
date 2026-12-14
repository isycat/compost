use compost_components::{
    alignment::{Alignment, CrossAxisAlignment},
    boxed::boxed,
    column::column,
    md3::{icon::icon, material_icons::filled, surface::surface, text::text, theme::MaterialTheme},
    spacer::spacer,
};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{
    Callback, CallbackWith, Dp, Modifier, RenderSlot, compost,
    platform_view::{PlatformViewFactory, platform_view},
    use_context,
};

#[cfg(target_os = "windows")]
#[path = "browser_windows.rs"]
mod browser_windows;

/// Whether the current session can host the embedded browser.
pub fn platform_browser_available() -> bool {
    #[cfg(any(target_os = "windows", target_family = "wasm"))]
    return compost_ui::PluginContext::current().is_some();
    #[cfg(not(any(target_os = "windows", target_family = "wasm")))]
    false
}

#[derive(Clone, PartialEq)]
pub enum BrowserState {
    Initializing,
    Ready,
    Failed(String),
}

/// Presents the browser provider when available and renders the application's
/// fallback content in the same bounds on other hosts.
#[compost]
pub fn platform_browser(
    #[prop(into)] url: String,
    fallback: RenderSlot,
    modifier: Option<Modifier>,
    on_document_started: Option<CallbackWith<BrowserPage>>,
    on_document_loaded: Option<CallbackWith<BrowserPage>>,
    focus_after_first_load: Option<bool>,
    on_url_changed: Option<CallbackWith<String>>,
    on_startup_failed: Option<CallbackWith<String>>,
    on_navigation_started: Option<Callback>,
    on_runtime_ready: Option<Callback>,
) {
    let frame = modifier.unwrap_or_default().fill_max_size();
    #[cfg(target_family = "wasm")]
    {
        let _ = fallback;
        let _ = (on_startup_failed, on_document_started);
        if let Some(ready) = on_runtime_ready {
            compost_ui::launch_once(async move {
                ready.call();
            });
        }
        embedded_browser(
            BrowserFrame {
                url: url.clone(),
                on_document_loaded,
                on_url_changed,
                on_navigation_started,
                focus_after_first_load: focus_after_first_load.unwrap_or(false),
            },
            BrowserState::Ready,
            url,
        )
        .modifier(frame);
    }
    #[cfg(target_os = "windows")]
    {
        if !platform_browser_available() {
            boxed().modifier(frame).children_shared(fallback);
            return;
        }
        compost_ui::key(url.clone(), move || {
            let factory = compost_ui::remember(|| {
                browser_windows::WindowsBrowserFrame::new(
                    url.clone(),
                    focus_after_first_load.unwrap_or(false),
                )
            })
            .get();
            factory.callbacks(
                on_document_started,
                on_document_loaded,
                on_url_changed,
                on_startup_failed,
                on_navigation_started,
                on_runtime_ready,
            );
            embedded_browser(factory, BrowserState::Ready, url).modifier(frame);
        });
    }
    #[cfg(not(any(target_os = "windows", target_family = "wasm")))]
    {
        let _ = (
            url,
            on_document_started,
            on_document_loaded,
            focus_after_first_load,
            on_url_changed,
            on_startup_failed,
            on_navigation_started,
            on_runtime_ready,
        );
        boxed().modifier(frame).children_shared(fallback);
    }
}

/// A loaded browser document. Page inspection is subject to the host's origin policies.
#[derive(Clone, PartialEq)]
pub struct BrowserPage {
    #[cfg(target_family = "wasm")]
    iframe: web_sys::HtmlIFrameElement,
    #[cfg(target_family = "wasm")]
    document: Option<web_sys::Document>,
    #[cfg(target_family = "wasm")]
    active: std::rc::Rc<std::cell::Cell<bool>>,
    #[cfg(target_os = "windows")]
    document: browser_windows::NativeDocument,
}

impl BrowserPage {
    /// Returns whether scripts can be submitted to this active document.
    pub fn can_evaluate_script(&self) -> bool {
        #[cfg(target_family = "wasm")]
        return self.active.get()
            && self.document.is_some()
            && self.iframe.content_document() == self.document;
        #[cfg(target_os = "windows")]
        return self.document.is_current();
        #[cfg(not(any(target_os = "windows", target_family = "wasm")))]
        false
    }

    /// Returns the document URL when the host permits reading it.
    pub fn url(&self) -> Option<String> {
        #[cfg(target_family = "wasm")]
        return self
            .can_evaluate_script()
            .then(|| self.iframe.content_window()?.location().href().ok())
            .flatten();
        #[cfg(target_os = "windows")]
        return self.document.url();
        #[cfg(not(any(target_os = "windows", target_family = "wasm")))]
        None
    }

    /// Runs a script in the loaded document if it is accessible to this origin.
    pub fn evaluate_script(&self, script: &str) -> bool {
        #[cfg(target_family = "wasm")]
        return self.evaluate_web_script(script).is_some();
        #[cfg(target_os = "windows")]
        return self.document.evaluate_script(script);
        #[cfg(not(any(target_os = "windows", target_family = "wasm")))]
        {
            let _ = script;
            false
        }
    }

    /// Runs a script and reports its primitive string result, when accessible.
    ///
    /// Returns whether the request was submitted. A document may navigate or
    /// detach before a submitted request completes.
    pub fn evaluate_script_with_result(
        &self,
        script: &str,
        completed: impl FnOnce(Option<String>) + 'static,
    ) -> bool {
        #[cfg(target_family = "wasm")]
        {
            let Some(result) = self.evaluate_web_script(script) else {
                return false;
            };
            completed(result.as_string());
            true
        }
        #[cfg(target_os = "windows")]
        return self.document.evaluate_script_with_result(script, completed);
        #[cfg(not(any(target_os = "windows", target_family = "wasm")))]
        {
            let _ = (script, completed);
            false
        }
    }

    #[cfg(target_family = "wasm")]
    fn evaluate_web_script(&self, script: &str) -> Option<wasm_bindgen::JsValue> {
        use wasm_bindgen::JsCast;

        if !self.can_evaluate_script() {
            return None;
        }
        let window = self.iframe.content_window()?;
        let evaluate: js_sys::Function = js_sys::Reflect::get(window.as_ref(), &"eval".into())
            .ok()?
            .dyn_into()
            .ok()?;
        evaluate.call1(window.as_ref(), &script.into()).ok()
    }
}

/// Hosts an application's native browser view and presents its startup or failure state.
#[compost]
pub fn embedded_browser<F: PlatformViewFactory>(
    #[prop(skip_eq)] factory: F,
    state: BrowserState,
    #[prop(into)] url: String,
    modifier: Option<Modifier>,
) {
    let modifier = modifier.unwrap_or_default().fill_max_size();
    match state {
        BrowserState::Ready => {
            platform_view(factory, modifier);
        }
        BrowserState::Initializing => {
            boxed()
                .modifier(modifier)
                .alignment(Alignment::Center)
                .children(|| {
                    text("Initializing browser…");
                });
        }
        BrowserState::Failed(details) => {
            browser_error_panel("Browser unavailable", url)
                .details(details)
                .modifier(modifier);
        }
    }
}

#[compost]
pub fn browser_error_panel(
    #[prop(into)] title: String,
    #[prop(into)] url: String,
    details: Option<String>,
    symbol: Option<RenderSlot>,
    modifier: Option<Modifier>,
) {
    let theme = use_context::<MaterialTheme>().unwrap().get();
    boxed()
        .modifier(
            modifier
                .unwrap_or_default()
                .fill_max_size()
                .padding_all(Dp(32.0)),
        )
        .alignment(Alignment::Center)
        .children(move || {
            let title = title.clone();
            let url = url.clone();
            let details = details.clone();
            let symbol = symbol.clone();
            let theme = theme.clone();
            column()
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if let Some(symbol) = &symbol {
                        symbol.render();
                    } else {
                        icon()
                            .painter(filled::ERROR_SVG)
                            .size(Dp(48.0))
                            .tint(theme.color_scheme.error);
                    }
                    spacer().modifier(Modifier::new().height(Dp(16.0)));
                    text(title.clone()).style(theme.typography.headline_small.clone());
                    spacer().modifier(Modifier::new().height(Dp(8.0)));
                    text(url.clone())
                        .style(theme.typography.body_small.clone())
                        .color(theme.color_scheme.on_surface_variant);
                    if let Some(details) = details.clone() {
                        spacer().modifier(Modifier::new().height(Dp(24.0)));
                        let mut style = theme.typography.body_small.clone();
                        style.font_family = Some("monospace");
                        style.line_height = Some(Dp(16.0));
                        surface()
                            .style(theme.color_scheme.error_container.with_alpha(0.3).into())
                            .shape(theme.shapes.medium)
                            .child(move || {
                                text(details.clone())
                                    .style(style.clone())
                                    .color(theme.color_scheme.on_error_container)
                                    .modifier(Modifier::new().padding_all(Dp(16.0)));
                            });
                    }
                });
        });
}

#[cfg(target_family = "wasm")]
#[derive(Clone, PartialEq)]
/// A browser frame hosted in the web scene.
pub struct BrowserFrame {
    url: String,
    on_document_loaded: Option<CallbackWith<BrowserPage>>,
    on_url_changed: Option<CallbackWith<String>>,
    on_navigation_started: Option<Callback>,
    focus_after_first_load: bool,
}

#[cfg(target_family = "wasm")]
impl BrowserFrame {
    pub fn new(url: String) -> Self {
        Self {
            url,
            on_document_loaded: None,
            on_url_changed: None,
            on_navigation_started: None,
            focus_after_first_load: false,
        }
    }
}

#[cfg(target_family = "wasm")]
impl compost_ui::WebPlatformViewFactory for BrowserFrame {
    fn create(&self) -> web_sys::HtmlElement {
        use wasm_bindgen::{JsCast, closure::Closure};
        let element = web_sys::window()
            .expect("browser window")
            .document()
            .expect("browser document")
            .create_element("iframe")
            .expect("iframe element")
            .unchecked_into::<web_sys::HtmlIFrameElement>();
        element
            .set_attribute("title", &self.url)
            .expect("iframe title");
        element
            .set_attribute("style", "border:0")
            .expect("iframe style");
        let callback = self.on_document_loaded.clone();
        let on_url_changed = self.on_url_changed.clone();
        let on_navigation_started = self.on_navigation_started;
        let focus_after_first_load = self.focus_after_first_load;
        let loaded =
            Closure::<dyn FnMut(web_sys::Event)>::own_aborting(move |event: web_sys::Event| {
                let Some(iframe) = event
                    .current_target()
                    .and_then(|target| target.dyn_into::<web_sys::HtmlIFrameElement>().ok())
                else {
                    return;
                };
                if focus_after_first_load && !iframe.has_attribute("data-compost-first-load") {
                    let _ = iframe.set_attribute("data-compost-first-load", "");
                    let _ = iframe.set_attribute("data-compost-focus-pending", "");
                }
                let page = BrowserPage {
                    document: iframe.content_document(),
                    iframe,
                    active: std::rc::Rc::new(std::cell::Cell::new(true)),
                };
                if let Some(window) = page.iframe.content_window()
                    && page.document.is_some()
                {
                    let active = page.active.clone();
                    let page_hidden = Closure::<dyn FnMut(web_sys::Event)>::once(move |_| {
                        active.set(false);
                        if let Some(started) = on_navigation_started {
                            started.call();
                        }
                    });
                    let callback = page_hidden.into_js_value();
                    let _ = window
                        .add_event_listener_with_callback("pagehide", callback.unchecked_ref());
                }
                if let Some(url) = page.url()
                    && let Some(changed) = &on_url_changed
                {
                    changed.call(url);
                }
                if let Some(callback) = &callback {
                    callback.call(page);
                }
            });
        element.set_onload(Some(loaded.into_js_value().unchecked_ref()));
        element.set_src(&self.url);
        element.unchecked_into()
    }
    fn update(&self, element: &web_sys::HtmlElement) {
        if element.get_attribute("src").as_deref() != Some(self.url.as_str()) {
            if let Some(started) = self.on_navigation_started {
                started.call();
            }
            element
                .set_attribute("src", &self.url)
                .expect("iframe source");
        }
        if element.has_attribute("data-compost-focus-pending") {
            let _ = element.remove_attribute("data-compost-focus-pending");
            let _ = element.focus();
        }
    }
}
