"""Prepare and run the HALP matched tab, slider and scroll fixtures on software renderers."""

import argparse
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import threading


ROOT = Path(__file__).resolve().parents[1]
WORKLOADS = ("tab", "slider", "scroll")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def software_env(icd):
    icd = icd.resolve(strict=True)
    env = dict(os.environ, VK_DRIVER_FILES=str(icd), VK_ICD_FILENAMES=str(icd),
               WGPU_BACKEND="vulkan", RUST_LOG="error")
    for key in ("VK_ADD_DRIVER_FILES", "VK_INSTANCE_LAYERS", "VK_LOADER_DRIVERS_SELECT",
                "VK_LOADER_DRIVERS_DISABLE", "COMPOST_MATCHED_LINEAR_SCENE"):
        env.pop(key, None)
    return env


def verify_vulkan(env):
    run = subprocess.run(["vulkaninfo", "--summary"], env=env, capture_output=True,
                         text=True, errors="replace", timeout=60, check=True)
    blocks = re.split(r"(?m)^\s*GPU\d+:\s*$", run.stdout)[1:]
    if len(blocks) != 1:
        raise RuntimeError(f"Expected exactly one Vulkan physical device, found {len(blocks)}")
    fields = dict(re.findall(r"(?m)^[ \t]*(\w+)[ \t]*=[ \t]*(.*?)[ \t]*$", blocks[0]))
    if fields.get("deviceType") != "PHYSICAL_DEVICE_TYPE_CPU" or not fields.get("deviceName"):
        raise RuntimeError(f"Expected a Vulkan CPU device, found {fields}")
    return fields


def verify_rust(log, device):
    adapter = re.escape(device["deviceName"])
    if not re.search(rf'(?m)^(?:GPU )?"{adapter}"\s+\(?"Vulkan"\)?\s*$', log):
        raise RuntimeError(f"The workload did not use the verified software adapter: {log[:400]}")


def software_reference(source):
    code = source.replace("private val context: DirectContext, ", "").replace(
        "Replay(context, surface,", "Replay(surface,")
    code, sources = re.subn(
        r"(?m)^    val (native|device)\s*=\s*Native\.load[^\n]*\n"
        r"    check\([^\n]*\.openDevice\(\)[^\n]*\n    System\.err\.println\([^\n]+\n",
        "", code)
    code, contexts = re.subn(
        r"DirectContext\.makeDirect3D\([^\n]+\.use \{ (?:context|gpu) ->", "run {", code)
    code, surfaces = re.subn(r"Surface\.makeRenderTarget\((?:context|gpu),\s*false,\s*info\)",
                             "verifiedSoftwareSurface(info)", code)
    if (sources, contexts, surfaces) != (1, 1, 1):
        raise ValueError(f"Unexpected reference renderer setup: {sources}, {contexts}, {surfaces}")
    code = re.sub(r"(?:context|gpu)\.flushAndSubmit\(surface,\s*", "surface.flushAndSubmit(", code)
    code = re.sub(r"(?m)^\s*java\.lang\.ref\.Reference\.reachabilityFence\((native|device)\)\s*$",
                  "", code)
    if "replay.frames(24)" in code:
        code = code.replace("replay.frames(24)", """if (softwarePreflight) {
                    replay.frames(1)
                    finishSoftwarePreflight(surface)
                }
                replay.frames(24)""", 1)
    elif "repeat(24) { render() }" in code:
        code = code.replace("repeat(24) { render() }", """if (softwarePreflight) {
                    render()
                    finishSoftwarePreflight(surface)
                }
                repeat(24) { render() }""", 1)
    else:
        raise ValueError("Reference startup frames were not found")
    return code + """
private val softwarePreflight = System.getProperty("matched.software.preflight") == "true"

private fun verifiedSoftwareSurface(info: ImageInfo): Surface {
    val surface = Surface.makeRaster(info)
    check(surface.recordingContext == null) { "Unexpected GPU recording context" }
    org.jetbrains.skia.Pixmap().use { pixels ->
        check(surface.peekPixels(pixels)) { "No CPU-accessible raster backing" }
    }
    System.err.println("Skiko raster: " + surface.width + "x" + surface.height +
        " recordingContext=null peekPixels=true")
    return surface
}

private fun finishSoftwarePreflight(surface: Surface): Nothing {
    surface.flushAndSubmit(true)
    org.jetbrains.skia.Bitmap().use { pixels ->
        check(pixels.allocPixels(surface.imageInfo) && surface.readPixels(pixels, 0, 0))
        check((pixels.getColor(0, 0) ushr 24) != 0) { "The application did not paint its background" }
    }
    System.err.println("Skiko software application frame verified")
    kotlin.system.exitProcess(0)
}
"""


