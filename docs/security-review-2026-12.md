# December 2026 security review

## Release and scope

The reviewed release is `compost-ui 0.1.1` and `compost-macros 2.0.0`, from commit `a103e0b`. The review covered the two Cargo package archives, the workspace lockfile, release permissions and tag processing, local development HTTP file serving, CLI JSON input, and selected unsafe platform boundaries. It did not include a full unsafe-code proof, testing on all supported operating systems, a third-party assessment, or runtime testing with hostile input.

The registry SHA-256 digests are `596dd4d7f08365b235f759a6f722d3c9060b40427078b15a4823fc1ff2d831da` for the core and `72922dbecf2e9e0328330335057e44b0e40ff3ec16ac992a5d4e6769a07d462b` for the macros. A fresh Windows consumer resolved the release, expanded both a zero-argument and a parameterized component, and completed a UI frame.

## Findings and remediation

| Surface | Evidence and reach | Response |
| --- | --- | --- |
| Release workflow | Tag names were inserted into shell source in a job with permission to write repository contents. Tag creation is the trust boundary. | Read the runner-provided tag as data, constrain the package and version syntax, pass outputs through environment variables, pin both actions by commit, and disable checkout credential persistence. |
| Core persistent collections | Context bindings use `im::HashMap` and scene construction uses `im::OrdMap`. The reported `OrdSet` operation was not found there. The core also resolves the unmaintained `sized-chunks` dependency with a panic-safety soundness advisory. | Replace both internal maps with maintained `imbl` equivalents and remove the affected dependencies from the lockfile. |
| JSON | The core package locked `serde_json 1.0.154`. It is optional in the core and enabled by headless or profiling features. Three advisories concern validation, deep input, and invalid error strings. | Require at least 1.0.157 in the workspace and CLI. Downstream applications resolve their own lockfiles. |
| URL parsing | The workspace locked `url 2.5.8` via Rust Analyzer. The advisory affects origin calculation with nested URLs. The core archive did not resolve this package. | Update the workspace lock to 2.5.9. |
| Mobile CLI | The optional legacy CLI pulls `atty 0.2.14` through StructOpt and Clap 2. The unaligned-read and unmaintained advisories remain. | Open. Modernize the mobile argument parser and verify CLI compatibility. |
| Profiler and headless IPC | The profiler reads user-selected JSONL files. The headless supervisor reads worker stdout. Both read whole lines and disable the JSON recursion limit. Deep UI trees are supported. Updating serde_json does not bound the size of either input. | Open. Specify supported byte and nesting budgets and test the limits alongside valid deep snapshots. |
| Other maintenance notices | The remediation lockfile still includes notices for `ansi_term`, `bincode`, `chrono`, `derivative`, `proc-macro-error`, `structopt`, `ttf-parser`, `yaml-rust`, `zbus_names`, `zvariant` and `zvariant_derive`. | Track replacements in the dependency chains that own them. Maintenance status alone does not establish a reachable vulnerability. |

The local web dev server binds to loopback, restricts request methods, checks path components and canonicalizes the path under its served directory. This source review did not evaluate filesystem races or browser origin isolation. Platform review sampled the X11 visual buffer, Android asset-buffer ownership, and the session access-gate contract. The Android loader now checks that the asset length fits both a native pointer and the signed Rust slice limit before requesting a buffer. Cross-thread lifetime guarantees and 32-bit device execution warrant target-specific verification.

## Dependency evidence

The OSV batch query used each registry packageâ€™s exact name and version on 14 December 2026. The release workspace contained 891 registry package/version pairs, the core archive 402, and the macro archive five. Across all three lockfiles there were 903 distinct pairs and 17 matching packages. The remediation workspace had 894 pairs and 12 matching packages. Some matches are maintenance notices or aliases of the same advisory. Workspace lockfiles include optional features and non-host targets.

The scan does not identify unpublished vulnerabilities or cover modified path dependencies by crates.io version. In particular, vendored platform and text-rendering forks need separate upstream comparison. For repeat checks use the release archivesâ€™ own lockfiles as well as the workspace lockfile. [RustSec](https://rustsec.org/) Â· [OSV batch API](https://google.github.io/osv.dev/post-v1-querybatch/)

Advisories relevant to the changes include [sized-chunks](https://rustsec.org/advisories/RUSTSEC-2026-0255.html), [im](https://rustsec.org/advisories/RUSTSEC-2023-0126.html), [JSON validation](https://rustsec.org/advisories/RUSTSEC-2026-0649.html), [JSON stack exhaustion](https://rustsec.org/advisories/RUSTSEC-2026-0650.html), [JSON error strings](https://rustsec.org/advisories/RUSTSEC-2026-0659.html), [URL stack exhaustion](https://rustsec.org/advisories/RUSTSEC-2026-0592.html), and [atty](https://rustsec.org/advisories/RUSTSEC-2021-0145.html).
