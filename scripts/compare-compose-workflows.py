"""Compare the eight HALP baselines against the independent app entrypoints."""

import argparse
import base64
import hashlib
import html
import json
import os
from pathlib import Path
from queue import Empty, Queue
import struct
import subprocess
from threading import Thread


REFERENCE_SIZE = (1782, 1191)
CLIENT_RECT = (2, 45, 1778, 1144)
CLIENT_SIZE = CLIENT_RECT[2:]
SCALE = 1.5

# Click the visible control, using layout bounds from the current frame. The
# final text check distinguishes views even when the tab strip is always present.
SCREENS = {
    "database": ("poke", ("Abomasnow",), ("Weakness/Resistance",)),
    "table": ("poke", ("Pokémon",), ("BST",)),
    "teams": ("poke", ("Teams", "Tournament"), ("M-C", "Masahiro Taoka")),
    "poke-settings": ("poke", ("Settings",), ("Launch PokéHALP! TV",)),
    "draft": ("dota", ("Mid",), ("NO DRAFT DETECTED", "Mid")),
    "support": ("dota", ("Hard Support",), ("NO DRAFT DETECTED", "Hard Support")),
    "heroes": ("dota", ("HERO",), ("Strength",)),
    "status": ("dota", (3,), ("GSI Server",)),
}
REGIONS = {
    "search": (16, 84, 1762, 158),
    "chips": (16, 158, 482, 239),
    "stamp": (1322, 246, 1778, 752),
}


def image_size(path):
    with path.open("rb") as stream:
        header = stream.read(24)
    if header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR":
        raise ValueError(f"{path} is not a PNG")
    return struct.unpack(">II", header[16:24])


def require_size(path, size):
    actual = image_size(path)
    if actual != size:
        raise ValueError(f"{path} has dimensions {actual}, expected {size}")


