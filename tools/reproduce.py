"""Rebuild from the approved mesh in an empty directory and compare release hashes."""

import argparse
from hashlib import sha256
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
REFERENCE = ROOT / "reports/assets.sha256"
MODEL = "art/input/model.glb"
GENERATED = (
    "art/runtime/assets/acting.png",
    "art/runtime/assets/acting.bin",
    "art/runtime/assets/letter.bin",
    "art/runtime/mesh.js",
    "art/runtime/model.json",
    "art/runtime/icons/cursor.png",
    "web/engine.wasm",
    "web/model.js",
    "dist/Sovushka-browser.zip",
    "packages/core/src/tracks.rs",
    "apps/macos/src/rig_config.h",
    "art/rigged/rig.json",
    "art/rigged/portrait.png",
    "dist/Sovushka.glb",
    "art/Sovushka.glb",
    "dist/Sovushka.html",
    "dist/Sovushka-liquid.html",
    "dist/Sovushka-StarPost.html",
    "reports/pursuit.json",
    "reports/geometry.json",
    "reports/views.png",
    "reports/turn.png",
    "reports/tumble.png",
    "reports/acting.png",
    "reports/ground.png",
    "reports/comparison.png",
    *(f"art/runtime/icons/{n}.png" for n in (16, 32, 48, 128)),
    *(f"art/runtime/assets/{n}.png" for n in (32, 48, 64, 96, 128, 192, 256, 320)),
    *(
        f"art/runtime/assets/{p}"
        for p in (
            "effects.png",
            "perch.png",
            "ball.png",
            "echo.png",
            "fx.bin",
            "motion.bin",
            "owl.bin",
            "owl.metal",
            "plumage.jpg",
            "small.jpg",
            "support.bin",
        )
    ),
)


def digests(base):
    return {p: sha256((base / p).read_bytes()).hexdigest() for p in sorted(GENERATED)}


def stage(base):
    local = Path(os.environ.get("SOVUSHKA_BASE_MODEL", ROOT / MODEL))
    if not local.is_file():
        raise FileNotFoundError("Set SOVUSHKA_BASE_MODEL to the original modeling input")
    (base / MODEL).parent.mkdir(exist_ok=True, parents=True)
    shutil.copyfile(local, base / MODEL)
    paths = [
        ROOT / p
        for p in (
            "Cargo.toml",
            "Cargo.lock",
            "LICENSE",
            "art/LICENSE.md",
            "README.md",
            "reports/0.9.0/gesture-comparison.csv",
            "art/runtime/icons/Sovushka.icns",
            "art/rigged/albedo-1024.png",
            "art/rigged/albedo-2048.png",
        )
    ]
    for folder in ("tools", "apps", "packages"):
        paths.extend((ROOT / folder).rglob("*"))
    for source in paths:
        name = source.relative_to(ROOT)
        if (
            not source.is_file()
            or source.is_symlink()
            or "__pycache__" in name.parts
            or "target" in name.parts
            or name.as_posix() in GENERATED
            or any(p.startswith(".") for p in name.parts)
        ):
            continue
        target = base / name
        target.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(source, target)
    assert not any((base / p).exists() for p in GENERATED)


def rebuild(base):
    env = dict(
        os.environ, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(base / "target")
    )
    env["SOVUSHKA_BASE_MODEL"] = str(base / MODEL)
    python = (
        env.get("RIG_PYTHON")
        or "/Applications/Blender.app/Contents/Resources/5.3/python/bin/python3.13"
    )
    commands = [
        ["sh", "tools/bake.sh"],
        ["cargo", "fmt", "--all", "--check"],
        ["cargo", "clippy", "--workspace", "--locked", "--all-targets", "--", "-D", "warnings"],
        ["cargo", "test", "--workspace", "--locked", "--quiet"],
        ["sh", "tools/reel.sh", "--sheet"],
        ["sh", "tools/reel.sh", "--compare", "--sheet"],
        ["sh", "tools/package.sh"],
        ["sh", "apps/browser/starpost/build.sh"],
        ["python3", "tools/verify.py"],
        ["node", "tools/browser/parity.js"],
        ["node", "tools/compare.js"],
        ["python3", "tools/pursuit-check.py"],
        [python, "tools/rig/check_geometry.py"],
    ]
    for cmd in commands:
        subprocess.run(cmd, check=True, cwd=base, env=env)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--print-hashes", action="store_true", help="List local build hashes only"
    )
    if parser.parse_args().print_hashes:
        for path, digest in digests(ROOT).items():
            print(digest, path, sep="  ")
        return
    expected = {}
    for line in REFERENCE.read_text().splitlines():
        digest, path = line.split("  ", 1)
        expected[path] = digest
    if set(expected) != set(GENERATED):
        raise SystemExit("Incorrect release manifest")
    work = ROOT / "work"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work, prefix="rebuild.") as tmp:
        base = Path(tmp)
        stage(base)
        rebuild(base)
        actual = digests(base)
    mismatch = [p for p in actual if actual[p] != expected[p]]
    if mismatch:
        raise SystemExit("Different from the release: " + ", ".join(mismatch))
    print(
        f"PASS: {len(actual)} files rebuilt from source and matched the release manifest."
    )


if __name__ == "__main__":
    main()
