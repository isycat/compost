//! Files that the system's file manager carries over the window.

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use rustc_hash::FxHashSet as HashSet;

use crate::{CallbackWith, Modifier, PxPosition};

#[cfg(target_family = "wasm")]
pub(crate) mod web;

/// A file that is carried over the window.
#[derive(Clone, Debug, PartialEq)]
pub struct DraggedFile {
    /// Its name.
    pub name: String,
    /// Where it lies on this computer. A browser does not tell.
    pub path: Option<PathBuf>,
    /// In a browser, the browser's own `File`.
    #[cfg(target_family = "wasm")]
    pub handle: Option<web_sys::File>,
}

impl From<PathBuf> for DraggedFile {
    fn from(path: PathBuf) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        Self {
            name: name.to_string_lossy().into_owned(),
            path: Some(path),
            #[cfg(target_family = "wasm")]
            handle: None,
        }
    }
}

/// One step of files being carried over the window, as a target hears it.
#[derive(Clone, Debug, PartialEq)]
pub struct FileDrag {
    /// What happened.
    pub step: FileDragStep,
    /// The files carried, or those let go. A browser names none until they are let go.
    pub files: Rc<[DraggedFile]>,
}

/// What happened to files that are carried over the window.
///
/// Every target hears [`Started`](Self::Started) and [`Ended`](Self::Ended). The rest goes only to the
/// innermost target under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FileDragStep {
    /// Files came over the window, or the target appeared while they were over it.
    Started,
    /// The pointer came onto this target.
    Entered,
    /// The pointer moved on this target, to this place in it.
    Moved(PxPosition),
    /// The pointer left this target, or went onto a target within it.
    Exited,
    /// The files were let go on this target, at this place in it.
    Dropped(PxPosition),
    /// The files left the window or were let go somewhere in it.
    Ended,
}

pub(crate) trait FileDropModifierNode: std::any::Any {
    fn on_file_drag(&self, drag: FileDrag);
}

struct FileDropTarget(CallbackWith<FileDrag>);

impl FileDropModifierNode for FileDropTarget {
    fn on_file_drag(&self, drag: FileDrag) {
        self.0.call(drag);
    }
}

/// Takes files from the system's file manager.
pub trait FileDropModifierExt {
    /// Hears files being carried over this and let go on it.
    ///
    /// Windows, macOS, X11 and browsers report them. Other hosts never do.
    fn file_drop_target(self, on_drag: impl Into<CallbackWith<FileDrag>>) -> Modifier;
}

impl FileDropModifierExt for Modifier {
    fn file_drop_target(self, on_drag: impl Into<CallbackWith<FileDrag>>) -> Modifier {
        self.push_file_drop(FileDropTarget(on_drag.into()))
    }
}

/// What the window's host told since the last frame, and the drag it belongs to.
#[derive(Default)]
pub(crate) struct WindowFileDrag(RefCell<Told>);

#[derive(Default)]
pub(crate) struct Told {
    entered: bool,
    hovered: Vec<DraggedFile>,
    dropped: Vec<DraggedFile>,
    position: Option<PxPosition>,
    left: bool,
    pub(crate) session: Option<FileDragSession>,
}

/// Files over the window, and which targets know of them, by their instance keys.
#[derive(Default)]
pub(crate) struct FileDragSession {
    pub(crate) files: Rc<[DraggedFile]>,
    pub(crate) knowing: HashSet<u64>,
    pub(crate) over: Option<u64>,
    pub(crate) last: Option<PxPosition>,
}

/// What a frame does with the drag.
pub(crate) struct FileDragFrame {
    pub(crate) session: FileDragSession,
    pub(crate) position: Option<PxPosition>,
    pub(crate) dropped: Option<Rc<[DraggedFile]>>,
    pub(crate) ends: bool,
}

impl WindowFileDrag {
    pub(crate) fn hover(&self, file: PathBuf) {
        self.0.borrow_mut().hovered.push(file.into());
    }

    /// Files came that the host does not name yet.
    #[cfg(any(target_family = "wasm", test))]
    pub(crate) fn enter(&self) {
        self.0.borrow_mut().entered = true;
    }

    pub(crate) fn move_to(&self, position: PxPosition) {
        self.0.borrow_mut().position = Some(position);
    }

    pub(crate) fn drop_file(&self, file: impl Into<DraggedFile>) {
        self.0.borrow_mut().dropped.push(file.into());
    }

    pub(crate) fn leave(&self) {
        self.0.borrow_mut().left = true;
    }

    /// Takes what this frame has to tell, or `None` while nothing is carried.
    pub(crate) fn begin(&self) -> Option<FileDragFrame> {
        let mut told = self.0.borrow_mut();
        let entered = std::mem::take(&mut told.entered);
        let hovered = std::mem::take(&mut told.hovered);
        let dropped = std::mem::take(&mut told.dropped);
        let left = std::mem::take(&mut told.left);
        let mut session = told.session.take();
        if session.is_none() && (entered || !(hovered.is_empty() && dropped.is_empty())) {
            session = Some(FileDragSession::default());
        }
        let Some(mut session) = session else {
            if left {
                told.position = None;
            }
            return None;
        };
        if !hovered.is_empty() {
            session.files = session.files.iter().cloned().chain(hovered).collect();
        }
        let ends = left || !dropped.is_empty();
        let position = told.position;
        if ends {
            told.position = None;
        }
        Some(FileDragFrame {
            session,
            position,
            dropped: (!dropped.is_empty()).then(|| dropped.into()),
            ends,
        })
    }

