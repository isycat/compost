//! Files that are carried over the canvas in a browser.

use std::rc::Rc;

use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use web_sys::{DragEvent, HtmlCanvasElement};

use super::{DraggedFile, WindowFileDrag};
use crate::PxPosition;

type Heard = Closure<dyn Fn(DragEvent)>;

/// Hears the canvas's drag events until it is dropped.
pub(crate) struct WebFileDrag {
    canvas: HtmlCanvasElement,
    heard: [(&'static str, Heard); 4],
}

impl WebFileDrag {
    /// Tells `host` of files over `canvas`, and calls `wake` after each time.
    pub(crate) fn listen(
        canvas: HtmlCanvasElement,
        host: Rc<WindowFileDrag>,
        wake: impl Fn() + 'static,
    ) -> Self {
        let wake = Rc::new(wake);
        let hears = |tells: fn(&WindowFileDrag, &DragEvent)| {
            let (host, wake) = (host.clone(), wake.clone());
            Heard::new(move |event: DragEvent| {
                if !carries_files(&event) {
                    return;
                }
                // Otherwise the browser opens the file in place of the program.
                event.prevent_default();
                host.move_to(position(&event));
                tells(&host, &event);
                wake();
            })
        };
        let heard = [
            ("dragenter", hears(|host, _| host.enter())),
            ("dragover", hears(|_, _| ())),
            ("dragleave", hears(|host, _| host.leave())),
            (
                "drop",
                hears(|host, event| {
                    let files = files_of(event);
                    if files.is_empty() {
                        host.leave();
                    }
                    files.into_iter().for_each(|file| host.drop_file(file));
                }),
            ),
        ];
        for (name, heard) in &heard {
            let _ = canvas.add_event_listener_with_callback(name, heard.as_ref().unchecked_ref());
        }
        Self { canvas, heard }
    }
}

impl Drop for WebFileDrag {
    fn drop(&mut self) {
        for (name, heard) in &self.heard {
            let heard = heard.as_ref().unchecked_ref();
            let _ = self
                .canvas
                .remove_event_listener_with_callback(name, heard);
        }
    }
}

fn position(event: &DragEvent) -> PxPosition {
    let density = web_sys::window().map_or(1.0, |window| window.device_pixel_ratio());
    PxPosition::from_f64_arr2([
        f64::from(event.offset_x()) * density,
        f64::from(event.offset_y()) * density,
    ])
}

fn carries_files(event: &DragEvent) -> bool {
    let kinds = event.data_transfer().map(|carried| carried.types());
    kinds.is_some_and(|kinds| kinds.includes(&JsValue::from_str("Files"), 0))
}

fn files_of(event: &DragEvent) -> Vec<DraggedFile> {
    let Some(files) = event.data_transfer().and_then(|carried| carried.files()) else {
        return Vec::new();
    };
    (0..files.length())
        .filter_map(|at| files.get(at))
        .map(|file| DraggedFile {
            name: file.name(),
            path: None,
            handle: Some(file),
        })
        .collect()
}
