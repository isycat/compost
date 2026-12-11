//! Native dialogs owned by a desktop Compost window.

use crate::{Callback, Dp, RenderSlot, compost};

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
pub(crate) mod native;

/// Presents a resizable dialog with its own desktop window.
///
/// The content has its own composition and inherits the lifetime of the owner
/// window. It can observe and update state supplied by that owner. On hosts
/// without native owned dialogs, the caller-provided fallback is rendered.
#[compost]
pub fn owned_dialog(
    #[prop(into)] title: String,
    width: Dp,
    height: Dp,
    on_close: Callback,
    content: RenderSlot,
    fallback: Option<RenderSlot>,
) {
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    if crate::PluginContext::current().is_some_and(|context| native::supports(context.window()))
        && desktop::parent_session().is_none()
    {
        let host = crate::local_runtime_resource::<desktop::Requests>();
        let registration = crate::remember(|| desktop::Registration::new(&host));
        host.set(
            registration.with(|registration| registration.id),
            desktop::Request {
                title,
                width,
                height,
                on_close,
                content: content.snapshot_for_owned_window(),
            },
        );
        return;
    }

    let _ = (title, width, height, on_close, content);
    if let Some(fallback) = fallback {
        fallback.render();
    }
}

#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
pub(crate) mod desktop {
    use std::{
        cell::{Cell, RefCell},
        collections::BTreeMap,
        rc::{Rc, Weak},
    };

    use crate::{Callback, Dp, State};

    #[derive(Clone)]
    pub(crate) struct Request {
        pub title: String,
        pub width: Dp,
        pub height: Dp,
        pub on_close: Callback,
        pub content: Rc<dyn Fn()>,
    }

    #[derive(Default)]
    pub(crate) struct Requests {
        next: Cell<u64>,
        requests: RefCell<BTreeMap<u64, Request>>,
    }

    impl Requests {
        pub(crate) fn set(&self, id: u64, request: Request) {
            let previous = self.requests.borrow_mut().insert(id, request);
            drop(previous);
        }

        pub(crate) fn first(&self) -> Option<(u64, Request)> {
            self.requests
                .borrow()
                .first_key_value()
                .map(|(&id, request)| (id, request.clone()))
        }

        pub(crate) fn remove(&self, id: u64) {
            let removed = self.requests.borrow_mut().remove(&id);
            drop(removed);
        }
    }

    pub(crate) struct Registration {
        pub id: u64,
        host: Weak<Requests>,
    }

    impl Registration {
        pub(crate) fn new(host: &Rc<Requests>) -> Self {
            let id = host.next.get();
            host.next.set(id + 1);
            Self {
                id,
                host: Rc::downgrade(host),
            }
        }
    }

    impl Drop for Registration {
        fn drop(&mut self) {
            if let Some(host) = self.host.upgrade() {
                host.remove(self.id);
            }
        }
    }

    #[derive(Default)]
    pub(crate) struct ParentSession(Cell<Option<u128>>);

    pub(crate) fn parent_session() -> Option<u128> {
        crate::local_runtime_resource::<ParentSession>().0.get()
    }

    pub(crate) fn set_parent_session(parent: u128) {
        crate::local_runtime_resource::<ParentSession>()
            .0
            .set(Some(parent));
    }

    pub(crate) struct DialogContent {
        initial: Rc<dyn Fn()>,
        state: Cell<Option<State<Rc<dyn Fn()>>>>,
    }

    impl PartialEq for DialogContent {
        fn eq(&self, other: &Self) -> bool {
            std::ptr::eq(self, other)
        }
    }

    impl DialogContent {
        pub(crate) fn new(initial: Rc<dyn Fn()>) -> Self {
            Self {
                initial,
                state: Cell::new(None),
            }
        }

        pub(crate) fn update(&self, content: Rc<dyn Fn()>) {
            if let Some(state) = self.state.get()
                && state.is_alive()
                && !state.read_untracked(|current| Rc::ptr_eq(current, &content))
            {
                state.set(content);
            }
        }
    }

    #[crate::compost]
    pub(crate) fn dialog_root(content: Rc<DialogContent>) {
        let state = crate::remember(|| content.initial.clone());
        content.state.set(Some(state));
        state.get()();
    }

    #[cfg(all(test, feature = "testing"))]
    mod tests {
        use crate::{
            Callback, State, compost, remember,
            testing::{TestProbe, UiTest},
        };

        #[compost]
        fn owner(output: TestProbe<Option<(State<u32>, Callback)>>) {
            let value = remember(|| 1_u32);
            output.set(Some((value, Callback::new(move || value.set(3)))));
        }

        #[compost]
        fn observer(value: State<u32>, output: TestProbe<u32>) {
            output.set(value.get());
        }

        #[test]
        fn owned_dialog_observes_and_edits_live_owner_state_until_closed() {
            use crate::{runtime, session::current_session_identity};

            let owner_handles = TestProbe::default();
            let mut parent = UiTest::new().content(|| owner(owner_handles.clone()));
            parent.frame();
            let (value, update) = owner_handles.get().expect("owner state and action");
            let parent_id = parent.run(|| current_session_identity().unwrap());
            let seen = TestProbe::default();
            let mut dialog = UiTest::new().content(|| observer(value, seen.clone()));
            let dialog_id = dialog.run(|| {
                super::set_parent_session(parent_id);
                current_session_identity().unwrap()
            });
            parent.run(|| runtime::register_owned_dialog_observer(dialog_id));
            dialog.frame();
            assert_eq!(seen.get(), 1);
            parent.run(|| value.set(2));
            dialog.frame();
            assert_eq!(seen.get(), 2);
            dialog.run(|| update.call());
            dialog.frame();
            assert_eq!(seen.get(), 3);
            parent.run(|| runtime::unregister_owned_dialog_observer(dialog_id));
            drop(dialog);
            assert_eq!(parent.run(|| value.get()), 3);
        }
    }
}
