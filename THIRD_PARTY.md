# Imported source provenance

The Tessera import is recorded in [UPSTREAM.md](UPSTREAM.md). The root [NOTICE](NOTICE), [MIT license](LICENSE-MIT), and [Apache-2.0 license](LICENSE-APACHE) preserve the applicable source attribution. Individual files and bundled assets may carry additional notices.

| Upstream source | Pinned revision | Original source path | Compost path | License and changes |
|---|---|---|---|---|
| [Tessera](https://github.com/tessera-ui/tessera) | `e313bc2ab9afb8edbfae2e885931bb4d18bb0877` | `tessera-ui/`, `crates/tessera-*/`, `crates/cargo-tessera/`, `example/`, build scripts and documentation | `compost-ui/`, `crates/compost-*/`, `crates/cargo-compost/`, `example/`, corresponding root paths | MIT OR Apache-2.0. Project, crate, API, CLI and template branding changed. See Git history for subsequent changes. |
| [AccessKit fork](https://github.com/tessera-ui/tessera-accesskit) | `e0939c70cb93e30407f0ab2d412ad92acfba688f` | Repository root | [crates/compost-accesskit](crates/compost-accesskit) | MIT OR Apache-2.0. Chromium-derived material retains its accompanying license. Vendored and renamed the fork-owned adapters. |
| [Android Activity fork](https://github.com/tessera-ui/tessera-android-activity) | `55e62a0cbc8db38567387f0775c0ee020f479bf5` | Repository root | [crates/compost-android-activity](crates/compost-android-activity) | MIT OR Apache-2.0. Vendored and renamed the package. |
| [Cosmic Text fork](https://github.com/tessera-ui/tessera-cosmic-text) | `8ca790a5b5b5ceed8b94c00b9eace2de62899617` | Repository root | [crates/compost-cosmic-text](crates/compost-cosmic-text) | MIT OR Apache-2.0. Vendored and renamed the package. The local font matcher shares variable weight axis ranges between requests. Downloaded CSS faces retain their declared Unicode ranges during shaping. Paragraphs can position cached visual lines using an explicit height and baseline. Test fixtures use their original payloads and retain their accompanying notices. |
| [Glyphon fork](https://github.com/tessera-ui/tessera-glyphon) | `4b8fb62e1c6336ba812fcc0e7a0525510d9b205f` | Repository root | [crates/compost-glyphon](crates/compost-glyphon) | MIT OR Apache-2.0 OR Zlib. Vendored and renamed the package. |
| [Winit fork](https://github.com/tessera-ui/tessera-winit) | `450eaff11aaee89b9e91a70853908e968b1f9e88` | Repository root | [crates/compost-winit](crates/compost-winit) | Apache-2.0. Vendored and renamed the package. |

Cranpose, Cranpose IDEA, FerroUI, and Compose source samples are tracked in [UPSTREAM.md](UPSTREAM.md). No source from those samples was imported in the initial review.

The [HALP comparison assets](example/assets/halp) include DotaHALP! hero portraits
from `app/src/main/resources/heroes`, PokéHALP! icons and sprites from
`app/src/main/resources`, and Pokémon sprites from the application's local
PokeAPI sprite cache. The application revisions are recorded in
[the workflow comparison notes](docs/testing.md#compose-application-workflows).
The artwork retains its respective rights holders.

Each standalone HALP workflow window uses its application's
`app/icons/app-icon-128.png`, stored as decoded RGBA in the comparison assets.

The comparison gallery bundles Barlow Semi Condensed SemiBold from the Barlow Project under the [SIL Open Font License](example/assets/halp/fonts/OFL.txt).

The fractional rounded-rectangle shader adapts the corner coverage calculation
from Skia's Ganesh renderer at the Skiko 0.9.4.2 revision. Compost evaluates
the coverage directly on its existing shape quad. See the [original source](https://github.com/JetBrains/skia/blob/a00c390e98/src/gpu/ganesh/ops/FillRRectOp.cpp)
and [BSD license](crates/compost-components/src/pipelines/shape/shape-shadow.LICENSE).

The Windows browser grayscale text scaler in `crates/compost-windows-glyf` derives its TrueType glyph loader, interpreter, metrics and path conversion from [Fontations skrifa 0.44.0](https://github.com/googlefonts/fontations/tree/b373cdbc6043a791fb23b3e0f413649458f5e63a/skrifa). Compost adapts its horizontal hinting to the Windows grayscale grid. The source is available under the [MIT](crates/compost-windows-glyf/LICENSE-MIT) or [Apache 2.0](crates/compost-windows-glyf/LICENSE-APACHE) license.
