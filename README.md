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

## Status

This is the initial import and rebrand. Windows, macOS, Linux, Android, iOS and WebAssembly/browser are first-class targets. Track verified coverage in [testing](docs/testing.md) and [the Compose assessment](docs/compose-parity.md). Imported crate version numbers serve as the initial development baseline. Compost releases are tracked in [CHANGELOG.md](CHANGELOG.md).

See [architecture](docs/architecture.md), the [roadmap](ROADMAP.md), [contributing](CONTRIBUTING.md) and [upstream provenance](UPSTREAM.md).

## License

Compost is available under the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE).

## Tessera credits

Compost began with the work of the Tessera contributors. Its initial reactive runtime, component builders, GPU renderer, and Material 3 control library came from the code they built. [Tessera project](https://github.com/tessera-ui/tessera) · [Pinned source revision](UPSTREAM.md) · [Copyright and attribution](NOTICE)

The original logo was designed by [@ktechhydle](https://github.com/ktechhydle).
