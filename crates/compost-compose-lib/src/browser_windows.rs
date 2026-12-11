use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use compost_ui::{
    Callback, CallbackWith, PxPosition, WindowsPlatformViewFactory, WindowsViewInputEvent,
    WindowsViewPlacement,
    platform_view::NativeVisual,
    winit::{
        event::{ElementState, MouseButton, MouseScrollDelta},
        keyboard::ModifiersState,
    },
};
use webview2_com::{
    CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, SourceChangedEventHandler, take_pwstr,
};
use windows::{
    Win32::{
        Foundation::{E_POINTER, HWND, POINT, RECT},
        Graphics::DirectComposition::IDCompositionDevice,
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    },
    core::{Error, IUnknown, Interface, PCWSTR, PWSTR, Result},
};

use super::BrowserPage;

#[derive(Clone, PartialEq)]
pub(super) struct NativeDocument {
    web: ICoreWebView2,
    current_navigation: Rc<Cell<Option<u64>>>,
    navigation: u64,
}

impl NativeDocument {
    fn new(web: ICoreWebView2, state: &Browser, navigation: u64) -> Self {
        Self {
            web,
            current_navigation: state.current_navigation.clone(),
            navigation,
        }
    }

    pub(super) fn is_current(&self) -> bool {
        self.current_navigation.get() == Some(self.navigation)
    }

    pub(super) fn url(&self) -> Option<String> {
        self.is_current().then(|| source_url(&self.web)).flatten()
    }

    pub(super) fn evaluate_script(&self, script: &str) -> bool {
        self.evaluate_script_with_result(script, |_| {})
    }

    pub(super) fn evaluate_script_with_result(
        &self,
        script: &str,
        callback: impl FnOnce(Option<String>) + 'static,
    ) -> bool {
        if !self.is_current() {
            return false;
        }
        let script = wide_string(script);
        let current_navigation = self.current_navigation.clone();
        let navigation = self.navigation;
        let completed = ExecuteScriptCompletedHandler::create(Box::new(move |result, value| {
            if current_navigation.get() == Some(navigation) {
                callback(result.ok().map(|()| value));
            }
            Ok(())
        }));
        // WebView2 copies the supplied script before this call returns.
        unsafe {
            self.web
                .ExecuteScript(PCWSTR(script.as_ptr()), &completed)
                .is_ok()
        }
    }
}

fn source_url(web: &ICoreWebView2) -> Option<String> {
    let mut source = PWSTR::null();
    // The WebView2 API allocates the returned buffer with CoTaskMemAlloc.
    unsafe { web.Source(&mut source).ok()? };
    Some(take_pwstr(source))
}

#[derive(Clone)]
pub(super) struct WindowsBrowserFrame(Rc<RefCell<Browser>>);

struct Browser {
    url: String,
    document_started: Option<CallbackWith<BrowserPage>>,
    load: Option<CallbackWith<BrowserPage>>,
    url_changed: Option<CallbackWith<String>>,
    failed: Option<CallbackWith<String>>,
    navigation_started: Option<Callback>,
    runtime_ready: Option<Callback>,
    generation: u64,
    current_navigation: Rc<Cell<Option<u64>>>,
    placement: Option<WindowsViewPlacement>,
    attachment: Option<Attachment>,
    focus_after_first_load: bool,
    focus_pending: bool,
    pressed_buttons: i32,
    cursor: PxPosition,
}

struct Attachment {
    composition: ICoreWebView2CompositionController,
    controller: ICoreWebView2Controller,
    web: ICoreWebView2,
}

impl Drop for Attachment {
    fn drop(&mut self) {
        // The host releases this attachment on the COM apartment where it was created.
        unsafe {
            let _ = self.controller.Close();
        }
    }
}

impl WindowsBrowserFrame {
    pub(super) fn new(url: String, focus_after_first_load: bool) -> Self {
        Self(Rc::new(RefCell::new(Browser {
            url,
            document_started: None,
            load: None,
            url_changed: None,
            failed: None,
            navigation_started: None,
            runtime_ready: None,
            generation: 0,
            current_navigation: Rc::new(Cell::new(None)),
            placement: None,
            attachment: None,
            focus_after_first_load,
            focus_pending: false,
            pressed_buttons: 0,
            cursor: PxPosition::ZERO,
        })))
    }

    pub(super) fn callbacks(
        &self,
        document_started: Option<CallbackWith<BrowserPage>>,
        load: Option<CallbackWith<BrowserPage>>,
        url_changed: Option<CallbackWith<String>>,
        failed: Option<CallbackWith<String>>,
        navigation_started: Option<Callback>,
        runtime_ready: Option<Callback>,
    ) {
        let mut browser = self.0.borrow_mut();
        browser.document_started = document_started;
        browser.load = load;
        browser.url_changed = url_changed;
        browser.failed = failed;
        browser.navigation_started = navigation_started;
        browser.runtime_ready = runtime_ready;
    }
}

