"""Assemble the unpacked extension, exact ZIP and two offline HTML previews."""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/browser"
ART = ROOT / "art/runtime"
OUT = ROOT / "web"
DIST = Path(os.environ.get("SOVUSHKA_DIST") or ROOT / "dist")
TARGET = "wasm32-unknown-unknown"
FILES = {
    "extension": ("manifest.json", "sovushka.js", "options.html", "options.css", "options.js",
                  "popup.html", "popup.js", "preferences.js", "rehearsal.js"),
    "renderer": ("runtime.js", "renderer.js", "sparks.js"),
    "studio": ("index.html", "studio.css", "preview.js", "field.js", "animation.js", "pursuit.js",
               "kinematics.js"),
}
TIERS = ("32", "48", "64", "96", "128", "192", "256", "320")
ICONS = ("16", "32", "48", "128")


def members():
    names = [name for files in FILES.values() for name in files]
    names += ["assets/" + n + ".png" for n in TIERS + ("acting", "ball", "perch", "effects", "echo")]
    names += ["icons/" + n + ".png" for n in ICONS]
    return sorted(names + ["LICENSE", "MODEL-LICENSE.md", "model.js", "engine.wasm"])


def write(name, data):
    path = OUT / name
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.is_file() or path.read_bytes() != data:
        tmp = path.with_suffix(path.suffix + ".part")
        tmp.write_bytes(data)
        tmp.replace(path)


def assemble():
    subprocess.run(["cargo", "build", "--locked", "--profile", "web", "--target", TARGET,
                    "-p", "sovushka-browser"], cwd=ROOT, check=True)
    directory = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    binary = (directory / TARGET / "web/sovushka_browser.wasm").read_bytes()
    if not binary.startswith(b"\0asm") or b"/Users/" in binary:
        raise ValueError("Unexpected release image")
    # Keep the initial content script small. The binary tables and model are
    # borrowed directly from Rust memory only when a tab gets its first input.
    for name in ("motion.bin", "owl.bin", "support.bin", "plumage.jpg", "fx.bin",
                 "letter.bin", "acting.bin"):
        if binary.count((ART / "assets" / name).read_bytes()) != 1:
            raise ValueError("Missing or repeated asset in Wasm: " + name)
    model = json.loads((ART / "model.json").read_text(encoding="utf-8"))
    for name in ("echo", "ball", "effects", "cursor"):
        folder = "icons" if name == "cursor" else "assets"
        model[name] = base64.b64encode((ART / folder / (name + ".png")).read_bytes()).decode("ascii")
    model["surface"] = (APP / "renderer/surface.glsl").read_text(encoding="utf-8")
    write("model.js", ("globalThis.OwlData=" + json.dumps(model, separators=(",", ":")) + ";\n").encode())
    write("engine.wasm", binary)
    write("LICENSE", (ROOT / "LICENSE").read_bytes())
    write("MODEL-LICENSE.md", (ART.parent / "LICENSE.md").read_bytes())
    for directory, files in FILES.items():
        for name in files:
            write(name, (APP / directory / name).read_bytes())
    for name in members():
        if name.endswith(".png"):
            write(name, (ART / name).read_bytes())


def package():
    DIST.mkdir(exist_ok=True)
    path = DIST / "Sovushka-browser.zip"
    tmp = path.with_suffix(".part")
    with zipfile.ZipFile(tmp, "w", compression=zipfile.ZIP_DEFLATED) as out:
        for name in members():
            info = zipfile.ZipInfo(name, (2027, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.create_system = 0
            out.writestr(info, (OUT / name).read_bytes())
    with zipfile.ZipFile(tmp) as archive:
        assert archive.testzip() is None
        assert archive.namelist() == members()
    tmp.replace(path)
    sha = hashlib.sha256(path.read_bytes()).hexdigest()
    path.with_suffix(".zip.sha256").write_text(f"{sha}  {path.name}\n")
    print("Packed", path.name, path.stat().st_size, sha)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assemble", action="store_true", help="Only update web/")
    args = parser.parse_args()
    os.chdir(ROOT)
    assemble()
    if not args.assemble:
        package()
        subprocess.run([sys.executable, "-B", "tools/browser/standalone.py"], check=True)
