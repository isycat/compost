use compost_components::pipelines::cpu::SoftwareRenderer;
use compost_ui::{
    headless::{HeadlessConfig, HeadlessRenderer},
    render::{CpuRenderer, RenderGraph},
};

struct CheckedCpu(SoftwareRenderer);

impl CpuRenderer for CheckedCpu {
    fn render(&mut self, graph: &RenderGraph, width: u32, height: u32) -> Result<(), String> {
        self.0
            .render(graph, width, height)
            .expect("CPU benchmark requires a complete frame");
        Ok(())
    }

    fn pixels(&self) -> &[u8] {
        self.0.pixels()
    }
}

pub fn database(config: HeadlessConfig) -> HeadlessRenderer {
    let entry = example_lib::workflow_entry_for(Some("poke"));
    if std::env::args_os().any(|arg| arg == "--cpu") {
        let scene = entry.into_cpu_headless(config, CheckedCpu(SoftwareRenderer::default()));
        assert_eq!(scene.resource_snapshot().unwrap()["backend"], "Cpu");
        eprintln!("CPU Compost software rasterizer");
        scene
    } else {
        let scene = entry.into_headless(config).unwrap();
        let adapter = scene.resource_snapshot().unwrap();
        eprintln!("GPU {} ({})", adapter["adapter"], adapter["backend"]);
        scene
    }
}