def pixels(path, crop=None):
    args = ["ffmpeg", "-v", "error", "-filter_threads", "1", "-i", str(path)]
    if crop:
        x, y, width, height = crop
        args.extend(["-vf", f"format=rgb24,crop={width}:{height}:{x}:{y}:exact=1"])
    return subprocess.check_output(args + ["-frames:v", "1", "-threads", "1",
                                           "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])


def region(image, bounds):
    left, top, right, bottom = bounds
    stride = CLIENT_SIZE[0] * 3
    return b"".join(image[y * stride + left * 3:y * stride + right * 3]
                    for y in range(top, bottom))


def metrics(actual, expected):
    if not actual or len(actual) != len(expected) or len(actual) % 3:
        raise ValueError("RGB image buffers differ in size or are empty")
    changed = sum(actual[i:i+3] != expected[i:i+3] for i in range(0, len(actual), 3))
    mae = sum(abs(a - b) for a, b in zip(actual, expected)) / len(actual)
    return changed, mae


def png_url(rgb, size):
    width, height = size
    png = subprocess.check_output(
        ["ffmpeg", "-v", "error", "-f", "rawvideo", "-pixel_format", "rgb24",
         "-video_size", f"{width}x{height}", "-i", "-", "-frames:v", "1",
         "-threads", "1", "-c:v", "png", "-f", "image2pipe", "-"], input=rgb)
    return "data:image/png;base64," + base64.b64encode(png).decode("ascii")


def figure(url, caption):
    return (f'<figure><figcaption>{html.escape(caption)}</figcaption>'
            f'<img loading="lazy" src="{url}" alt="{html.escape(caption)}"></figure>')


def comparison(kind, actual, expected, size, render_html):
    changed, mae = metrics(actual, expected)
    count = len(actual) // 3
    summary = f"{100 * (count - changed) / count:.2f}% exact · {changed:,} different pixels · RGB MAE {mae:.2f} / 255"
    print(f"{kind}: {summary}")
    if not render_html:
        return changed, ""
    delta = bytes(min(255, abs(a - b) * 4) for a, b in zip(actual, expected))
    figures = "".join(figure(png_url(rgb, size), f"{kind} · {caption}")
                      for caption, rgb in (("Kotlin", expected), ("Compost", actual), ("Difference ×4", delta)))
    return changed, f'<p><strong>{html.escape(kind)}</strong> · {summary}</p><div>{figures}</div>'


def walk(node):
    if node is not None:
        yield node
        for child in node["children"]:
            yield from walk(child)


def placed_nodes(snapshot):
    for node in walk(snapshot["root"]):
        ax = node.get("accessibility") or {}
        bounds = node.get("bounds") or {}
        if ax and not ax.get("hidden") and bounds.get("width", 0) > 0 and bounds.get("height", 0) > 0:
            x = bounds["x"] + bounds["width"] / 2
            y = bounds["y"] + bounds["height"] / 2
            if 0 <= x < CLIENT_SIZE[0] and 0 <= y < CLIENT_SIZE[1]:
                yield ax, (x, y)


def labels(snapshot):
    return {str(text) for ax, _ in placed_nodes(snapshot)
            for text in (ax.get("label"), ax.get("value")) if text is not None}


def target(snapshot, label):
    if isinstance(label, int):
        tabs = [point for ax, point in placed_nodes(snapshot)
                if ax.get("role") == "Tab" and not ax.get("disabled")]
        first_row_y = min((point[1] for point in tabs), default=None)
        first_row = sorted(point for point in tabs if point[1] == first_row_y)
        if not 0 <= label < len(first_row):
            raise RuntimeError(f"No visible tab at index {label}")
        return first_row[label]
    matches = [(ax, point) for ax, point in placed_nodes(snapshot)
               if label in (ax.get("label"), ax.get("value")) and not ax.get("disabled")]
    if not matches:
        raise RuntimeError(f"No visible control named {label!r}")
    # Prefer the tab/button over a nested visual label. Result rows and select
    # chips also support hitting the real caption when independently unnamed.
    return min(matches, key=lambda match: match[0].get("role") not in {"Tab", "Button"})[1]


def verify_screen(snapshot, app, observed):
    size = (snapshot["width"], snapshot["height"])
    if size != CLIENT_SIZE or snapshot["scale_factor"] != SCALE:
        raise RuntimeError(f"Unexpected headless viewport {size} at {snapshot['scale_factor']}×")
    shown = labels(snapshot)
    own_tab = "Database" if app == "poke" else "DRAFT"
    forbidden = "DRAFT" if app == "poke" else "Database"
    if own_tab not in shown or forbidden in shown or {"PokéHALP!", "DotaHALP!"} <= shown:
        raise RuntimeError(f"Snapshot is not from the independent {app} root")
    for marker in observed:
        if not any(marker.casefold() in label.casefold() for label in shown):
            raise RuntimeError(f"Required state marker {marker!r} is missing")


def capture(executable, output, name, app, clicks, observed):
    width, height = CLIENT_SIZE
    env = dict(os.environ, COMPOST_HEADLESS="1", COMPOST_HEADLESS_WIDTH=str(width),
               COMPOST_HEADLESS_HEIGHT=str(height), COMPOST_HEADLESS_SCALE_FACTOR=str(SCALE),
               COMPOST_WORKFLOW_APP=app)
    with subprocess.Popen([executable], env=env, text=True, encoding="utf-8",
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as worker:
        replies = Queue()

        def read_replies():
            try:
                for line in worker.stdout:
                    if line.startswith("{"):
                        replies.put(json.loads(line))
            except Exception as error:
                replies.put(error)
            finally:
                replies.put(None)

        Thread(target=read_replies, daemon=True).start()

        def reply():
            try:
                result = replies.get(timeout=120)
            except Empty as timeout:
                raise RuntimeError(f"Headless {app} worker timed out on {name}") from timeout
            if isinstance(result, Exception):
                raise result
            if result is None:
                raise RuntimeError(f"Headless {app} worker exited before replying")
            if result.get("ok") is False:
                raise RuntimeError(result)
            return result

        def command(cmd, **fields):
            worker.stdin.write(json.dumps(dict(cmd=cmd, **fields)) + "\n")
            worker.stdin.flush()
            return reply()

        try:
            reply()
            command("render", frames=6)
            interactions = []
            for label in clicks:
                snapshot = command("snapshot")["snapshot"]
                verify_screen(snapshot, app, ())
                x, y = target(snapshot, label)
                interactions.append({"label": label, "x": x, "y": y})
                for kind in ("move", "press", "release"):
                    command("input", kind=kind, x=x, y=y, button="left")
                command("render", frames=3)
            command("input", kind="move", x=-1, y=-1)
            command("render", frames=24)
            command("render", frames=4, out=str(output / (name + ".png")))
            snapshot = command("snapshot")["snapshot"]
            verify_screen(snapshot, app, observed)
            (output / (name + ".json")).write_text(json.dumps({
                "app": app, "inputs": interactions, "state_markers": observed, "snapshot": snapshot,
            }, indent=2), encoding="utf-8")
            command("shutdown")
        except BaseException:
            worker.kill()
            raise


def write_report(destination, panels, client_exact, native_exact, full_supplied, provenance):
    if client_exact is None:
        summary = "Reference audit only. No Compost images were captured or scored."
    else:
        summary = f"Standalone client areas matched exactly in {client_exact}/{len(panels)} comparisons."
    full_summary = (f"Independent full-window images matched exactly in {native_exact}/{len(panels)} comparisons."
                    if full_supplied else
                    "Full-window comparison is unmeasured. Headless frames contain no native title bar or border.")
    navigation = " · ".join(f'<a href="#{name}">{name}</a>' for name in panels)
    destination.parent.mkdir(parents=True, exist_ok=True)
    pending = destination.with_suffix(".html.tmp")
    pending.write_text(
        '<!doctype html><meta charset="utf-8"><title>HALP screenshot comparison</title>'
        '<style>body{background:#12141a;color:#eee;font:16px system-ui;margin:2rem}'
        'section{margin:2rem 0}div{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:1em}'
        'figure{margin:0}img{width:100%;margin-top:.5em;cursor:zoom-in}p,figcaption{color:#bdc2d0}a{color:#b9bbff}'
        'dialog{padding:0;max-width:96vw;max-height:92vh;overflow:auto}dialog img{width:auto;margin:0;cursor:zoom-out}</style>'
        '<h1>HALP screenshot comparison</h1>'
        f'<p><strong>{summary}</strong></p><p><strong>{full_summary}</strong></p>'
        '<p>The eight original PNGs are 1782 × 1191. The native title and exterior surround the '
        'client rectangle at x=2, y=45 with size 1778 × 1144 at 150% scaling. Native capture comparisons '
        'use every original PNG pixel. Client comparisons use exactly the client rectangle without resizing. '
        'Rounded desktop corners may contain background pixels. Black means an exact match.</p>'
        f'<p>{html.escape(provenance)}</p><nav aria-label="Screens">{navigation}</nav>'
        + "".join(panels.values()) + '<dialog><img alt="Full-size comparison"></dialog>'
        '<script>const d=document.querySelector("dialog");document.onclick=e=>{if(d.open)d.close();'
        'else if(e.target.matches("figure img")){d.firstChild.src=e.target.src;d.showModal()}}</script>',
        encoding="utf-8")
    pending.replace(destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("references", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--report-only", action="store_true", help="Write evidence without requiring exact parity.")
    parser.add_argument("--html", type=Path)
    parser.add_argument("--control", choices=REGIONS, help="Score only the chosen Database client region.")
    parser.add_argument("--standalone-client", action="store_true",
                        help="Require exact client parity only. The standalone roots are always used.")
    parser.add_argument("--reference-audit", action="store_true",
                        help="Validate and display the original PNGs without starting any process.")
    parser.add_argument("--native-windows", type=Path,
                        help="Independently captured native Compost PNGs with the same full geometry as the originals.")
    args = parser.parse_args()
    if args.reference_audit and (not args.html or args.control or args.native_windows):
        parser.error("--reference-audit requires --html and does not score a crop or native image")
    if args.control and args.native_windows:
        parser.error("--control scores just one client region")
    if args.standalone_client and args.native_windows:
        parser.error("--standalone-client excludes native scoring")

    output = args.output.resolve()
    if not args.reference_audit and (
        output == args.references.resolve()
        or (args.native_windows and output == args.native_windows.resolve())
    ):
        parser.error("Use a separate output directory for headless captures")
    executable = args.executable.resolve()
    selected = {"database": SCREENS["database"]} if args.control else SCREENS
    panels = {}
    client_exact = native_exact = 0
    build_hash = None
    if not args.reference_audit:
        with executable.open("rb") as binary:
            build_hash = hashlib.file_digest(binary, "sha256").hexdigest()
        output.mkdir(parents=True, exist_ok=True)
    for name, (app, clicks, observed) in selected.items():
        ref = args.references / f"{name}.png"
        require_size(ref, REFERENCE_SIZE)
        actions = ", ".join(f"tab {click + 1}" if isinstance(click, int) else click for click in clicks)
        identity = f'{app} · Inputs: {actions} · State markers: {", ".join(observed)}'
        panel = f'<section id="{name}"><h2>{name}</h2><p>{html.escape(identity)}</p>'
        if args.reference_audit:
            original = "data:image/png;base64," + base64.b64encode(ref.read_bytes()).decode("ascii")
            panel += ("<p>Complete Kotlin reference. The original PNG includes the native title and surrounding pixels.</p>"
                      f'<div>{figure(original, "Original full Kotlin PNG")}</div>')
        else:
            screenshot = output / f"{name}.png"
            if screenshot.exists() and screenshot.samefile(ref):
                raise ValueError(f"{screenshot} points to the original Kotlin reference")
            capture(executable, output, name, app, clicks, observed)
            require_size(screenshot, CLIENT_SIZE)
            actual, expected = pixels(screenshot), pixels(ref, CLIENT_RECT)
            if args.control:
                bounds = REGIONS[args.control]
                size = (bounds[2] - bounds[0], bounds[3] - bounds[1])
                actual, expected = region(actual, bounds), region(expected, bounds)
            else:
                size = CLIENT_SIZE
            changed, block = comparison(f"{name} client", actual, expected, size, args.html)
            client_exact += not changed
            panel += block
            if args.native_windows:
                native = args.native_windows / f"{name}.png"
                require_size(native, REFERENCE_SIZE)
                if native.samefile(ref):
                    raise ValueError(f"{native} is the Kotlin reference file")
                changed, block = comparison(f"{name} full window", pixels(native), pixels(ref),
                                            REFERENCE_SIZE, args.html)
                native_exact += not changed
                panel += block
        panels[name] = panel + "</section>"
    if build_hash is not None:
        with executable.open("rb") as binary:
            if hashlib.file_digest(binary, "sha256").hexdigest() != build_hash:
                raise RuntimeError("Capture executable changed while the comparison was running")
    if args.html:
        provenance = ("Original PNGs embedded unchanged. No native match percentage is inferred."
                      if args.reference_audit else f"Client capture executable {executable} · SHA-256 {build_hash}")
        if args.native_windows:
            provenance += f" · Supplied independent native captures {args.native_windows.resolve()}"
        write_report(args.html, panels, None if args.reference_audit else client_exact, native_exact,
                     bool(args.native_windows), provenance)
    if args.reference_audit or args.report_only:
        return 0
    full_exact = args.standalone_client or args.control or (
        args.native_windows and native_exact == len(selected)
    )
    if not full_exact and not args.native_windows:
        print("Full-window parity remains unmeasured. Supply independent native captures to score it.")
    return int(client_exact != len(selected) or not full_exact)


if __name__ == "__main__":
    raise SystemExit(main())
