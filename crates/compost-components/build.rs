fn main() {
    compost_build::build().expect("Failed to build Compost resources");
    if std::env::var("CARGO_CFG_TARGET_FAMILY").as_deref() == Ok("wasm") {
        write_web_fonts();
    }
}

fn write_web_fonts() {
    use std::{env, fs, path::PathBuf};

    println!("cargo:rerun-if-env-changed=COMPOST_WEB_FONT_FILES");
    let mut files = Vec::new();
    if let Some(paths) = env::var_os("COMPOST_WEB_FONT_FILES") {
        for path in env::split_paths(&paths) {
            let path = path.canonicalize().expect("resolve bundled web font");
            println!("cargo:rerun-if-changed={}", path.display());
            files.push(format!("include_bytes!({path:?}).as_slice()"));
        }
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("web_fonts.rs");
    fs::write(output, format!("&[{}]", files.join(",\n"))).unwrap();
}
