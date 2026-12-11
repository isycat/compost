use compost_ui::State;

const DATA_APP: &str = "poke";
const TV_APP: &str = "poke-tv";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum WindowAction {
    Focus,
    Pokemon(String),
    Team(String),
}

#[derive(Clone)]
pub(super) struct WindowLink(host::Link);

impl WindowLink {
    pub(super) fn new(is_tv: bool, inbox: State<Vec<WindowAction>>) -> Self {
        Self(host::Link::new(is_tv, inbox))
    }

    pub(super) fn send(&self, action: WindowAction) -> bool {
        self.0.send(action)
    }
}

pub(crate) fn selected_app() -> Option<String> {
    #[cfg(target_family = "wasm")]
    {
        let window = web_sys::window()?;
        let url = web_sys::Url::new(&window.location().href().ok()?).ok()?;
        url.search_params().get("app")
    }

    #[cfg(not(target_family = "wasm"))]
    {
        if std::env::args_os().any(|arg| arg == "--video") {
            return Some(TV_APP.into());
        }
        std::env::var("COMPOST_WORKFLOW_APP").ok()
    }
}

#[cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "windows",
    target_family = "wasm"
))]
const MESSAGE_PREFIX: &str = "compost-poke-window:";

#[cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "windows",
    target_family = "wasm"
))]
fn encode(action: &WindowAction) -> Option<String> {
    let (tag, text) = match action {
        WindowAction::Focus => ("focus", ""),
        WindowAction::Pokemon(name) => ("pokemon", name.as_str()),
        WindowAction::Team(name) => ("team", name.as_str()),
    };
    if text.len() > 4096 {
        return None;
    }
    let text = text
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A");
    Some(format!("{MESSAGE_PREFIX}{tag}:{text}"))
}

