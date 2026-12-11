# Compost

Compost is a native, reactive UI framework for Rust, derived from [Tessera](UPSTREAM.md). Its benchmark is Compose Multiplatform. Components use ordinary Rust functions, fluent builders, observable state and a shared GPU renderer.

**Material 3 is the default design system.** The framework supplies Material controls, theme tokens and interaction states. Applications can tune typography, spacing and visual density for their window sizes and input modes while honoring accessibility settings. Material 3 Expressive coverage is tracked in the roadmap.

## Try it from source

```sh
cargo check --workspace --locked
cargo run --locked -p example
cargo compost --help
```

The example is a component gallery and framework test fixture. Compose your own components with `#[compost]`, `remember` and typed child slots. See the [example source](example/src/app.rs), the [application authoring guide](crates/cargo-compost/skills/compost-good-taste/SKILL.md), and the [CLI guide](crates/cargo-compost/README.md).

To scaffold an application against this checkout, run `cargo compost new ../my-app --template basic --framework-path .` from the framework root.

## Visual parity with Compose

These examples port Kotlin Compose screens to ordinary Rust. They preserve the control hierarchy, modifier order and state changes from the Kotlin source. The DotaHALP draft heading sets its height before applying padding. In PokéHALP, pressing the active category again clears the open detail before updating the selection.

<table>
<tr><th>Compose Multiplatform · Kotlin</th><th>Compost · Rust</th></tr>
<tr><td>

```kotlin
Modifier
    .height(32.dp)
    .padding(vertical = 4.dp, horizontal = 8.dp)
```

</td><td>

```rust
Modifier::new()
    .height(Dp(32.))
    .padding_symmetric(Dp(8.), Dp(4.))
```

</td></tr>
<tr><td>

```kotlin
onOptionSelected = {
    if (it == state.category) state.clearSelection()
    state.category = it
}
```

</td><td>

```rust
move |index| {
    if category.get() == index {
        database.history.with_mut(Vec::clear);
    }
    category.set_if_changed(index);
}
```

</td></tr>
</table>

[Kotlin draft heading](https://github.com/isycat/dota-halp/blob/e3a975f9741e54d1295289c6d176bc3655286026/app/src/main/kotlin/com/isycat/dotahalp/ui/DraftTab.kt#L239-L254) · [Kotlin category selection](https://github.com/isycat/poke-halp/blob/94322f427793cbc9f085cbbf5954e1b754c15e7b/app/src/main/kotlin/com/isycat/pokehalp/ui/DatabaseTab.kt#L314-L321) · [Rust UI source](example/src/compose_workflows.rs)

Each pair shows **Compose on the left and Compost on the right**, using the same data and selection.

Building the HALP ports with `workflow-comparisons` requires the local reference bundle in `example/assets/halp/`. The standalone Material gallery builds without it.

| PokéHALP! | DotaHALP |
| --- | --- |
| **Database** ![PokéHALP! Database in Compose and Compost](docs/images/parity/poke-database.png) | **Draft** ![DotaHALP Draft in Compose and Compost](docs/images/parity/dota-draft.png) |
| **Teams** ![PokéHALP! Teams in Compose and Compost](docs/images/parity/poke-teams.png) | **Settings** ![DotaHALP Settings in Compose and Compost](docs/images/parity/dota-settings.png) |

Across these four screens, 99.63–99.79% of pixels match exactly at the original 1779 × 1145 resolution (Compose Desktop Direct3D and Compost WebGPU, build `0c3db43611`). [Parity checks and measurement methods](docs/compose-parity.md)

## Status

This is the initial import and rebrand. Windows, macOS, Linux, Android, iOS and WebAssembly/browser are first-class targets. Track verified coverage in [testing](docs/testing.md) and [the Compose assessment](docs/compose-parity.md). Imported crate version numbers serve as the initial development baseline. Compost releases are tracked in [CHANGELOG.md](CHANGELOG.md).

See [architecture](docs/architecture.md), the [roadmap](ROADMAP.md), [contributing](CONTRIBUTING.md) and [upstream provenance](UPSTREAM.md).

## License

Compost is available under the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE).

## Tessera credits

Compost began with the work of the Tessera contributors. Its initial reactive runtime, component builders, GPU renderer, and Material 3 control library came from the code they built. [Tessera project](https://github.com/tessera-ui/tessera) · [Pinned source revision](UPSTREAM.md) · [Copyright and attribution](NOTICE)

The original logo was designed by [@ktechhydle](https://github.com/ktechhydle).

The current icon is “Compostable” by Luca Reghellin, from Noun Project, cropped and recolored for Compost. [Original icon](https://thenounproject.com/icon/compostable-107010/) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)