def prepare(args):
    out = args.references
    out.mkdir(parents=True, exist_ok=True)
    cache = args.gradle_cache

    def jar(group, artifact, version):
        return str(next((cache / group / artifact / version).glob(f"*/{artifact}-{version}.jar")))

    version = "2.4.21"
    compiler = [jar("org.jetbrains.kotlin", name, version) for name in (
        "kotlin-compiler-embeddable", "kotlin-stdlib", "kotlin-script-runtime",
        "kotlin-reflect", "kotlin-daemon-embeddable")]
    compiler += [jar("org.jetbrains.intellij.deps", "trove4j", "1.0.20200330"),
                 jar("org.jetbrains.kotlinx", "kotlinx-coroutines-core-jvm", "1.10.2"),
                 jar("org.jetbrains", "annotations", "26.0.1")]
    plugin = jar("org.jetbrains.kotlin", "kotlin-compose-compiler-plugin-embeddable", version)
    recorded = {}
    existing = json.loads((out/"build.json").read_bytes()) if (out/"build.json").exists() else {}
    for kind in WORKLOADS:
        if kind == "slider":
            template = args.fixtures / "matched-editor-release/kotlin.in"
            original = args.dota / "app/src/main/kotlin/com/isycat/dotahalp/ui/StatusTab.kt"
            status = original.read_text(encoding="utf-8")
            pos = status.index("private fun WeightSlider(")
            weight = status[status.rindex("@Composable", 0, pos):status.index("\n}", pos) + 2]
            baseline = json.loads((args.fixtures / "matched-editor-release/kotlin-build.json").read_bytes())
            if hashlib.sha256(weight.encode()).hexdigest() != baseline["function_sha256"]:
                raise RuntimeError("The reference WeightSlider differs from the matched baseline")
            code = template.read_text(encoding="utf-8").replace("/* actual WeightSlider */", weight)
            name = "SliderBench.kt"
        else:
            fixture = "current-paired" if kind == "tab" else "scroll-poke"
            template = args.fixtures / fixture / "MatchedPoke.kt"
            code = template.read_text(encoding="utf-8")
            name = "MatchedPoke.kt"
        folder = out / kind
        folder.mkdir(exist_ok=True)
        file = folder / name
        file.write_text(software_reference(code), encoding="utf-8")
        artifact = folder / "reference.jar"
        package = app_jar(args, kind)
        inputs = {"referenceSource":digest(template), "compiledSource":digest(file),
                  "appJar":digest(package)}
        previous = existing.get(kind, {})
        if (not artifact.exists() or previous.get("fixtureJar") != digest(artifact)
                or any(previous.get(k) != v for k,v in inputs.items())):
            subprocess.run(["java", "-cp", os.pathsep.join(compiler),
                            "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler", "-no-stdlib", "-no-reflect",
                            "-jvm-target", "17", "-cp", str(package), f"-Xplugin={plugin}",
                            "-d", str(artifact), str(file)], check=True)
        recorded[kind] = {**inputs, "fixtureJar":digest(artifact)}
    original = (ROOT / "example/assets/halp/database.tsv").read_text(encoding="utf-8").splitlines()
    normalized = []
    for line in original:
        fields = line.split("\t")
        fields[1] = fields[1].replace("♀", "Female").replace("♂", "Male")
        normalized.append("\t".join(fields))
    (out / "database.tsv").write_bytes(("\n".join(normalized)+"\n").encode())
    recorded["fixtures"] = {
        "entries": sum(line.split("\t")[16:17] != ["dex-only"] for line in original),
        "rustDatabase": digest(ROOT/"example/assets/halp/database.tsv"),
        "kotlinDatabase": digest(out/"database.tsv"),
        "tabIndex": digest(args.fixtures/"current-paired/api-slugs.tsv"),
        "scrollIndex": digest(args.fixtures/"scroll-poke/api-slugs.tsv"),
    }
    (out / "build.json").write_text(json.dumps(recorded, indent=2))


