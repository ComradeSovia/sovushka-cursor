"""Pack a native x86-64 ELF, the user guide, attribution and checksums."""
import gzip
from hashlib import sha256
from io import BytesIO
import os
from pathlib import Path
import struct
import sys
import tarfile
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/linux"
DIST = Path(os.environ.get("SOVUSHKA_DIST") or ROOT / "dist")
NAME = "Sovushka-SteamOS-x86_64"


def inspect(binary):
    if binary[:7] != b"\x7fELF\x02\x01\x01" or struct.unpack_from("<HH", binary, 16) != (3, 62):
        raise ValueError("Expected an x86-64 position-independent Linux executable")
    offset, = struct.unpack_from("<Q", binary, 32)
    width, count = struct.unpack_from("<HH", binary, 54)
    headers = [struct.unpack_from("<IIQQQQQQ", binary, offset + width*i) for i in range(count)]
    if not any(t == 0x6474e551 and not flags & 1 for t, flags, *_ in headers):
        raise ValueError("Expected a non-executable stack")
    if not any(t == 0x6474e552 for t, *_ in headers):
        raise ValueError("Expected a read-only relocation segment")
    if not any(t == 3 and binary[start:start+n] == b"/lib64/ld-linux-x86-64.so.2\0"
               for t, _, start, _, _, n, *_ in headers):
        raise ValueError("Unexpected Linux interpreter")
    for marker in (b"libQt6Widgets.so.6", b"libwayland-client.so.0", b"libQt6Network.so.6",
                   b"libX11.so.6", b"libXi.so.6", b"libXext.so.6"):
        if marker + b"\0" not in binary:
            raise ValueError(f"Missing desktop dependency: {marker!r}")


def notice(path):
    text = ET.parse(path).findtext("copyright")
    if not text:
        raise ValueError(f"Missing protocol notice in {path.name}")
    return (text.strip() + "\n").encode()


def payload(exe, xdg):
    binary = exe.read_bytes()
    inspect(binary)
    protocols = [xdg.parents[1] / "viewporter/viewporter.xml"]
    protocols.extend(APP / "protocols" / (name + "-v1.xml") for name in (
        "ext-image-capture-source", "ext-image-copy-capture", "ext-foreign-toplevel-list",
    ))
    items = {
        "Sovushka": binary,
        "Install.sh": (APP / "Install.sh").read_bytes(),
        "README.md": (APP / "STEAMOS.md").read_bytes(),
        "Sovushka.png": (ROOT / "art/runtime/icons/128.png").read_bytes(),
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
        "MODEL-LICENSE.md": (ROOT / "art/LICENSE.md").read_bytes(),
        "SHA256.txt": f"{sha256(binary).hexdigest()}  Sovushka\n".encode(),
        "licenses/wlr-layer-shell.txt": notice(APP / "protocols/wlr-layer-shell-unstable-v1.xml"),
        "licenses/xdg-shell.txt": notice(xdg),
        "licenses/wayland.txt": b"\n".join(
            path.stem.encode() + b"\n" + notice(path) for path in protocols
        ),
    }
    for name in ("rust.txt", "rust-library.html"):
        items["licenses/" + name] = (ROOT / "apps/windows/licenses" / name).read_bytes()
    items["licenses/updates.txt"] = (ROOT / "packages/update/licenses/updates.txt").read_bytes()
    for data in items.values():
        for marker in (b"/Users/", str(ROOT).encode(), b"-----BEGIN PRIVATE KEY-----",
                       b"ghp_", b"github_pat_"):
            if len(marker) > 1 and marker in data:
                raise ValueError("Private build path or credential in release")

    return items


def package(exe, xdg):
    items = payload(exe, xdg)
    DIST.mkdir(parents=True, exist_ok=True)
    path = DIST / (NAME + ".tar.gz")
    temp = path.with_suffix(".part")
    with temp.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0) as stream:
        with tarfile.open(fileobj=stream, mode="w", format=tarfile.USTAR_FORMAT) as archive:
            for name, data in sorted(items.items()):
                member = tarfile.TarInfo(f"{NAME}/{name}")
                member.size = len(data)
                member.mode = 0o755 if name in ("Sovushka", "Install.sh") else 0o644
                archive.addfile(member, BytesIO(data))
    with tarfile.open(temp, mode="r:gz") as archive:
        if archive.getnames() != [f"{NAME}/{name}" for name in sorted(items)]:
            raise ValueError("Archive member list changed")
        for member in archive:
            name = member.name[len(NAME)+1:]
            if not member.isfile() or archive.extractfile(member).read() != items[name]:
                raise ValueError(f"Invalid file: {name}")
            if member.mode != (0o755 if name in ("Sovushka", "Install.sh") else 0o644):
                raise ValueError(f"Invalid permissions: {name}")
    os.replace(temp, path)
    digest = sha256(path.read_bytes()).hexdigest()
    Path(str(path) + ".sha256").write_text(f"{digest}  {path.name}\n")
    print(f"PASS: {path.name}  {path.stat().st_size} bytes  {digest}")


if __name__ == "__main__":
    package(Path(sys.argv[1]), Path(sys.argv[2]))
