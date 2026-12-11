use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Window, WindowAttributes},
};

pub(super) fn supports(owner: &Window) -> bool {
    let Ok(handle) = owner.window_handle() else {
        return false;
    };
    match handle.as_raw() {
        #[cfg(target_os = "windows")]
        RawWindowHandle::Win32(_) => true,
        #[cfg(target_os = "macos")]
        RawWindowHandle::AppKit(_) => true,
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_) => true,
        #[cfg(target_os = "linux")]
        RawWindowHandle::Wayland(_) => {
            use winit::platform::wayland::WindowExtWayland;
            owner.xdg_toplevel().is_some()
        }
        _ => false,
    }
}

pub(crate) fn attributes(owner: &Window, attributes: WindowAttributes) -> WindowAttributes {
    let Ok(handle) = owner.window_handle() else {
        return attributes;
    };
    match handle.as_raw() {
        #[cfg(target_os = "windows")]
        RawWindowHandle::Win32(handle) => {
            use winit::platform::windows::WindowAttributesExtWindows;
            attributes.with_owner_window(handle.hwnd.get())
        }
        #[cfg(target_os = "macos")]
        handle @ RawWindowHandle::AppKit(_) => {
            // The renderer retains the owner until after this window is destroyed.
            unsafe { attributes.with_parent_window(Some(handle)) }
        }
        #[cfg(target_os = "linux")]
        RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_) => {
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            attributes.with_x11_window_type(vec![WindowType::Dialog])
        }
        _ => attributes,
    }
}

pub(crate) struct Relationship {
    #[cfg(target_os = "linux")]
    wayland: Option<linux::WaylandModal>,
}

impl Relationship {
    /// Establishes the platform relationship before the child is shown.
    pub(crate) fn attach(owner: &Window, child: &Window) -> Result<Self, String> {
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (owner, child);
            Ok(Self {})
        }
        #[cfg(target_os = "linux")]
        {
            Ok(Self {
                wayland: linux::attach(owner, child)?,
            })
        }
    }

    pub(crate) fn activate(&self, owner: &Window, child: &Window) {
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::WindowExtWindows;
            owner.set_enable(false);
        }
        #[cfg(not(target_os = "windows"))]
        let _ = owner;
        child.focus_window();
    }

    pub(crate) fn detach(self, owner: &Window, child: &Window) {
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::WindowExtWindows;
            let _ = child;
            owner.set_enable(true);
        }
        #[cfg(target_os = "macos")]
        {
            if let Some(owner) = cocoa_window(owner)
                && let Some(child) = cocoa_window(child)
            {
                owner.removeChildWindow(&child);
            }
        }
        #[cfg(target_os = "linux")]
        {
            let _ = (owner, child);
            drop(self.wayland);
        }
    }
}

#[cfg(target_os = "macos")]
fn cocoa_window(window: &Window) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    // Both Winit windows are live and this function runs on AppKit's main thread.
    let view = unsafe {
        objc2::rc::Retained::<objc2_app_kit::NSView>::retain(handle.ns_view.as_ptr().cast())?
    };
    view.window()
}