    pub(crate) fn keep(&self, session: FileDragSession) {
        self.0.borrow_mut().session = Some(session);
    }
}

pub(crate) fn window_file_drag() -> Rc<WindowFileDrag> {
    crate::local_runtime_resource::<WindowFileDrag>()
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use std::path::Path;

    use crate::{
        ComputedData, Constraint, LayoutPolicy, LayoutResult, Px, State, compost,
        layout::{MeasureScope, Stack, layout},
        remember,
        testing::{TestProbe, UiTest},
    };

    use super::*;

    /// A square, with whatever is in it at its corner.
    #[derive(Clone, PartialEq)]
    struct Square(i32);

    impl LayoutPolicy for Square {
        fn measure(
            &self,
            scope: &mut MeasureScope<'_>,
        ) -> Result<LayoutResult, crate::MeasurementError> {
            let side = Px(self.0);
            let mut result = LayoutResult::new(ComputedData {
                width: side,
                height: side,
            });
            for child in scope.children() {
                child.measure(scope, &Constraint::NONE)?;
                result.place_child(child, PxPosition::ZERO);
            }
            Ok(result)
        }
    }

    type Name = std::borrow::Cow<'static, str>;

    type Heard = TestProbe<Vec<(Name, FileDragStep, usize)>>;

    #[compost]
    fn target(
        #[prop(into)] name: Name,
        side: i32,
        heard: Heard,
        content: Option<crate::RenderSlot>,
    ) {
        let hears = CallbackWith::new(move |drag: FileDrag| {
            heard.with_mut(|heard| heard.push((name.clone(), drag.step, drag.files.len())));
        });
        layout(Square(side))
            .modifier(Modifier::new().file_drop_target(hears))
            .child(content.unwrap_or_else(crate::RenderSlot::empty));
    }

    #[compost]
    fn targets(heard: Heard, late: TestProbe<Option<State<bool>>>) {
        let shows = remember(|| false);
        late.with_mut(|late| *late = Some(shows));
        layout(Stack).child(move || {
            let inner = heard.clone();
            target("outer", 100, heard.clone()).content(move || {
                target("inner", 40, inner.clone());
                if shows.get() {
                    target("late", 10, inner.clone());
                }
            });
        });
    }

    #[test]
    fn the_innermost_target_under_the_pointer_takes_the_files() {
        use FileDragStep::{Dropped, Ended, Entered, Exited, Moved, Started};
        let (heard, late) = (Heard::default(), TestProbe::default());
        let probes = (heard.clone(), late.clone());
        let mut ui = UiTest::new()
            .viewport(200, 200)
            .content(move || targets(probes.0.clone(), probes.1.clone()));
        ui.frame();
        let at = |x, y| PxPosition::from_f32_xy(x, y);
        let told = |heard: &Heard| -> Vec<(&'static str, FileDragStep, usize)> {
            let told = heard.with_mut(std::mem::take).into_iter();
            told.map(|(name, step, files)| {
                let Name::Borrowed(name) = name else {
                    unreachable!("named by the test")
                };
                (name, step, files)
            })
            .collect()
        };

        ui.files_over(&[Path::new("a.step"), Path::new("b.step")], at(80.0, 80.0));
        ui.frame();
        let first = told(&heard);
        assert!(first.contains(&("outer", Started, 2)) && first.contains(&("inner", Started, 2)));
        assert_eq!(
            first[2..],
            [("outer", Entered, 2), ("outer", Moved(at(80.0, 80.0)), 2)]
        );

        ui.files_over(&[], at(20.0, 30.0));
        ui.frame();
        assert_eq!(
            told(&heard),
            [
                ("outer", Exited, 2),
                ("inner", Entered, 2),
                ("inner", Moved(at(20.0, 30.0)), 2)
            ]
        );

        late.with_mut(|late| late.expect("built")).set(true);
        ui.frame();
        ui.frame();
        assert_eq!(told(&heard)[0], ("late", Started, 2));

        ui.files_over(&[], at(30.0, 30.0));
        ui.drop_files(&[Path::new("a.step")]);
        ui.frame();
        let last = told(&heard);
        assert_eq!(
            last[..2],
            [
                ("inner", Moved(at(30.0, 30.0)), 2),
                ("inner", Dropped(at(30.0, 30.0)), 1)
            ]
        );
        assert_eq!(last.iter().filter(|told| told.1 == Ended).count(), 3);

        ui.files_over(&[Path::new("c.png")], at(150.0, 150.0));
        ui.frame();
        ui.files_left();
        ui.frame();
        let away = told(&heard);
        assert!(away.iter().all(|told| matches!(told.1, Started | Ended)));
        assert_eq!(away.len(), 6);
        ui.frame();
        assert!(told(&heard).is_empty());

        // A browser names files only as they are let go.
        ui.unnamed_files_over(at(80.0, 80.0));
        ui.frame();
        assert!(told(&heard).contains(&("outer", Entered, 0)));
        ui.drop_files(&[Path::new("a.step")]);
        ui.frame();
        assert_eq!(told(&heard)[0], ("outer", Dropped(at(80.0, 80.0)), 1));
    }
}
