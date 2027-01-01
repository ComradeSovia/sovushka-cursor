"""Create the exact list of desktop updates for the current stable version."""
import argparse
from hashlib import sha256
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
VERSION = re.search(r'^version = "(\d+\.\d+\.\d+)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
ASSETS = {
    "macos": "Sovushka-macOS.pkg",
    "windows": "Sovushka-Setup-x64.exe",
    "deb": f"sovushka-cursor_{VERSION}-1_amd64.deb",
    "rpm": f"sovushka-cursor-{VERSION}-1.x86_64.rpm",
    "arch": f"sovushka-cursor-{VERSION}-1-x86_64.pkg.tar.zst",
    "portable": "Sovushka-SteamOS-x86_64.tar.gz",
}


def generate(folder):
    lines = ["Sovushka Cursor update 1", f"version {VERSION}"]
    for platform, name in ASSETS.items():
        path = folder / name
        if not path.is_file() or path.is_symlink() or not 1_000_000 <= path.stat().st_size <= 160 * 1024**2:
            raise ValueError(f"Missing or invalid package: {name}")
        data = path.read_bytes()
        lines.append(f"{platform} {sha256(data).hexdigest()} {len(data)} {name}")
    return ("\n".join(lines) + "\n").encode("ascii")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("directory", type=Path)
    cli.add_argument("--check", action="store_true", help="Compare the manifest with the final packages")
    args = cli.parse_args()
    output = args.directory / "Sovushka-update.txt"
    expected = generate(args.directory)
    if args.check:
        if output.read_bytes() != expected:
            raise SystemExit("Package list or package bytes changed since signing")
    else:
        if (args.directory / "Sovushka-update.sig").exists():
            raise SystemExit("Refusing to overwrite a signed release. Use a new directory.")
        with output.open("xb") as file:
            file.write(expected)
    print(f"Matched {len(ASSETS)} installers for Sovushka Cursor {VERSION}.")
