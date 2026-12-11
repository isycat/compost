use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use compost_ui::{
    MOUSE_POINTER_ID, PxPosition, ScrollDeltaUnit, ScrollEventContent, ScrollEventSource,
    headless::{HeadlessConfig, HeadlessRenderer, encode_png_rgba},
};

const WIDTH: u32 = 1778;
const HEIGHT: u32 = 1144;

fn visible_rows(scene: &HeadlessRenderer, names: &HashSet<&str>) -> Vec<(String, i64)> {
    let snapshot = scene.snapshot();
    let mut nodes = vec![&snapshot["root"]];
    let mut rows = Vec::new();
    while let Some(node) = nodes.pop() {
        if let Some(children) = node["children"].as_array() {
            nodes.extend(children);
        }
        let ax = &node["accessibility"];
        let bounds = &node["bounds"];
        let Some(name) = ax["label"].as_str().or_else(|| ax["value"].as_str()) else {
            continue;
        };
        let (Some(x), Some(y), Some(height)) = (
            bounds["x"].as_i64(),
            bounds["y"].as_i64(),
            bounds["height"].as_i64(),
        ) else {
            continue;
        };
        if ax["role"] == "Label"
            && names.contains(name)
            && ax["hidden"] != true
            && (10..=310).contains(&x)
            && (320..=1080).contains(&y)
            && height > 5
        {
            rows.push((name.to_owned(), y));
        }
    }
    rows.sort_by_key(|(_, top)| *top);
    rows
}

fn row_displacement(initial: &[(String, i64)], current: &[(String, i64)]) -> i64 {
    let mut deltas: Vec<_> = initial
        .iter()
        .filter_map(|(label, before)| {
            current
                .iter()
                .find(|(name, _)| name == label)
                .map(|(_, after)| before - after)
        })
        .collect();
    assert!(!deltas.is_empty(), "scroll frames must share visible rows");
    deltas.sort_unstable();
    deltas[deltas.len() / 2]
}

fn save(scene: &HeadlessRenderer, dir: &Path, name: &str) {
    let pixels = scene.read_pixels().unwrap();
    fs::write(dir.join(name), encode_png_rgba(WIDTH, HEIGHT, &pixels)).unwrap();
}

fn timed_frame(
    scene: &mut HeadlessRenderer,
    input: impl FnOnce(&mut HeadlessRenderer),
) -> (f64, f64) {
    scene.wait_for_gpu().unwrap();
    let start = Instant::now();
    input(scene);
    scene.step_frame();
    let submit = start.elapsed();
    scene.wait_for_gpu().unwrap();
    (
        submit.as_secs_f64() * 1000.0,
        start.elapsed().as_secs_f64() * 1000.0,
    )
}

fn main() {
    let record_work = std::env::args_os().any(|arg| arg == "--work");
    let dir = std::env::args_os()
        .skip(1)
        .find(|arg| !arg.to_string_lossy().starts_with('-'))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/tmp/poke-database-scroll")
        });
    let dir = dir.as_path();
    fs::create_dir_all(dir).unwrap();
    let names = include_str!("../assets/halp/database.tsv")
        .lines()
        .filter_map(|line| line.split('\t').nth(1))
        .collect();
    let mut scene = example_lib::workflow_entry_for(Some("poke"))
        .into_headless(HeadlessConfig {
            width: WIDTH,
            height: HEIGHT,
            scale_factor: 1.5,
            ..Default::default()
        })
        .unwrap();
    let adapter = scene.resource_snapshot().unwrap();
    eprintln!("GPU {} ({})", adapter["adapter"], adapter["backend"]);
    scene.render_frames(24);
    let point = PxPosition::from_f32_xy(220.0, 600.0);
    scene.pointer_move(MOUSE_POINTER_ID, PxPosition::from_f32_xy(218.0, 598.0));
    scene.step_frame();
    scene.pointer_move(MOUSE_POINTER_ID, point);
    scene.render_frames(24);
    let baseline = visible_rows(&scene, &names);
    let initial = baseline.first().expect("visible database result");
    println!("position\tinitial\t{}\t{}", initial.0, initial.1);
    save(&scene, dir, "compost-initial.png");
    for round in 0..3 {
        for direction in [1, -1] {
            for step in 0..12 {
                let (submit, complete) = timed_frame(&mut scene, |scene| {
                    scene.pointer_scroll_event(
                        MOUSE_POINTER_ID,
                        point,
                        ScrollEventContent {
                            delta_x: 0.0,
                            delta_y: -direction as f32,
                            unit: ScrollDeltaUnit::Line,
                            source: ScrollEventSource::Wheel,
                        },
                    );
                });
                println!("wheel\t{round}\t{direction}\t{step}\t{submit}\t{complete}");
                if record_work {
                    let work = scene.diagnostics();
                    println!(
                        "work\t{round}\t{direction}\t{step}\t{}\t{}\t{}\t{}\t{}\t{}",
                        work.measure_node_calls,
                        work.geometry_nodes_visited,
                        work.paint_nodes_recorded,
                        work.pointer_hit_test_candidates,
                        work.scene_nodes_updated,
                        work.accessibility_nodes_updated,
                    );
                }
            }
            for step in 0..8 {
                let (submit, complete) = timed_frame(&mut scene, |_| {});
                println!("tail\t{round}\t{direction}\t{step}\t{submit}\t{complete}");
            }
            scene.render_frames(28);
            let rows = visible_rows(&scene, &names);
            let settled = rows
                .first()
                .expect("visible database result after scrolling");
            let travel = row_displacement(&baseline, &rows);
            println!("travel\t{round}/{direction}\t{travel}");
            println!(
                "position\t{round}/{direction}\t{}\t{}",
                settled.0, settled.1
            );
            if direction == 1 {
                assert!(travel > 0, "Scroll did not move");
            }
            if round == 2 {
                save(
                    &scene,
                    dir,
                    if direction == 1 {
                        "compost-down.png"
                    } else {
                        "compost-return.png"
                    },
                );
            }
        }
    }
}
