# Compost Macros

The `compost_macros` crate provides procedural macros for the [Compost UI framework](../../README.md). It includes `#[compost]` plus entry/shard-related macros used by Compost crates.

## Usage

In an application depending on `compost-ui` and `compost-components`, define a
component and compose it under a theme:

```rust
use compost_components::md3::{text::text, theme::material_theme};
use compost_macros::compost;

#[compost]
fn greeting(name: String) {
    text(format!("Hello, {name}"));
}

#[compost]
fn app() {
    material_theme().child(|| greeting("Ada".into()));
}
```

Required values are passed at the component call. Optional properties use named
setters on the returned configuration handle.

## Child content

Save generated builder handles or pass them to helpers to configure components
from reusable functions.

Slots let a parent control where and when child content is shown.

## License

This project is licensed under the same terms as the main Compost framework. See [LICENSE-MIT](../../LICENSE-MIT) and [LICENSE-APACHE](../../LICENSE-APACHE) for details.