def app_jar(args, kind):
    return (args.dota if kind == "slider" else args.poke) / "app/build/libs/app-all.jar"


def rust_binary(prefix, kind):
    return Path(str(prefix) + "-" + kind + (".exe" if os.name == "nt" else "")).resolve(strict=True)


def command(args, mode, kind, output, preflight):
    if mode != "kotlin":
        exe = rust_binary(args.before if mode == "before" else args.after, kind)
        return [str(exe)] + ({"tab": [], "scroll": [str(output)],
                              "slider": [str(output), "576", "48"]}[kind])
    ref = args.references / kind / "reference.jar"
    package = app_jar(args, kind)
    fixture = "current-paired" if kind == "tab" else "scroll-poke"
    cp = os.pathsep.join(map(str, (ref, package)))
    flags = ["-Xms256m", "-Xmx1024m", "-Djava.awt.headless=true", "-Duser.language=en",
             "-Duser.country=US", "-Dstdout.encoding=UTF-8", "-Dstderr.encoding=UTF-8",
             f"-Djava.io.tmpdir={output}",
             f"-Dmatched.software.preflight={str(preflight).lower()}"]
    if kind == "slider":
        return ["java", *flags, "-cp", cp, "SliderBenchKt", str(output), "576", "48"]
    work = args.fixtures / fixture
    return ["java", *flags, f"-Dmatched.index={work/'api-slugs.tsv'}",
            f"-Dmatched.sprites={ROOT/'example/assets/halp/sprite'}",
            f"-Dpokehalp.configDir={output/'poke-profile'}", "-cp", cp, "MatchedPokeKt",
            str(output), str(args.references / "database.tsv"),
            *(["25", "sync", "nosave"] if kind == "tab" else ["3", "sync"])]


def check_kotlin(log, kind):
    size = "1200x240" if kind == "slider" else "1778x1144"
    marker = f"Skiko raster: {size} recordingContext=null peekPixels=true"
    if marker not in log or "D3D12 adapter" in log or "Direct3D12 vendor=" in log:
        raise RuntimeError(f"Missing verified raster surface for {kind}: {log[:500]}")


def stats(values):
    if not values or any(not math.isfinite(value) or value < 0 for value in values):
        raise ValueError("Frame samples must contain finite nonnegative durations")
    ordered = sorted(values)
    return {"n": len(values), "medianMs": statistics.median(values),
            "p95Ms": ordered[math.ceil(0.95 * len(values)) - 1]}


def summarize(results):
    summary = {}
    for label, modes in results.items():
        workload = {
            mode: {
                "submit": stats([submit for submit, complete in values]),
                "complete": stats([complete for submit, complete in values]),
            }
            for mode, values in modes.items()
        }
        speedups = {}
        for percentile, timing in (("median", "medianMs"), ("p95", "p95Ms")):
            current = workload["after"]["complete"][timing]
            if current <= 0:
                raise ValueError(f"{label} {percentile} completed-frame duration must be positive")
            kotlin = workload["kotlin"]["complete"][timing] / current
            speedups[percentile] = {
                "kotlinOverCurrent": kotlin,
                "previousOverCurrent": workload["before"]["complete"][timing] / current,
                "meets10xKotlin": kotlin >= 10,
            }
        workload["completedFrameSpeedup"] = speedups
        summary[label] = workload
    return summary