impl WindowsPlatformViewFactory for WindowsBrowserFrame {
    fn create(&self, device: &IDCompositionDevice) -> Result<NativeVisual> {
        // The supplied device belongs to the renderer's UI apartment.
        unsafe { device.CreateVisual() }
    }

    fn create_in_window(&self, device: &IDCompositionDevice, parent: HWND) -> Result<NativeVisual> {
        let visual = self.create(device)?;
        let root = visual.cast::<IUnknown>()?;
        let generation = {
            let mut browser = self.0.borrow_mut();
            browser.generation += 1;
            browser.current_navigation.set(None);
            browser.generation
        };
        let browser = Rc::downgrade(&self.0);
        with_environment(Box::new(move |environment| {
            let result = environment.and_then(|environment| {
                create_controller(&environment, parent, root, &browser, generation)
            });
            if let Err(error) = result {
                report_failure(&browser, generation, error);
            }
        }));
        Ok(visual)
    }

    fn place(&self, _: &NativeVisual, placement: Option<WindowsViewPlacement>) {
        self.0.borrow_mut().placement = placement;
        sync_controller(&self.0);
    }

    fn update(&self, _: &NativeVisual) {
        let controller = {
            let mut browser = self.0.borrow_mut();
            if browser.placement.is_none() || !browser.focus_pending {
                return;
            }
            browser.focus_pending = false;
            browser
                .attachment
                .as_ref()
                .map(|attachment| attachment.controller.clone())
        };
        if let Some(controller) = controller {
            focus(&controller);
        }
    }

    fn accepts_pointer_input(&self) -> bool {
        true
    }

    fn pointer_input(
        &self,
        _: &NativeVisual,
        event: WindowsViewInputEvent,
        modifiers: ModifiersState,
    ) {
        let (composition, controller) = {
            let browser = self.0.borrow();
            let Some(attachment) = &browser.attachment else {
                return;
            };
            (
                attachment.composition.clone(),
                attachment.controller.clone(),
            )
        };
        let flags = (if modifiers.shift_key() {
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT.0
        } else {
            0
        }) | (if modifiers.control_key() {
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL.0
        } else {
            0
        });
        match event {
            WindowsViewInputEvent::Move(position) => {
                let buttons = {
                    let mut browser = self.0.borrow_mut();
                    browser.cursor = position;
                    browser.pressed_buttons
                };
                send_mouse(
                    &composition,
                    COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE,
                    flags | buttons,
                    0,
                    position,
                );
            }
            WindowsViewInputEvent::Button {
                position,
                button,
                state,
            } => {
                let Some((down, up, mask)) = mouse_button(button) else {
                    return;
                };
                let buttons = {
                    let mut browser = self.0.borrow_mut();
                    browser.cursor = position;
                    if state == ElementState::Pressed {
                        browser.pressed_buttons |= mask;
                    } else {
                        browser.pressed_buttons &= !mask;
                    }
                    browser.pressed_buttons
                };
                if state == ElementState::Pressed {
                    focus(&controller);
                }
                let kind = if state == ElementState::Pressed {
                    down
                } else {
                    up
                };
                send_mouse(&composition, kind, flags | buttons, 0, position);
            }
            WindowsViewInputEvent::Wheel { position, delta } => {
                let buttons = self.0.borrow().pressed_buttons;
                let (x, y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * 120.0, y * 120.0),
                    MouseScrollDelta::PixelDelta(position) => {
                        (position.x as f32, position.y as f32)
                    }
                };
                for (delta, kind) in [
                    (y, COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL),
                    (x, COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL),
                ] {
                    if delta != 0.0 {
                        send_mouse(
                            &composition,
                            kind,
                            flags | buttons,
                            delta.round() as i32 as u32,
                            position,
                        );
                    }
                }
            }
            WindowsViewInputEvent::Leave => {
                send_mouse(
                    &composition,
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    0,
                    0,
                    PxPosition::ZERO,
                );
            }
            WindowsViewInputEvent::Cancel => {
                let (buttons, position) = {
                    let mut browser = self.0.borrow_mut();
                    let buttons = std::mem::take(&mut browser.pressed_buttons);
                    (buttons, browser.cursor)
                };
                for button in [MouseButton::Left, MouseButton::Middle, MouseButton::Right] {
                    if let Some((_, up, mask)) = mouse_button(button)
                        && buttons & mask != 0
                    {
                        send_mouse(&composition, up, 0, 0, position);
                    }
                }
                send_mouse(
                    &composition,
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    0,
                    0,
                    PxPosition::ZERO,
                );
            }
            _ => {}
        }
    }

    fn release(&self, _: NativeVisual) {
        let attachment = {
            let mut browser = self.0.borrow_mut();
            browser.generation += 1;
            browser.current_navigation.set(None);
            browser.placement = None;
            browser.attachment.take()
        };
        drop(attachment);
    }
}

