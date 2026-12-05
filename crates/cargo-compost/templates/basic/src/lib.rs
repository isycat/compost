mod app;
pub mod res;

use compost_ui::{EntryPoint, renderer::CompostConfig};

use app::app;

#[cfg(target_family = "wasm")]
use compost_ui::renderer::WebConfig;
#[cfg(target_family = "wasm")]
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

#[compost_ui::entry]
pub fn run() -> EntryPoint {
    EntryPoint::new(app)
        .config(CompostConfig {
            #[cfg(target_family = "wasm")]
            web: WebConfig::default().with_canvas_id(env!("CARGO_CRATE_NAME")),
            ..res::application()
        })
        .package(compost_components::ComponentsPackage)
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    run()
        .run_web()
        .map_err(|err| JsValue::from_str(&err.to_string()))
}
