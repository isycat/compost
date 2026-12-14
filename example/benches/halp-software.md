# CPU rendering for the matched HALP benchmarks

`scripts/halp-software-bench.py` runs the original Settings/Database tab switches, Dota weight slider drag and PokéHALP Database wheel gestures in separate processes. The previous and current Compost binaries use the chosen software Vulkan driver. The original Kotlin Compose scenes draw to Skia raster surfaces. Each process must verify its actual renderer. Driver selection applies only to child processes.

Point `--fixtures` at the matched HALP fixture directory, which defaults to `target/tmp/halp-compare`. Reference preparation reads `current-paired/MatchedPoke.kt`, `scroll-poke/MatchedPoke.kt`, both fixture indices and the existing slider fixture template and build manifest under `matched-editor-release`. It also needs the original PokéHALP and DotaHALP checkouts, their built application JARs, Java 17 or newer and the pinned Kotlin compiler dependencies in the Gradle cache. Use `--poke`, `--dota` and `--gradle-cache` to set their locations.

```text
python scripts/halp-software-bench.py prepare
python scripts/halp-software-bench.py device --icd <software-driver-manifest>
python scripts/halp-software-bench.py preflight --icd <manifest> --before <old-prefix> --after <new-prefix> --output <new-preflight-directory>
python scripts/halp-software-bench.py run --icd <manifest> --before <old-prefix> --after <new-prefix> --output <new-software-results-directory>
```

Install a software Vulkan ICD and a compatible `vulkaninfo` on the isolated benchmark host. A prefix such as `target/tmp/halp-compare/lazy-items-matched/88469179` selects its three pinned `-tab`, `-slider` and `-scroll` binaries. On a second host, copy the prepared `software-references` directory, both app JARs, both fixture indices, the static database and sprite assets, and the six binaries built for that host. Use `--references` to select the prepared directory. Renderer setup verifies a single CPU Vulkan physical device, the reported adapter and backend of each Rust executable, and a CPU-readable pixel backing with no GPU recording context in each Kotlin surface.

Run formal timing on a dedicated host. The preflight stops each Rust fixture when it reports its adapter and reads back the first painted application frame from each Kotlin raster surface. A full run records three rotated repetitions, excludes warm-up frames, checks the slider callback count and the 521-pixel wheel displacement and zero return residual, and writes raw samples, binary and fixture hashes, median and p95 to its own output directory. Each workload reports the Kotlin-to-current and previous-to-current completed-frame ratios at both the median and p95, with an explicit 10× result for each Kotlin comparison. Skia raster rendering completes synchronously. Compost waits for the software Vulkan queue at the same frame boundaries as the hardware benchmark.

## Direct CPU rasterization

Pass `--cpu` to the tab and scroll benchmarks to draw the same scenes
without a graphics adapter. These runs print `CPU Compost software rasterizer`
and abort on an unsupported command, including during warm-up.

```text
cargo bench -p example --features workflow-comparisons --bench poke_database_tabs -- --cpu
cargo bench -p example --features workflow-comparisons --bench poke_database_scroll -- --cpu
```

The CPU renderer finishes drawing during the frame step. Compare completed
frame times against the Kotlin raster fixture. Keep these results separate
from software Vulkan, hardware GPU and window presentation timings.