type EnvironmentReady = Box<dyn FnOnce(Result<ICoreWebView2Environment>)>;

enum Environment {
    New,
    Starting(Vec<EnvironmentReady>),
    Ready(Result<ICoreWebView2Environment>),
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // This balances the successful call to CoInitializeEx on this thread.
        unsafe {
            CoUninitialize();
        }
    }
}

thread_local! {
    // Drop the COM environment before uninitializing its apartment.
    static RUNTIME: RefCell<(Environment, Option<Apartment>)> =
        const { RefCell::new((Environment::New, None)) };
}

fn with_environment(ready: EnvironmentReady) {
    let start = RUNTIME.with(|state| {
        let mut state = state.borrow_mut();
        match &mut state.0 {
            Environment::New => {
                state.0 = Environment::Starting(vec![ready]);
                true
            }
            Environment::Starting(callbacks) => {
                callbacks.push(ready);
                false
            }
            Environment::Ready(environment) => {
                let environment = environment.clone();
                drop(state);
                ready(environment);
                false
            }
        }
    });
    if start {
        // No nested message loop is needed. The renderer pumps COM completion events.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() };
        if let Err(error) = result {
            finish_environment(Err(error));
            return;
        }
        RUNTIME.with(|runtime| runtime.borrow_mut().1 = Some(Apartment));
        let completed = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            |result, environment| {
                finish_environment(
                    result.and_then(|()| environment.ok_or_else(|| Error::from_hresult(E_POINTER))),
                );
                Ok(())
            },
        ));
        // The loader and completion callback retain the native environment asynchronously.
        if let Err(error) = unsafe { CreateCoreWebView2Environment(&completed) } {
            finish_environment(Err(error));
        }
    }
}

fn finish_environment(result: Result<ICoreWebView2Environment>) {
    let callbacks = RUNTIME.with(|state| {
        let previous = std::mem::replace(
            &mut state.borrow_mut().0,
            Environment::Ready(result.clone()),
        );
        if let Environment::Starting(callbacks) = previous {
            callbacks
        } else {
            Vec::new()
        }
    });
    for callback in callbacks {
        callback(result.clone());
    }
}

fn current_browser(
    browser: &Weak<RefCell<Browser>>,
    generation: u64,
) -> Option<Rc<RefCell<Browser>>> {
    browser
        .upgrade()
        .filter(|browser| browser.borrow().generation == generation)
}

fn report_failure(browser: &Weak<RefCell<Browser>>, generation: u64, error: Error) {
    if let Some(browser) = current_browser(browser, generation) {
        let callback = browser.borrow().failed;
        if let Some(callback) = callback {
            callback.call(error.to_string());
        }
    }
}

fn create_controller(
    environment: &ICoreWebView2Environment,
    parent: HWND,
    root: IUnknown,
    browser: &Weak<RefCell<Browser>>,
    generation: u64,
) -> Result<()> {
    if current_browser(browser, generation).is_none() {
        return Ok(());
    }
    let environment = environment.cast::<ICoreWebView2Environment3>()?;
    let browser = browser.clone();
    let completed = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(
        move |result, composition| {
            let result = result
                .and_then(|()| composition.ok_or_else(|| Error::from_hresult(E_POINTER)))
                .and_then(|composition| {
                    attach_controller(&browser, generation, composition, &root)
                });
            if let Err(error) = result {
                report_failure(&browser, generation, error);
            }
            Ok(())
        },
    ));
    // The host keeps this HWND alive until release and invalidates abandoned completions.
    unsafe { environment.CreateCoreWebView2CompositionController(parent, &completed) }
}

