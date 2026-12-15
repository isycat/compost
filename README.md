# Compost

Compost is a native, reactive UI framework for Rust, derived from [Tessera](UPSTREAM.md). Its benchmark is Compose Multiplatform. Components use ordinary Rust functions, fluent builders, observable state and a shared GPU renderer.

**Material 3 is the default design system.** The framework supplies Material controls, theme tokens and interaction states. Applications can tune typography, spacing and visual density for their window sizes and input modes while honoring accessibility settings. Material 3 Expressive coverage is tracked in the roadmap.

Coming from Kotlin? [From Compose to Compost](docs/compose-to-compost.md) pairs Compose Multiplatform and Rust examples, starting with a runnable Material counter and an interaction test.

## Try it from source

```sh
cargo check --workspace --locked
cargo run --locked -p example
cargo compost-ui --help
```

The example is a component gallery and framework test fixture. Compose your own components with `#[compost]`, `remember` and typed child slots. See the [example source](example/src/app.rs), the [application authoring guide](crates/cargo-compost/skills/compost-good-taste/SKILL.md), and the [CLI guide](crates/cargo-compost/README.md).

To scaffold an application against this checkout, run `cargo compost-ui new ../my-app --template basic --framework-path .` from the framework root.

## Visual parity with Compose

Each row shows the same application state rendered by Compose and Compost. Select either screenshot to enlarge it.

| Compose | Compost |
| :---: | :---: |
| [![Compose screenshot](docs/images/parity/comparison-1-compose.png)](docs/images/parity/comparison-1-compose.png) | [![Compost screenshot](docs/images/parity/comparison-1-compost.png)](docs/images/parity/comparison-1-compost.png) |

| Compose | Compost |
| :---: | :---: |
| [![Compose screenshot](docs/images/parity/comparison-2-compose.png)](docs/images/parity/comparison-2-compose.png) | [![Compost screenshot](docs/images/parity/comparison-2-compost.png)](docs/images/parity/comparison-2-compost.png) |

| Compose | Compost |
| :---: | :---: |
| [![Compose screenshot](docs/images/parity/comparison-3-compose.png)](docs/images/parity/comparison-3-compose.png) | [![Compost screenshot](docs/images/parity/comparison-3-compost.png)](docs/images/parity/comparison-3-compost.png) |

| Compose | Compost |
| :---: | :---: |
| [![Compose screenshot](docs/images/parity/comparison-4-compose.png)](docs/images/parity/comparison-4-compose.png) | [![Compost screenshot](docs/images/parity/comparison-4-compost.png)](docs/images/parity/comparison-4-compost.png) |

Across these four screens, 99.63–99.79% of pixels match exactly at the original 1779 × 1145 resolution (Compose Desktop Direct3D and Compost WebGPU, build `0c3db43611`). [Parity checks and measurement methods](docs/compose-parity.md)

### A slider that updates its own readout

In the settings screen, dragging a weight slider changes the number at the right of its label. Both implementations lay out the label and current value in a row, give the slider the full width below it, and draw the description in the theme’s secondary text color. Compose passes the new value to the caller. The Rust port updates the shared weight state and then calls the optional change handler.

<table>
<tr><th>Compose · Kotlin</th><th>Compost · Rust</th></tr>
<tr><td valign="top">

```kotlin
Column {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement =
            Arrangement.SpaceBetween,
        verticalAlignment =
            Alignment.CenterVertically
    ) {
        Text(
            label,
            style = MaterialTheme.typography
                .bodyMedium
        )
        Text(
            "%.2f".format(value),
            style = MaterialTheme.typography
                .bodySmall
        )
    }

    Slider(
        value = value,
        onValueChange = onValueChange,
        valueRange = range,
        modifier = Modifier.fillMaxWidth()
    )

    Text(
        text = description,
        style = MaterialTheme.typography
            .bodySmall,
        color = MaterialTheme.colorScheme
            .onSurfaceVariant
    )
}
```

</td><td valign="top">

```rust
column().children(move || {
    let caption = label.clone();
    row()
        .modifier(Modifier::new().fill_max_width())
        .main_axis_alignment(
            MainAxisAlignment::SpaceBetween
        )
        .cross_axis_alignment(
            CrossAxisAlignment::Center
        )
        .children(move || {
            text(caption.clone()).style(material.with(
                |t| t.typography.body_medium.clone()
            ));
            dota_weight_value(weight);
        });

    slider(weight)
        .value_range(0.0..=maximum)
        .modifier(Modifier::new().fill_max_width())
        .accessibility_label(label.clone())
        .on_change(move |next| {
            weight.set(next);
            if let Some(changed) = on_weight_changed {
                changed.call();
            }
        });

    text(description.clone())
        .style(material.with(
            |t| t.typography.body_small.clone()
        ))
        .color(material.with(
            |t| t.color_scheme.on_surface_variant
        ));
});
```

</td></tr>
</table>

The Rust readout, `dota_weight_value`, reads `weight.get()` and formats it to two decimal places. [Kotlin component](docs/compose-parity.md#slider-source) · [Rust component and readout](example/src/compose_workflows.rs#L4928-L4972)

Building the comparison apps with `workflow-comparisons` requires the local reference assets. The standalone Material gallery builds without it.

## Status

This is the initial import and rebrand. Windows, macOS, Linux, Android, iOS and WebAssembly/browser are first-class targets. Track verified coverage in [testing](docs/testing.md) and [the Compose assessment](docs/compose-parity.md). Compost releases are tracked in [CHANGELOG.md](CHANGELOG.md).

See [architecture](docs/architecture.md), the [roadmap](ROADMAP.md), [contributing](CONTRIBUTING.md) and [upstream provenance](UPSTREAM.md).

## License

Compost is available under the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE).

## Project origin

Compost is based on [Tessera](https://github.com/tessera-ui/tessera). [Pinned source revision](UPSTREAM.md)

The current icon is “Compostable” by Luca Reghellin, from Noun Project, cropped and recolored for Compost. [Original icon](https://thenounproject.com/icon/compostable-107010/) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)