def add_samples(results, rows, kind, mode, log):
    samples = {}
    if kind == "tab":
        for tab in ("Settings", "Database"):
            selected = [r for r in rows if r[:2] == ["fence", tab] and int(r[2]) >= 5]
            if len(selected) != 20:
                raise RuntimeError(f"Incomplete tab workload: {tab}")
            samples[tab] = [(float(r[3]), float(r[4])) for r in selected]
    elif kind == "slider":
        if len(rows) != 48 or "changes=624" not in log:
            raise RuntimeError("Incomplete slider drag")
        samples["drag"] = [(float(r[3])+float(r[4]), float(r[1])) for r in rows]
    else:
        travel = [float(r[2]) for r in rows if r and r[0] == "travel"]
        if travel != [521.0, 0.0] * 3:
            raise RuntimeError(f"Unmatched scroll geometry: {travel}")
        frame_rows = [r for r in rows if r and r[0] in ("wheel", "tail") and int(r[1]) > 0]
        for label, count in (("wheel", 48), ("tail", 32)):
            filtered = [r for r in frame_rows if r[0] == label]
            if len(filtered) != count:
                raise RuntimeError(f"Incomplete {label} frames")
            samples[label] = [(float(r[4]), float(r[5])) for r in filtered]
        gestures = []
        for round_nr in ("1", "2"):
            for direction in ("1", "-1"):
                selected = [r for r in frame_rows if r[1:3] == [round_nr, direction]]
                if len(selected) != 20:
                    raise RuntimeError("Incomplete scroll gesture")
                gestures.append(tuple(sum(float(r[c]) for r in selected) for c in (4, 5)))
        samples["20-frame gesture"] = gestures
    for label, values in samples.items():
        results.setdefault(label, {}).setdefault(mode, []).extend(values)


