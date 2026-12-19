mod app;
#[cfg(all(target_family = "wasm", feature = "md3-diagnostics"))]
mod md3_diagnostics;
mod pages;
#[cfg(all(test, not(target_family = "wasm")))]
mod render_precision_tests;
pub mod res;

use compost_ui::EntryPoint;

const COMPOST_ICON: &[u8] = include_bytes!("../../assets/logo.svg");

#[cfg(target_family = "wasm")]
use compost_ui::renderer::WebConfig;
#[cfg(target_family = "wasm")]
use wasm_bindgen::{JsValue, prelude::wasm_bindgen};

#[compost_ui::entry]
pub fn run() -> EntryPoint {
    #[cfg(all(target_family = "wasm", feature = "md3-diagnostics"))]
    let entry = md3_diagnostics::entry();
    #[cfg(not(all(target_family = "wasm", feature = "md3-diagnostics")))]
    let entry = EntryPoint::new(app::app);
    configure_entry(entry)
        .package(res::i18n())
        .package(pages::FONTS)
        .package(pages::custom_shader::CustomShaderPackage)
}

fn configure_entry(entry: EntryPoint) -> EntryPoint {
    let mut config = res::application();
    config.sample_count = 4;
    config.window = config
        .window
        .with_initial_inner_size(compost_ui::Dp(1200.0), compost_ui::Dp(800.0));
    #[cfg(target_family = "wasm")]
    {
        config.web = WebConfig::default().with_canvas_id(env!("CARGO_CRATE_NAME"));
    }
    entry
        .config(config)
        .package(compost_components::ComponentsPackage)
}

#[cfg(all(target_family = "wasm", not(feature = "md3-diagnostics")))]
#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let entry = run();
    entry
        .run_web()
        .map_err(|err| JsValue::from_str(&err.to_string()))
}

#[cfg(all(target_family = "wasm", feature = "md3-diagnostics"))]
#[wasm_bindgen]
/// Starts the diagnostic application and returns observations bound to its lifetime.
pub fn md3_start_diagnostics() -> Result<md3_diagnostics::Md3Diagnostics, JsValue> {
    let entry = run();
    let observations = md3_diagnostics::Md3Diagnostics::bind(&entry);
    entry
        .run_web()
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    Ok(observations)
}

#[cfg(test)]
struct TestPipelines;

#[cfg(test)]
impl compost_ui::render::RenderModule for TestPipelines {
    fn register_pipelines(&self, context: &mut compost_ui::render::PipelineContext<'_>) {
        compost_components::pipelines::register_pipelines(context);
    }
}

#[cfg(test)]
use compost_ui::testing::{text_matches, visible_text};

#[cfg(test)]
fn has_label(node: &compost_ui::accesskit::Node, expected: &str) -> bool {
    compost_ui::testing::text_matches(node.label(), &res::I18N.text(expected))
}