fn attach_controller(
    browser: &Weak<RefCell<Browser>>,
    generation: u64,
    composition: ICoreWebView2CompositionController,
    root: &IUnknown,
) -> Result<()> {
    let controller = composition.cast::<ICoreWebView2Controller>()?;
    let Some(state) = current_browser(browser, generation) else {
        // The host removed the view while WebView2 was creating its controller.
        unsafe { controller.Close()? };
        return Ok(());
    };
    // The controller and target use the same UI apartment throughout the attachment.
    let attachment = unsafe {
        let web = controller.CoreWebView2()?;
        let attachment = Attachment {
            composition,
            controller,
            web,
        };
        attachment.composition.SetRootVisualTarget(root)?;
        attachment.controller.SetIsVisible(false)?;
        attachment.web.Settings()?.SetIsScriptEnabled(true)?;
        attachment
    };

    let completed_browser = browser.clone();
    let starting_browser = browser.clone();
    let starting = NavigationStartingEventHandler::create(Box::new(move |sender, args| {
        if let (Some(state), Some(web), Some(args)) = (
            current_browser(&starting_browser, generation),
            sender,
            args,
        ) {
            let mut navigation = 0;
            unsafe { args.NavigationId(&mut navigation)? };
            let (started, document_started, document) = {
                let state = state.borrow();
                if state.current_navigation.replace(Some(navigation)) == Some(navigation) {
                    return Ok(());
                }
                (
                    state.navigation_started,
                    state.document_started,
                    NativeDocument::new(web, &state, navigation),
                )
            };
            if let Some(callback) = started {
                callback.call();
            }
            // ExecuteScript submitted after this event runs in the new document.
            if document.is_current()
                && let Some(callback) = document_started
            {
                callback.call(BrowserPage { document });
            }
        }
        Ok(())
    }));
    let completed = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
        if let (Some(state), Some(web), Some(args)) = (
            current_browser(&completed_browser, generation),
            sender,
            args,
        )
        {
            let mut navigation = 0;
            unsafe { args.NavigationId(&mut navigation)? };
            let (load, document) = {
                let mut state = state.borrow_mut();
                if state.current_navigation.get() != Some(navigation) {
                    return Ok(());
                }
                if std::mem::take(&mut state.focus_after_first_load) {
                    state.focus_pending = true;
                }
                (state.load, NativeDocument::new(web, &state, navigation))
            };
            if let Some(load) = load {
                load.call(BrowserPage { document });
            }
        }
        Ok(())
    }));
    let changed_browser = browser.clone();
    let changed = SourceChangedEventHandler::create(Box::new(move |sender, _| {
        if let (Some(state), Some(web)) = (current_browser(&changed_browser, generation), sender) {
            let callback = state.borrow().url_changed;
            if let Some(callback) = callback
                && let Some(url) = source_url(&web)
            {
                callback.call(url);
            }
        }
        Ok(())
    }));
    let web = attachment.web.clone();
    let url = wide_string(&state.borrow().url);
    // The controller owns event handlers until Close; they hold only a weak host reference.
    unsafe {
        web.add_NavigationStarting(&starting, &mut 0)?;
        web.add_NavigationCompleted(&completed, &mut 0)?;
        web.add_SourceChanged(&changed, &mut 0)?;
    }
    let runtime_ready = {
        let mut state = state.borrow_mut();
        state.attachment = Some(attachment);
        state.runtime_ready
    };
    sync_controller(&state);
    if let Some(ready) = runtime_ready {
        ready.call();
    }
    // Navigate copies the URL before returning.
    unsafe { web.Navigate(PCWSTR(url.as_ptr())) }
}

fn sync_controller(state: &RefCell<Browser>) {
    let (controller, placement) = {
        let state = state.borrow();
        let Some(attachment) = &state.attachment else {
            return;
        };
        (attachment.controller.clone(), state.placement)
    };
    // Compost owns the root transform. The controller measures in its local physical bounds.
    unsafe {
        if let Some(placement) = placement {
            let size = placement.coordinates.local_size;
            let _ = controller.SetBounds(RECT {
                left: 0,
                top: 0,
                right: size.width.0,
                bottom: size.height.0,
            });
            let _ = controller.NotifyParentWindowPositionChanged();
            let _ = controller.SetIsVisible(true);
        } else {
            let _ = controller.SetIsVisible(false);
        }
    }
}

fn focus(controller: &ICoreWebView2Controller) {
    // The renderer dispatches focus requests on the WebView2 UI apartment.
    unsafe {
        let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    }
}

fn send_mouse(
    composition: &ICoreWebView2CompositionController,
    kind: COREWEBVIEW2_MOUSE_EVENT_KIND,
    flags: i32,
    data: u32,
    position: PxPosition,
) {
    let point = POINT {
        x: position.x.round() as i32,
        y: position.y.round() as i32,
    };
    // Platform-view input has already been mapped to this visual's local space.
    unsafe {
        let _ = composition.SendMouseInput(
            kind,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(flags),
            data,
            point,
        );
    }
}

fn mouse_button(
    button: MouseButton,
) -> Option<(
    COREWEBVIEW2_MOUSE_EVENT_KIND,
    COREWEBVIEW2_MOUSE_EVENT_KIND,
    i32,
)> {
    Some(match button {
        MouseButton::Left => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON.0,
        ),
        MouseButton::Middle => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_MIDDLE_BUTTON.0,
        ),
        MouseButton::Right => (
            COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN,
            COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON.0,
        ),
        _ => return None,
    })
}

fn wide_string(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
