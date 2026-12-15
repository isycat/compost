"""Build and test the Rust examples printed in the Compose migration guide."""

import os
import re
import subprocess
from pathlib import Path


def main():
    root = Path(__file__).resolve().parents[1]
    guide = (root / "docs/compose-to-compost.md").read_text(encoding="utf-8")
    blocks = re.findall(r"^```(rust|toml)\n(.*?)^```$", guide, re.M | re.S)
    dependencies, = [code for language, code in blocks if language == "toml"]
    examples = [code for language, code in blocks if language == "rust"]
    if not examples or not any("#[test]" in code for code in examples):
        raise SystemExit("The guide must include a runnable Rust test")

    project = root / "target/compose-guide"
    (project / "src").mkdir(exist_ok=True, parents=True)
    manifest = """[workspace]
[package]
name = "compose-guide"
edition = "2024"
version = "0.0.0"
publish = false

[dependencies]
"""
    (project / "Cargo.toml").write_text(manifest + dependencies, encoding="utf-8")
    (project / "src/main.rs").write_text("\n".join(examples), encoding="utf-8")
    print(f"Testing {len(examples)} Rust blocks from the guide", flush=True)
    subprocess.run([os.environ.get("CARGO", "cargo"), "test"], cwd=project, check=True)


if __name__ == "__main__":
    main()
