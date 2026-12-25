//! State that outlives the content it belongs to.
//!
//! ## Usage
//!
//! Switch between the pages of an application without losing where each was scrolled to.

use std::{cell::RefCell, hash::Hash, rc::Rc};

use rustc_hash::FxHashMap as HashMap;

use crate::{
    State,
    context::{provide_context, use_context},
    key,
    runtime::{SavedValues, hash_components, remember_saved_with_key},
};

/// Where the state of the surrounding content goes when that content leaves.
#[derive(Clone)]
struct SavedUnder(Rc<SavedValues>);

impl PartialEq for SavedUnder {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Initializes state during a component build, as [`remember`](crate::remember) does, and
/// restores its value where a [`SaveableStateHolder`] shows its content again.
///
/// Outside a holder it is [`remember`](crate::remember). A value keeps its fields as they
/// are, so it may not hold a [`State`] of content that leaves with it.
pub fn remember_saveable<F, T>(init: F) -> State<T>
where
    F: FnOnce() -> T,
    T: 'static,
{
    remember_saveable_with_key((), init)
}

/// [`remember_saveable`], with a stable key for items whose order can change.
pub fn remember_saveable_with_key<K, F, T>(key: K, init: F) -> State<T>
where
    K: Hash,
    F: FnOnce() -> T,
    T: 'static,
{
    let saved = use_context::<SavedUnder>().map(|saved| saved.get().0);
    remember_saved_with_key(key, saved.as_ref(), init)
}

/// Keeps the saveable state of contents of which one shows at a time.
///
/// ## Examples
///
/// ```
/// use compost_ui::{compost, remember_saveable, remember_saveable_state_holder};
///
/// #[compost]
/// fn page() {
///     let visits = remember_saveable(|| 0);
///     visits.get();
/// }
///
/// #[compost]
/// fn pages(at: usize) {
///     remember_saveable_state_holder().provide(at, || {
///         page();
///     });
/// }
/// ```
#[derive(Clone, Copy, PartialEq)]
pub struct SaveableStateHolder(State<Contents>);

#[derive(Default)]
struct Contents(RefCell<HashMap<u64, Rc<SavedValues>>>);

/// Remembers a [`SaveableStateHolder`], whose own state is saveable too.
pub fn remember_saveable_state_holder() -> SaveableStateHolder {
    SaveableStateHolder(remember_saveable(Contents::default))
}

impl SaveableStateHolder {
    /// Builds the content of `at`. Content of another `at` that showed before leaves, with
    /// all it runs, and its saveable state comes back once that `at` is given again.
    pub fn provide<K: Hash, R>(self, at: K, content: impl FnOnce() -> R) -> R {
        let id = hash_components(&[&at]);
        let saved = self
            .0
            .read_untracked(|contents| contents.0.borrow_mut().entry(id).or_default().clone());
        key(at, || provide_context(SavedUnder(saved), content))
    }

    /// Forgets the state of `at`, whose content starts anew the next time it shows.
    pub fn remove_state<K: Hash>(self, at: K) {
        let id = hash_components(&[&at]);
        let removed = self
            .0
            .read_untracked(|contents| contents.0.borrow_mut().remove(&id));
        drop(removed);
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use super::*;
    use crate::{compost, launch_once, remember, testing::UiTest};

    type Kept = Rc<Cell<Option<(State<i32>, State<i32>)>>>;

    #[derive(Clone)]
    struct Probe {
        shown: Kept,
        running: Rc<()>,
    }

    impl PartialEq for Probe {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.shown, &other.shown)
        }
    }

    #[compost]
    fn page(probe: Probe) {
        let states = (remember_saveable(|| 0), remember(|| 0));
        probe.shown.set(Some(states));
        let running = probe.running.clone();
        launch_once(async move {
            std::future::pending::<()>().await;
            drop(running);
        });
    }

    #[compost]
    fn pages(at: State<i32>, probe: Probe) {
        remember_saveable_state_holder().provide(at.get(), || {
            page(probe);
        });
    }

    #[test]
    fn content_that_leaves_ends_and_comes_back_with_its_saveable_state() {
        let probe = Probe {
            shown: Rc::default(),
            running: Rc::new(()),
        };
        let ui = UiTest::new();
        let at = ui.state(0);
        let given = probe.clone();
        let mut ui = ui.content(move || {
            pages(at, given.clone());
        });
        ui.frames(2);
        let set = |ui: &mut UiTest<'_>, to| {
            let (saved, other) = probe.shown.get().unwrap();
            ui.run(|| {
                saved.set(to);
                other.set(to);
            });
        };
        let read = |ui: &mut UiTest<'_>| {
            let (saved, other) = probe.shown.get().unwrap();
            ui.run(|| (saved.get(), other.get()))
        };
        set(&mut ui, 7);
        let running = Rc::strong_count(&probe.running);
        ui.run(|| at.set(1));
        ui.frames(2);
        assert_eq!(read(&mut ui), (0, 0));
        assert_eq!(Rc::strong_count(&probe.running), running);
        ui.run(|| at.set(0));
        ui.frames(2);
        assert_eq!(read(&mut ui), (7, 0));
    }
}