#[cfg(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "windows",
    target_family = "wasm"
))]
fn decode(message: &str) -> Option<WindowAction> {
    let (tag, text) = message.strip_prefix(MESSAGE_PREFIX)?.split_once(':')?;
    if text.len() > 3 * 4096 {
        return None;
    }
    let result = || {
        text.replace("%0D", "\r")
            .replace("%0A", "\n")
            .replace("%25", "%")
    };
    match tag {
        "focus" if text.is_empty() => Some(WindowAction::Focus),
        "pokemon" => Some(WindowAction::Pokemon(result())),
        "team" => Some(WindowAction::Team(result())),
        _ => None,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod host {
    use std::{
        cell::RefCell,
        io::{self, BufRead, BufReader, Read, Write},
        process::{Child, ChildStdin, Command, Stdio},
        rc::Rc,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
    };

    use compost_ui::{
        Dispatcher, State, spawn,
        winit::window::{Window, WindowLevel},
    };

    use super::{DATA_APP, TV_APP, WindowAction, decode, encode};

    const PARENT_ENV: &str = "COMPOST_POKE_WINDOW_PARENT";

    #[derive(Clone)]
    pub(super) struct Link(Option<Rc<Connection>>);

    struct Connection {
        is_tv: bool,
        inbox: State<Vec<WindowAction>>,
        window: Arc<Window>,
        parent: Option<Arc<AtomicBool>>,
        child: RefCell<Option<ChildLink>>,
    }

    struct ChildLink {
        process: Child,
        input: ChildStdin,
    }

    impl Link {
        pub(super) fn new(is_tv: bool, inbox: State<Vec<WindowAction>>) -> Self {
            let Some(window) =
                compost_platform::window::with_desktop(|desktop| desktop.window_handle())
            else {
                return Self(None);
            };
            let parent = std::env::var(PARENT_ENV)
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
                .filter(|&pid| pid != 0)
                .map(|_| {
                    let active = Arc::new(AtomicBool::new(true));
                    listen(
                        io::stdin(),
                        inbox,
                        window.clone(),
                        Some((active.clone(), is_tv)),
                    );
                    active
                });
            Self(Some(Rc::new(Connection {
                is_tv,
                inbox,
                window,
                parent,
                child: Default::default(),
            })))
        }

        pub(super) fn send(&self, action: WindowAction) -> bool {
            let Some(connection) = &self.0 else {
                return false;
            };
            let Some(frame) = encode(&action) else {
                return false;
            };
            if let Some(active) = &connection.parent
                && active.load(Ordering::Acquire)
            {
                return write_frame(io::stdout().lock(), &frame).is_ok();
            }

            let mut slot = connection.child.borrow_mut();
            if let Some(child) = slot.as_mut() {
                match child.process.try_wait() {
                    Ok(None) => return write_frame(&mut child.input, &frame).is_ok(),
                    Ok(Some(_)) => {}
                    Err(_) => return false,
                }
                *slot = None;
            }

            let Ok(executable) = std::env::current_exe() else {
                return false;
            };
            let mut command = Command::new(executable);
            command
                .env(
                    "COMPOST_WORKFLOW_APP",
                    if connection.is_tv { DATA_APP } else { TV_APP },
                )
                .env(PARENT_ENV, std::process::id().to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped());
            if !connection.is_tv {
                command.arg("--video");
            }
            let Ok(mut process) = command.spawn() else {
                return false;
            };
            let (Some(mut input), Some(output)) = (process.stdin.take(), process.stdout.take())
            else {
                let _ = process.kill();
                let _ = process.wait();
                return false;
            };
            let sent = write_frame(&mut input, &frame).is_ok();
            listen(output, connection.inbox, connection.window.clone(), None);
            *slot = Some(ChildLink { process, input });
            sent
        }
    }

    impl Drop for Connection {
        fn drop(&mut self) {
            if !self.is_tv
                && let Some(mut child) = self.child.get_mut().take()
            {
                let _ = child.process.kill();
                let _ = child.process.wait();
            }
        }
    }

    fn write_frame(mut output: impl Write, frame: &str) -> io::Result<()> {
        writeln!(output, "{frame}")?;
        output.flush()
    }

    fn listen(
        input: impl Read + Send + 'static,
        inbox: State<Vec<WindowAction>>,
        window: Arc<Window>,
        parent: Option<(Arc<AtomicBool>, bool)>,
    ) {
        spawn(Dispatcher::Io, async move {
            for line in BufReader::new(input).lines().map_while(Result::ok) {
                if let Some(action) = decode(&line) {
                    let window = window.clone();
                    spawn(Dispatcher::Ui, async move {
                        if inbox.is_alive() {
                            if window.is_minimized() == Some(true) {
                                window.set_minimized(false);
                            }
                            window.set_window_level(WindowLevel::AlwaysOnTop);
                            window.focus_window();
                            window.set_window_level(WindowLevel::Normal);
                            inbox.with_mut(|actions| actions.push(action));
                        }
                    })
                    .detach();
                }
            }
            if let Some((active, close_on_parent_exit)) = parent {
                active.store(false, Ordering::Release);
                if close_on_parent_exit {
                    std::process::exit(0);
                }
            }
        })
        .detach();
    }
}

#[cfg(target_family = "wasm")]
mod host {
    use std::{cell::RefCell, rc::Rc};

    use compost_ui::{PluginContext, State};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use web_sys::{MessageEvent, Url, Window};

    use super::{DATA_APP, TV_APP, WindowAction, decode, encode};

    const READY: &str = "compost-poke-window:ready";
    const OWNER_PARAM: &str = "poke-window-link";

    #[derive(Clone)]
    pub(super) struct Link(Option<Rc<Connection>>);

    struct Connection {
        is_tv: bool,
        window: Window,
        origin: String,
        opener: Option<Window>,
        child: RefCell<Option<ChildLink>>,
        listener: RefCell<Option<Closure<dyn FnMut(MessageEvent)>>>,
        page_hide: RefCell<Option<Closure<dyn FnMut()>>>,
    }

    struct ChildLink {
        window: Window,
        ready: bool,
        pending: Vec<String>,
    }

    impl Link {
        pub(super) fn new(is_tv: bool, inbox: State<Vec<WindowAction>>) -> Self {
            let connection = (|| {
                PluginContext::current()?;
                let window = web_sys::window()?;
                let url = Url::new(&window.location().href().ok()?).ok()?;
                let origin = url.origin();
                if origin == "null" {
                    return None;
                }
                let opener = if url.search_params().get(OWNER_PARAM).as_deref() == Some("1") {
                    window
                        .opener()
                        .ok()
                        .and_then(|opener| opener.dyn_into::<Window>().ok())
                } else {
                    None
                };
                let connection = Rc::new(Connection {
                    is_tv,
                    window,
                    origin,
                    opener,
                    child: Default::default(),
                    listener: Default::default(),
                    page_hide: Default::default(),
                });
                let weak = Rc::downgrade(&connection);
                let message = Closure::own_aborting(move |event: MessageEvent| {
                    if let Some(connection) = weak.upgrade() {
                        connection.receive(event, inbox);
                    }
                });
                connection
                    .window
                    .add_event_listener_with_callback("message", message.as_ref().unchecked_ref())
                    .ok()?;
                *connection.listener.borrow_mut() = Some(message);
                if !is_tv {
                    let weak = Rc::downgrade(&connection);
                    let page_hide = Closure::own_aborting(move || {
                        if let Some(connection) = weak.upgrade() {
                            connection.close_owned_tv();
                        }
                    });
                    connection
                        .window
                        .add_event_listener_with_callback(
                            "pagehide",
                            page_hide.as_ref().unchecked_ref(),
                        )
                        .ok()?;
                    *connection.page_hide.borrow_mut() = Some(page_hide);
                }
                if let Some(opener) = &connection.opener {
                    connection.post(opener, READY);
                }
                Some(connection)
            })();
            Self(connection)
        }

        pub(super) fn send(&self, action: WindowAction) -> bool {
            let Some(connection) = &self.0 else {
                return false;
            };
            let Some(frame) = encode(&action) else {
                return false;
            };
            if let Some(opener) = connection.opener.as_ref().filter(|window| is_open(window)) {
                let _ = opener.focus();
                return connection.post(opener, &frame);
            }
            let mut slot = connection.child.borrow_mut();
            if let Some(child) = slot.as_mut().filter(|child| is_open(&child.window)) {
                let _ = child.window.focus();
                if child.ready {
                    return connection.post(&child.window, &frame);
                }
                child.pending.push(frame);
                return true;
            }

            let target = if connection.is_tv { DATA_APP } else { TV_APP };
            let child = (|| {
                let url = Url::new(&connection.window.location().href().ok()?).ok()?;
                url.search_params().set("app", target);
                url.search_params().set(OWNER_PARAM, "1");
                connection
                    .window
                    .open_with_url_and_target(&url.href(), target)
                    .ok()
                    .flatten()
            })();
            let Some(window) = child else {
                *slot = None;
                return false;
            };
            let _ = window.focus();
            *slot = Some(ChildLink {
                window,
                ready: false,
                pending: vec![frame],
            });
            true
        }
    }

    impl Connection {
        fn receive(&self, event: MessageEvent, inbox: State<Vec<WindowAction>>) {
            if event.origin() != self.origin {
                return;
            }
            let Some(source) = event
                .source()
                .and_then(|source| source.dyn_into::<Window>().ok())
            else {
                return;
            };
            let Some(message) = event.data().as_string() else {
                return;
            };
            let from_child = {
                let mut slot = self.child.borrow_mut();
                if let Some(child) = slot.as_mut().filter(|child| child.window == source) {
                    if message == READY {
                        child.ready = true;
                        for frame in child.pending.drain(..) {
                            self.post(&source, &frame);
                        }
                        return;
                    }
                    true
                } else {
                    false
                }
            };
            if !from_child && self.opener.as_ref() != Some(&source) {
                return;
            }
            if let Some(action) = decode(&message)
                && inbox.is_alive()
            {
                inbox.with_mut(|actions| actions.push(action));
            }
        }

        fn post(&self, window: &Window, frame: &str) -> bool {
            window
                .post_message(&JsValue::from_str(frame), &self.origin)
                .is_ok()
        }

        fn close_owned_tv(&self) {
            if !self.is_tv
                && let Some(child) = self.child.borrow_mut().take()
            {
                let _ = child.window.close();
            }
        }
    }

    impl Drop for Connection {
        fn drop(&mut self) {
            if let Some(listener) = self.listener.get_mut().take() {
                let _ = self.window.remove_event_listener_with_callback(
                    "message",
                    listener.as_ref().unchecked_ref(),
                );
            }
            if let Some(listener) = self.page_hide.get_mut().take() {
                let _ = self.window.remove_event_listener_with_callback(
                    "pagehide",
                    listener.as_ref().unchecked_ref(),
                );
            }
            self.close_owned_tv();
        }
    }

    fn is_open(window: &Window) -> bool {
        matches!(window.closed(), Ok(false))
    }
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "windows",
    target_family = "wasm"
)))]
mod host {
    use compost_ui::State;

    use super::WindowAction;

    #[derive(Clone)]
    pub(super) struct Link;

    impl Link {
        pub(super) fn new(_: bool, _: State<Vec<WindowAction>>) -> Self {
            Self
        }

        pub(super) fn send(&self, _: WindowAction) -> bool {
            false
        }
    }
}
