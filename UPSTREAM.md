# Upstream provenance

| Field | Value |
|---|---|
| Repository | https://github.com/tessera-ui/tessera |
| Branch | `main` |
| Original import revision | `e313bc2ab9afb8edbfae2e885931bb4d18bb0877` |
| Upstream core version | `tessera-ui 4.0.0` |
| License | MIT OR Apache-2.0 |
| Import date | 2026-12-05 |
| Latest reviewed revision | `e313bc2ab9afb8edbfae2e885931bb4d18bb0877` |

The initial local commit vendors the upstream source and its pinned dependencies into Compost's independent history. See [NOTICE](NOTICE) and the license files in each imported source tree.

| Vendored source | Upstream revision |
|---|---|
| [AccessKit](https://github.com/tessera-ui/tessera-accesskit) | `e0939c70cb93e30407f0ab2d412ad92acfba688f` |
| [Android Activity](https://github.com/tessera-ui/tessera-android-activity) | `55e62a0cbc8db38567387f0775c0ee020f479bf5` |
| [Cosmic Text](https://github.com/tessera-ui/tessera-cosmic-text) | `8ca790a5b5b5ceed8b94c00b9eace2de62899617` |
| [Glyphon](https://github.com/tessera-ui/tessera-glyphon) | `4b8fb62e1c6336ba812fcc0e7a0525510d9b205f` |
| [Fontations, skrifa 0.44.0 TrueType interpreter](https://github.com/googlefonts/fontations/tree/b373cdbc6043a791fb23b3e0f413649458f5e63a/skrifa/src/outline/glyf) | `b373cdbc6043a791fb23b3e0f413649458f5e63a` |
| [Winit](https://github.com/tessera-ui/tessera-winit) | `450eaff11aaee89b9e91a70853908e968b1f9e88` |

See [third-party source provenance](THIRD_PARTY.md) for path mappings and licenses.

## Research and benchmark sources

The following branches and revisions were registered and sampled on 2026-12-06. These pins identify the initial samples. A complete review remains open for each source. Compose Multiplatform 1.10 and the web 1.9 release notes informed the initial [parity assessment](docs/compose-parity.md).

| Repository | Branch | Initial inspected revision | Role | License |
|---|---|---|---|---|
| [Cranpose](https://github.com/samoylenkodmitry/Cranpose) | `main` | `ed11eeea4d8a431af6a8aa1bd52e5cf4170f553d` | Subsystem acquisition candidates | Apache-2.0 OR MIT |
| [Cranpose IDEA](https://github.com/samoylenkodmitry/cranpose-idea) | `main` | `410e45ffb61b4bbf8b648d9b93cec6c2837c9f3e` | IDE integration and hot reload research | Apache-2.0 |
| [FerroUI](https://github.com/wieslawsoltes/FerroUI) | `main` | `30702f7a19d7579bd23b315c1e217128e43d0730` | Supplementary rendering, platform and component research | MIT workspace |
| [Compose Multiplatform](https://github.com/JetBrains/compose-multiplatform) | `master` | `efaaa127cd3dcbc1c684cbadb8be32bae5f3c905` | Sole framework benchmark | Apache-2.0 |
| [AndroidX Compose](https://github.com/androidx/androidx) | `androidx-main` | `f40868662ced629bbdf35a988e5a9d3a9606b76f` | Compose implementation and testing reference | Apache-2.0 |

Acquisition candidates and deferrals are recorded in [research](docs/research.md). Source imports require crate- and file-level license verification.

## Selective review

1. Use an isolated checkout under the repository's `target` directory when a local source review is required. Fetch the source's recorded branch and its own last reviewed SHA.
2. Compare the reviewed revision with the fetched branch using `git log` and `git diff`. Review architecture, bug fixes, dependency changes, performance and relevant changes in pinned dependencies.
3. Check Compost for equivalent functionality before selecting individual changes. Port selected changes to Compost's APIs and test their affected paths.
4. Record each adopted, rejected or deferred change below with its source revision, rationale and any corresponding Compost commit. Add deferred work to the roadmap with its revision and revisit criteria. Record imported paths, licenses, and notable modifications in [THIRD_PARTY.md](THIRD_PARTY.md).
5. Advance the latest reviewed SHA after recording those decisions. Keep the original revision immutable and preserve attribution. Use selective patches or manual ports. Upstream merges, rebases and automated synchronization are outside this workflow.

## Review log

| Decision | Revision | Notes |
|---|---|---|
| Adopted | `e313bc2ab9afb8edbfae2e885931bb4d18bb0877` | Initial source and pinned dependencies |
| Local patch | Cosmic Text `8ca790a5b5b5ceed8b94c00b9eace2de62899617` | Cache variable weight axis ranges by database face to avoid reopening installed fonts for each new match request. Database mutation invalidates the ranges. The vendor revision and font selection rules are preserved. |
| Local patch | Cosmic Text `8ca790a5b5b5ceed8b94c00b9eace2de62899617` | Apply each downloaded CSS face’s declared Unicode ranges during shaping. Physical glyphs outside the declared range cannot replace the corresponding glyph from another face. |
| Local patch | Cosmic Text `8ca790a5b5b5ceed8b94c00b9eace2de62899617` | Allow a paragraph to set the height and baseline of each cached visual line. The buffer's renderer, selection, and hit testing then consume the same positions. The layout rules are independently implemented in Compost and checked against Compose Desktop 1.8.1 and the [Skiko 0.9.4.2 Skia revision](https://github.com/JetBrains/skia/tree/a00c390e98/modules/skparagraph/src). |

## Deferred upstream changes

The Windows browser mask scaler retains the 0.44 TrueType interpreter and shares the existing read-fonts 0.41 parser. Fontations revision `98862c7478e97ab8b6da63ab632a6bd84e6c8f9f` exposes ClearType interpreter flags, including horizontal control-value cut-in and minimum-distance scaling. Its horizontal rounding approximation leaves measured glyph point and phantom-point positions different from DirectWrite. Compost implements the measured sixteenth-pixel grid for this rendering mode.

No post-import reviews have been recorded.
