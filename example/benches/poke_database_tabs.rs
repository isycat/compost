use std::time::Instant;

use compost_ui::{
    MOUSE_POINTER_ID, PressKeyEventType, PxPosition,
    accesskit::Role,
    headless::{HeadlessConfig, HeadlessRenderer},
};

fn tab_center(scene: &HeadlessRenderer, index: usize) -> PxPosition {
    let update = scene.accessibility_snapshot().unwrap();
    let mut tabs: Vec<_> = update
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Tab && !node.is_hidden())
        .filter_map(|(_, node)| node.bounds())
        .collect();
    tabs.sort_by(|a, b| a.y0.total_cmp(&b.y0).then(a.x0.total_cmp(&b.x0)));
    let bounds = tabs[index];
    PxPosition::from_f64_arr2([(bounds.x0 + bounds.x1) * 0.5, (bounds.y0 + bounds.y1) * 0.5])
}

fn main() {
    let mut scene = example_lib::workflow_entry_for(Some("poke"))
        .into_headless(HeadlessConfig {
            width: 1778,
            height: 1144,
            scale_factor: 1.5,
            ..Default::default()
        })
        .unwrap();
    scene.render_frames(24);
    let adapter = scene.resource_snapshot().unwrap();
    eprintln!("GPU {} ({})", adapter["adapter"], adapter["backend"]);
    for visit in 0..25 {
        for (index, destination, marker) in [
            (2, "Settings", "Launch PokéHALP! TV"),
            (0, "Database", "Abomasnow"),
        ] {
            let point = tab_center(&scene, index);
            scene.pointer_move(MOUSE_POINTER_ID, point);
            scene.step_frame();
            scene.pointer_press(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            scene.step_frame();
            scene.wait_for_gpu().unwrap();
            let start = Instant::now();
            scene.pointer_release(MOUSE_POINTER_ID, point, PressKeyEventType::Left);
            scene.step_frame();
            let submitted = start.elapsed().as_secs_f64() * 1000.0;
            scene.wait_for_gpu().unwrap();
            let completed = start.elapsed().as_secs_f64() * 1000.0;
            let update = scene.accessibility_snapshot().unwrap();
            assert!(
                update.nodes.iter().any(|(_, node)| {
                    !node.is_hidden() && [node.label(), node.value()].contains(&Some(marker))
                }),
                "missing {marker} on {destination}"
            );
            println!("fence\t{destination}\t{visit}\t{submitted}\t{completed}");
            scene.render_frames(24);
        }
    }
}
