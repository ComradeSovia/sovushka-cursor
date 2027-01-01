"""Only archive explicit project assets. Keep credentials and temporary profiles out."""

import sys
import subprocess
import zipfile
from pathlib import Path

dist = Path("dist")


def archive(name, entries):
    dist.mkdir(exist_ok=True)
    target = dist / name
    with zipfile.ZipFile(
        target.with_suffix(".part"), "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6
    ) as dst:
        for path, dest in sorted(entries):
            if not path.is_file():
                raise FileNotFoundError(path)
            dst.write(path, str(dest))
    target.with_suffix(".part").replace(target)
    print("Packed", name, target.stat().st_size)


def browser():
    subprocess.run([sys.executable, "-B", "tools/browser/build.py"], check=True)


def editable():
    paths = [
        Path("LICENSE"),
        dist / "Sovushka.glb",
        dist / "Sovushka.blend",
        Path("art/rigged/rig.json"),
        Path("art/rigged/RIG.md"),
        Path("reports/actions.png"),
        Path("reports/tumble.png"),
        Path("reports/acting.png"),
        Path("reports/ground.png"),
        Path("reports/comparison.png"),
        Path("reports/expressions.png"),
        Path("reports/sizes.png"),
        Path("reports/angles.png"),
        Path("reports/views.png"),
        Path("reports/turn.png"),
        Path("reports/geometry.json"),
        Path("reports/validation.json"),
        Path("reports/blender.json"),
    ]
    entries = [(p, Path("Sovushka") / p.name) for p in paths]
    entries.append((Path("art/LICENSE.md"), Path("Sovushka/MODEL-LICENSE.md")))
    for path in Path("work/rig").glob("*.png"):
        if path.stem in {"Rest", "Tap", "Glide", "Sleep", "Hold", "Kick", "Roll", "Preen", "Tug", "Glance", "Walk", "Run", "Slide", "Blink"}:
            entries.append((path, Path("Sovushka/renders") / path.name))
    archive("Sovushka-rigged.zip", entries)


def project():
    subprocess.run([sys.executable, "-B", "tools/source.py"], check=True)


if __name__ == "__main__":
    commands = {"browser": browser, "rigged": editable, "source": project}
    for cmd in sys.argv[1:] or list(commands):
        commands[cmd]()