def run(args):
    env = software_env(args.icd)
    device = verify_vulkan(env)
    if args.action == "device":
        print(json.dumps(device, indent=2))
        return
    preflight = args.action == "preflight"
    if args.output.exists() and any(args.output.iterdir()):
        raise RuntimeError("Choose an empty output directory to keep CPU results separate")
    args.output.mkdir(parents=True, exist_ok=True)
    manifest = json.loads((args.references / "build.json").read_bytes())
    fixtures = manifest["fixtures"]
    if (digest(args.references/"database.tsv") != fixtures["kotlinDatabase"]
            or digest(ROOT/"example/assets/halp/database.tsv") != fixtures["rustDatabase"]
            or digest(args.fixtures/"current-paired/api-slugs.tsv") != fixtures["tabIndex"]
            or digest(args.fixtures/"scroll-poke/api-slugs.tsv") != fixtures["scrollIndex"]):
        raise RuntimeError("The matched database fixtures have changed since preparation")
    for kind in WORKLOADS:
        if (digest(args.references/kind/"reference.jar") != manifest[kind]["fixtureJar"]
                or digest(app_jar(args,kind)) != manifest[kind]["appJar"]):
            raise RuntimeError(f"Reference binary mismatch for {kind}")
    manifest["rust"] = {m: {k: digest(rust_binary(p, k)) for k in WORKLOADS}
                        for m, p in (("before", args.before), ("after", args.after))}
    manifest["softwareAdapter"] = device
    manifest["host"] = {"os":platform.platform(), "architecture":platform.machine(),
                        "processor":platform.processor(), "logicalCpus":os.cpu_count()}
    manifest["icd"] = {"path":str(args.icd.resolve()), "sha256":digest(args.icd)}
    driver = args.icd.parent / json.loads(args.icd.read_bytes())["ICD"]["library_path"]
    if driver.is_file():
        manifest["icd"]["librarySha256"] = digest(driver)
    (args.output/"provenance.json").write_text(json.dumps(manifest, indent=2))
    orders = (("before", "kotlin", "after"), ("after", "before", "kotlin"),
              ("kotlin", "after", "before"))
    results = {}
    for kind in WORKLOADS:
        for iteration, order in enumerate(orders[:1] if preflight else orders, 1):
            for mode in order:
                output = args.output / kind / f"{iteration}-{mode}"
                output.mkdir(parents=True)
                cmd = command(args, mode, kind, output, preflight)
                if preflight and mode != "kotlin":
                    with (output/"samples.tsv").open("w") as stream:
                        process = subprocess.Popen(cmd, stdout=stream, stderr=subprocess.PIPE,
                                                   text=True, encoding="utf-8", errors="replace", env=env)
                        seen = []
                        timeout = threading.Timer(90, process.kill)
                        timeout.start()
                        try:
                            for line in process.stderr:
                                seen.append(line)
                                if re.search(r'^\s*(?:GPU )?"[^"]+"\s+\(?"\w+"\)?\s*$', line):
                                    break
                        finally:
                            timeout.cancel()
                            if process.poll() is None:
                                process.terminate()
                            process.wait(timeout=15)
                        log = "".join(seen)
                        (output/"renderer.log").write_text(log, encoding="utf-8")
                else:
                    with (output/"samples.tsv").open("wb") as stream, (output/"renderer.log").open("wb") as stderr:
                        subprocess.run(cmd, stdout=stream, stderr=stderr, env=env, check=True)
                    log = (output/"renderer.log").read_text(encoding="utf-8", errors="replace")
                if mode == "kotlin":
                    check_kotlin(log, kind)
                    if preflight and "Skiko software application frame verified" not in log:
                        raise RuntimeError(f"No rendered software frame for {kind}")
                else:
                    verify_rust(log, device)
                if mode == "kotlin" and kind != "slider":
                    lines = (output/"samples.tsv").read_text(encoding="utf-8-sig").splitlines()
                    counts = [line for line in lines if line.startswith("fixture\t")]
                    if counts != [f"fixture\t{fixtures['entries']}"]:
                        raise RuntimeError(f"Unmatched Kotlin database fixture: {counts}")
                if not preflight:
                    rows = list(csv.reader((output/"samples.tsv").read_text(encoding="utf-8-sig").splitlines(), delimiter="\t"))
                    add_samples(results, rows, kind, mode, log)
                print(kind, iteration, mode, "verified", flush=True)
    if not preflight:
        summary = summarize(results)
        (args.output/"software-results.json").write_text(json.dumps(summary, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("prepare", "device", "preflight", "run"))
    parser.add_argument("--fixtures", type=Path, default=ROOT/"target/tmp/halp-compare")
    parser.add_argument("--references", type=Path, default=ROOT/"target/tmp/halp-compare/software-references")
    parser.add_argument("--poke", type=Path, default=ROOT.parent/"poke-halp")
    parser.add_argument("--dota", type=Path, default=ROOT.parent/"dota-halp")
    parser.add_argument("--gradle-cache", type=Path, default=Path.home()/".gradle/caches/modules-2/files-2.1")
    parser.add_argument("--icd", type=Path, help="Vulkan software driver manifest")
    parser.add_argument("--before", type=Path, help="Pinned previous binary prefix, excluding -tab/-slider/-scroll")
    parser.add_argument("--after", type=Path, help="Pinned current binary prefix")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    for name in ("fixtures", "references", "poke", "dota", "output"):
        value = getattr(args, name)
        if value is not None:
            setattr(args, name, value.resolve())
    if args.action == "prepare":
        prepare(args)
    else:
        if not args.icd or (args.action != "device" and not all((args.before,args.after,args.output))):
            parser.error("Provide --icd and, for workloads, --before, --after and --output")
        run(args)
