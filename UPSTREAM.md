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
| [Winit](https://github.com/tessera-ui/tessera-winit) | `450eaff11aaee89b9e91a70853908e968b1f9e88` |

## Selective review

1. Clone Tessera in a temporary directory. Fetch its default branch and the last reviewed SHA.
2. Run `git log <reviewed>..origin/main` and `git diff <reviewed>..origin/main`. Review architectural changes, bug fixes, dependency changes and performance improvements, including changes in the pinned dependencies.
3. Check Compost for equivalent functionality before selecting individual changes. Port selected changes to Compost's APIs and test their affected paths.
4. Record each adopted, rejected or deferred change below with its upstream revision, rationale and any corresponding Compost commit. Add deferred work to the roadmap with its revision and revisit criteria.
5. Advance the latest reviewed SHA after recording those decisions. Keep the original revision immutable and preserve attribution. Use selective patches or manual ports. Upstream merges, rebases and automated synchronization are outside this workflow.

## Review log

| Decision | Revision | Notes |
|---|---|---|
| Adopted | `e313bc2ab9afb8edbfae2e885931bb4d18bb0877` | Initial source and pinned dependencies |

## Deferred upstream changes

No post-import reviews have been recorded.
