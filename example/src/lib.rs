mod app;
#[cfg(feature = "workflow-comparisons")]
#[doc(hidden)]
pub mod compose_workflows;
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
    configure_entry(entry, None)
        .package(res::i18n())
        .package(pages::FONTS)
        .package(pages::custom_shader::CustomShaderPackage)
}

#[cfg(feature = "workflow-comparisons")]
pub fn workflow_entry() -> EntryPoint {
    workflow_entry_for(compose_workflows::poke_windows::selected_app().as_deref())
}

#[cfg(feature = "workflow-comparisons")]
pub fn workflow_entry_for(app: Option<&str>) -> EntryPoint {
    let (entry, window) = match app {
        Some("poke") => (
            EntryPoint::new(compose_workflows::poke_window),
            Some("PokéHALP!"),
        ),
        Some("poke-tv") => (
            EntryPoint::new(compose_workflows::poke_tv_window),
            Some("PokéHALP! TV"),
        ),
        Some("dota") => (
            EntryPoint::new(compose_workflows::dota_window),
            Some("DotaHALP!"),
        ),
        _ => (EntryPoint::new(compose_workflows::comparisons), None),
    };
    configure_entry(entry, window).package(compose_workflows::PILL_FONTS)
}

fn configure_entry(entry: EntryPoint, _workflow_window: Option<&str>) -> EntryPoint {
    let mut config = res::application();
    config.sample_count = 4;
    config.window = config
        .window
        .with_initial_inner_size(compost_ui::Dp(1200.0), compost_ui::Dp(800.0));
    #[cfg(feature = "workflow-comparisons")]
    if let Some(title) = _workflow_window {
        use compost_ui::{Dp, renderer::DesktopOuterSize, winit::window::Theme};

        let rgba = match title {
            "PokéHALP!" | "PokéHALP! TV" => {
                include_bytes!("../assets/halp/poke-window-icon.rgba")
            }
            _ => include_bytes!("../assets/halp/dota-window-icon.rgba"),
        };
        let minimum = match title {
            "PokéHALP!" => [Dp(900.0), Dp(700.0)],
            "PokéHALP! TV" => [Dp(640.0), Dp(480.0)],
            _ => [Dp(800.0), Dp(800.0)],
        };
        let initial_size = match title {
            "PokéHALP! TV" => DesktopOuterSize::PrimaryWorkArea {
                target_pixels: [1924, 1410],
                logical_frame_allowance: [Dp(12.0), Dp(6.0)],
            },
            _ => DesktopOuterSize::Logical([Dp(1200.0), Dp(800.0)]),
        };
        config.window_title = title.to_string();
        config.window = config
            .window
            .with_window_frame(true)
            .with_theme(Theme::Dark)
            .with_initial_outer_size(initial_size)
            .with_minimum_outer_size(minimum[0], minimum[1]);
        config.window.icon =
            compost_ui::winit::window::Icon::from_rgba(rgba.to_vec(), 128, 128).ok();
    }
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
    #[cfg(feature = "workflow-comparisons")]
    let entry = workflow_entry();
    #[cfg(not(feature = "workflow-comparisons"))]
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
