# compost-ui

The core runtime for Compost, a reactive, declarative Rust UI framework based on Tessera. This crate provides composition, layout, input, accessibility and GPU rendering.

Add it to a Rust project with `cargo add compost-ui@0.1.0`. A minimal desktop program opens an empty window:

```rust
use compost_ui::EntryPoint;

fn main() {
    EntryPoint::new(|| ()).run_desktop().expect("open window");
}
```

[API documentation](https://docs.rs/compost-ui)