#[cfg(target_os = "linux")]
mod linux {
    use wayland_client::{
        Connection, Dispatch, Proxy, QueueHandle,
        backend::{Backend, ObjectId},
        delegate_noop,
        globals::{GlobalListContents, registry_queue_init},
        protocol::wl_registry,
    };
    use wayland_protocols::xdg::{
        dialog::v1::client::{xdg_dialog_v1::XdgDialogV1, xdg_wm_dialog_v1::XdgWmDialogV1},
        shell::client::xdg_toplevel::XdgToplevel,
    };
    use winit::{
        platform::wayland::WindowExtWayland,
        raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle},
        window::Window,
    };
    use x11_dl::xlib;

    pub(super) fn attach(owner: &Window, child: &Window) -> Result<Option<WaylandModal>, String> {
        let owner_handle = owner.window_handle().map_err(|error| error.to_string())?;
        if matches!(owner_handle.as_raw(), RawWindowHandle::Wayland(_)) {
            return wayland_modal(owner, child);
        }
        let child_handle = child.window_handle().map_err(|error| error.to_string())?;
        let owner_id = x11_id(owner_handle.as_raw()).ok_or("Dialog owner is not an X11 window")?;
        let child_id = x11_id(child_handle.as_raw()).ok_or("Dialog is not an X11 window")?;
        let display = owner.display_handle().map_err(|error| error.to_string())?;
        let RawDisplayHandle::Xlib(display) = display.as_raw() else {
            return Err("Dialog owner has no Xlib display".into());
        };
        let display = display
            .display
            .ok_or("Dialog owner has no Xlib connection")?;
        let xlib = xlib::Xlib::open().map_err(|error| error.to_string())?;
        // These are top-level windows on the borrowed Winit Xlib connection.
        // Set the hints before Winit maps the child.
        unsafe {
            let display = display.as_ptr().cast();
            if (xlib.XSetTransientForHint)(display, child_id, owner_id) == 0 {
                return Err("Failed to set the X11 dialog owner".into());
            }
            let state = (xlib.XInternAtom)(display, c"_NET_WM_STATE".as_ptr(), xlib::False);
            let modal = (xlib.XInternAtom)(display, c"_NET_WM_STATE_MODAL".as_ptr(), xlib::False);
            (xlib.XChangeProperty)(
                display,
                child_id,
                state,
                xlib::XA_ATOM,
                32,
                xlib::PropModeReplace,
                (&raw const modal).cast(),
                1,
            );
            (xlib.XFlush)(display);
        }
        Ok(None)
    }

    fn x11_id(window: RawWindowHandle) -> Option<xlib::Window> {
        match window {
            RawWindowHandle::Xlib(window) => Some(window.window),
            RawWindowHandle::Xcb(window) => Some(window.window.get().into()),
            _ => None,
        }
    }

    struct DialogQueue;
    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for DialogQueue {
        fn event(
            _: &mut Self,
            _: &wl_registry::WlRegistry,
            _: wl_registry::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
    delegate_noop!(DialogQueue: ignore XdgWmDialogV1);
    delegate_noop!(DialogQueue: ignore XdgDialogV1);

    pub(super) struct WaylandModal {
        connection: Connection,
        modal: XdgDialogV1,
        _queue: wayland_client::EventQueue<DialogQueue>,
    }

    impl Drop for WaylandModal {
        fn drop(&mut self) {
            self.modal.destroy();
            let _ = self.connection.flush();
        }
    }

    fn wayland_modal(owner: &Window, child: &Window) -> Result<Option<WaylandModal>, String> {
        let owner_display = owner
            .display_handle()
            .map_err(|error| error.to_string())?
            .as_raw();
        let child_display = child
            .display_handle()
            .map_err(|error| error.to_string())?
            .as_raw();
        let (RawDisplayHandle::Wayland(owner_display), RawDisplayHandle::Wayland(child_display)) =
            (owner_display, child_display)
        else {
            return Err("Dialog and owner must use the same Wayland display".into());
        };
        if owner_display.display != child_display.display {
            return Err("Dialog and owner must use the same Wayland connection".into());
        }
        // The wrapped proxies stay owned by Winit on this display. The foreign
        // backend leaves the display and these two toplevels intact on drop.
        let owner = owner
            .xdg_toplevel()
            .ok_or("Wayland owner has no xdg_toplevel")?;
        let child = child
            .xdg_toplevel()
            .ok_or("Wayland dialog has no xdg_toplevel")?;
        let backend =
            unsafe { Backend::from_foreign_display(owner_display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        let owner_id =
            unsafe { ObjectId::from_ptr(XdgToplevel::interface(), owner.as_ptr().cast()) }
                .map_err(|error| error.to_string())?;
        let child_id =
            unsafe { ObjectId::from_ptr(XdgToplevel::interface(), child.as_ptr().cast()) }
                .map_err(|error| error.to_string())?;
        let owner =
            XdgToplevel::from_id(&connection, owner_id).map_err(|error| error.to_string())?;
        let child =
            XdgToplevel::from_id(&connection, child_id).map_err(|error| error.to_string())?;
        child.set_parent(Some(&owner));
        if let Ok((globals, queue)) = registry_queue_init::<DialogQueue>(&connection) {
            let handle = queue.handle();
            if let Ok(manager) = globals.bind::<XdgWmDialogV1, _, _>(&handle, 1..=1, ()) {
                let modal = manager.get_xdg_dialog(&child, &handle, ());
                modal.set_modal();
                manager.destroy();
                let _ = connection.flush();
                return Ok(Some(WaylandModal {
                    connection,
                    modal,
                    _queue: queue,
                }));
            }
        }
        let _ = connection.flush();
        Ok(None)
    }
}
