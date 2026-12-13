//! Result delivery to an owned UI session.
//!
//! ## Usage
//!
//! Return background results to a live UI owner before its next build.

use std::{collections::VecDeque, sync::Arc};

use parking_lot::Mutex;

type UiWork = Box<dyn FnOnce() + Send + 'static>;
type Wake = Arc<dyn Fn() + Send + Sync>;

struct QueueState {
    open: bool,
    pending: VecDeque<UiWork>,
    ready: Vec<crate::async_dispatch::TaskKey>,
    ready_generation: u64,
    wake: Option<Wake>,
}

pub(crate) struct DispatchQueue(Mutex<QueueState>);

impl DispatchQueue {
    pub(crate) fn schedule(&self, task: crate::async_dispatch::TaskKey) {
        let wake = {
            let mut state = self.0.lock();
            if !state.open {
                return;
            }
            state.ready.push(task);
            state.wake.clone()
        };
        if let Some(wake) = wake {
            wake();
        }
    }

    pub(crate) fn take_ready(&self, keys: &mut Vec<crate::async_dispatch::TaskKey>) {
        let mut state = self.0.lock();
        if !state.ready.is_empty() {
            state.ready_generation = state.ready_generation.wrapping_add(1);
        }
        std::mem::swap(keys, &mut state.ready);
    }
}

pub(crate) fn dispatch_to_session(session: u128, work: impl FnOnce() + Send + 'static) -> bool {
    let Some(queue) = crate::session::dispatch_queue(session) else {
        return false;
    };
    enqueue(&queue, Box::new(work))
}

#[inline(never)]
fn enqueue(queue: &DispatchQueue, work: UiWork) -> bool {
    let wake = {
        let mut state = queue.0.lock();
        if !state.open {
            return false;
        }
        state.pending.push_back(work);
        state.wake.clone()
    };
    if let Some(wake) = wake {
        wake();
    }
    true
}

impl DispatchQueue {
    pub(crate) fn new(open: bool) -> Self {
        Self(Mutex::new(QueueState {
            open,
            pending: VecDeque::new(),
            ready: Vec::new(),
            ready_generation: 0,
            wake: None,
        }))
    }
}

pub(crate) fn current_session() -> u128 {
    crate::session::current_session_identity().expect("active UI session")
}

pub(crate) fn current_queue() -> Arc<DispatchQueue> {
    crate::RuntimeSession::current().map_or_else(
        || Arc::new(DispatchQueue::new(false)),
        |session| session.dispatch_queue(),
    )
}

pub(crate) fn set_waker(wake: Option<Wake>) {
    let queue = current_queue();
    let (previous, pending) = {
        let mut state = queue.0.lock();
        let previous = std::mem::replace(&mut state.wake, wake.clone());
        (
            previous,
            !state.pending.is_empty() || !state.ready.is_empty(),
        )
    };
    drop(previous);
    if pending && let Some(wake) = wake {
        wake();
    }
}

pub(crate) fn has_pending() -> bool {
    crate::RuntimeSession::current().is_some_and(|session| {
        let queue = session.dispatch_queue();
        let state = queue.0.lock();
        !state.pending.is_empty() || !state.ready.is_empty()
    })
}

pub(crate) fn pending_task_batch() -> Option<u64> {
    let queue = current_queue();
    let state = queue.0.lock();
    (!state.ready.is_empty()).then_some(state.ready_generation)
}

pub(crate) fn flush() {
    crate::session::serve_other_threads();
    let queue = current_queue();
    let work = std::mem::take(&mut queue.0.lock().pending);
    for work in work {
        work();
    }
    crate::async_dispatch::run_ready(&queue);
}

pub(crate) fn close() {
    let queue = current_queue();
    let removed = {
        let mut state = queue.0.lock();
        state.open = false;
        state.ready.clear();
        (std::mem::take(&mut state.pending), state.wake.take())
    };
    drop(removed);
}
