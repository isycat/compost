//! Cross-platform clocks for elapsed time and calendar dates.
//!
//! ## Usage
//!
//! Use `Instant` for animations and `SystemTime` for calendar features.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
};

#[cfg(not(target_family = "wasm"))]
pub use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[cfg(target_family = "wasm")]
pub use web_time::{Instant, SystemTime, UNIX_EPOCH};

/// Returns the current UI session's frame timestamp.
///
/// Input callbacks can use this clock to schedule work against the same
/// timeline as [`crate::with_frame_time`].
pub fn frame_time() -> Instant {
    crate::runtime::frame_time()
}

#[derive(Default)]
struct Timers {
    next_id: Cell<u64>,
    waiting: RefCell<BTreeMap<(Instant, u64), Waker>>,
}

/// Waits for a duration on the current UI session's clock.
/// A sleeping task lets the window idle between input events and its deadline.
pub async fn delay(duration: Duration) {
    sleep_until(frame_time() + duration).await;
}

/// Resumes on the first frame at or after the deadline. UI tests advance this
/// clock with the same virtual time used for animations and input.
pub fn sleep_until(deadline: Instant) -> impl Future<Output = ()> {
    Deadline {
        deadline,
        registration: None,
    }
}

struct Deadline {
    deadline: Instant,
    registration: Option<(u128, u64)>,
}

impl Future for Deadline {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if frame_time() >= self.deadline {
            return Poll::Ready(());
        }
        let session =
            crate::session::current_session_identity().expect("a UI timer needs a session");
        let timers = crate::local_runtime_resource::<Timers>();
        let (owner, id) = *self.registration.get_or_insert_with(|| {
            let id = timers.next_id.get();
            timers.next_id.set(id.wrapping_add(1));
            (session, id)
        });
        assert_eq!(owner, session, "UI timers must remain in their session");
        timers
            .waiting
            .borrow_mut()
            .insert((self.deadline, id), cx.waker().clone());
        Poll::Pending
    }
}

impl Drop for Deadline {
    fn drop(&mut self) {
        let Some((session, id)) = self.registration else {
            return;
        };
        let key = (self.deadline, id);
        let cancel = move || {
            crate::local_runtime_resource::<Timers>()
                .waiting
                .borrow_mut()
                .remove(&key);
        };
        if crate::session::current_session_identity() == Some(session) {
            cancel();
        } else {
            crate::dispatcher::dispatch_to_session(session, cancel);
        }
    }
}

pub(crate) fn next_deadline() -> Option<Instant> {
    crate::local_runtime_resource::<Timers>()
        .waiting
        .borrow()
        .first_key_value()
        .map(|(&(time, _), _)| time)
}

pub(crate) fn wake_due() {
    let timers = crate::local_runtime_resource::<Timers>();
    let now = frame_time();
    loop {
        let mut waiting = timers.waiting.borrow_mut();
        let Some(first) = waiting.first_entry() else {
            return;
        };
        if first.key().0 > now {
            return;
        }
        let wake = first.remove();
        drop(waiting);
        wake.wake();
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;
    use crate::testing::UiTest;

    #[test]
    fn delayed_ui_work_wakes_at_its_deadline_and_cancelled_work_stays_idle() {
        let mut ui = UiTest::new();
        let count = ui.state(0);
        ui.frame();
        let start = ui.run(frame_time);
        let start_task = |ms, amount| {
            crate::spawn_local(async move {
                sleep_until(start + Duration::from_millis(ms)).await;
                count.with_mut(|value| *value += amount);
            })
        };
        let (first, second, cancelled) =
            ui.run(|| (start_task(20, 1), start_task(20, 2), start_task(10, 4)));
        ui.frame();
        assert_eq!(
            ui.run(next_deadline),
            Some(start + Duration::from_millis(10))
        );
        ui.run(|| drop(cancelled));
        assert_eq!(
            ui.run(next_deadline),
            Some(start + Duration::from_millis(20))
        );
        ui.advance(Duration::from_millis(19));
        assert_eq!(ui.run(|| count.get()), 0);
        assert!(!ui.run(crate::async_dispatch::has_frame_waiters));
        ui.advance(Duration::from_millis(1));
        assert_eq!(ui.run(|| count.get()), 3);
        assert!(first.is_finished() && second.is_finished());
        assert!(ui.run(next_deadline).is_none());
    }
}
