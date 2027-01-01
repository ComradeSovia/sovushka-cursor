"""Check the local release set without installing it or running package scripts."""
from hashlib import sha256
from io import BytesIO
from pathlib import PurePosixPath
import subprocess
import tarfile

from distribute import DESKTOP, DIST, PACKAGE, RELEASE, TEMPLATES, install_files, mode, run
from package import APP, NAME, inspect


def read_files(archive, arch=False):
    items = {}
    seen = set()
    for entry in archive:
        path = PurePosixPath(entry.name)
        if path.is_absolute() or ".." in path.parts or path in seen:
            raise ValueError(f"Unexpected member {entry.name}")
        seen.add(path)
        if entry.isdir():
            continue
        name = path.as_posix()
        if not entry.isfile() or entry.uid or entry.gid:
            raise ValueError(f"Expected a regular root-owned file for {name}")
        if arch and name in (".PKGINFO", ".BUILDINFO", ".MTREE"):
            continue
        if entry.mode != mode(name):
            raise ValueError(f"Unexpected mode for {name}")
        items[name] = sha256(archive.extractfile(entry).read()).hexdigest()
    if arch and not all(PurePosixPath(p) in seen for p in (".PKGINFO", ".BUILDINFO", ".MTREE")):
        raise ValueError("Missing pacman metadata")
    return items


def verify():
    run(["desktop-file-validate", TEMPLATES / f"{DESKTOP}.desktop"])
    run(["appstreamcli", "validate", "--no-net", TEMPLATES / f"{DESKTOP}.metainfo.xml"])
    portable = DIST / f"{NAME}.tar.gz"
    with tarfile.open(portable, "r:gz") as archive:
        files = {}
        for entry in archive:
            path = PurePosixPath(entry.name).relative_to(NAME)
            if not entry.isfile() or ".." in path.parts or path.as_posix() in files:
                raise ValueError(f"Unexpected member {entry.name}")
            files[path.as_posix()] = archive.extractfile(entry).read()
    inspect(files["Sovushka"])
    if files["Install.sh"] != (APP / "Install.sh").read_bytes():
        raise ValueError("Outdated per-user installer")
    recorded = files["SHA256.txt"].decode().split()[0]
    if sha256(files["Sovushka"]).hexdigest() != recorded:
        raise ValueError("Invalid portable binary checksum")
    if files["README.md"] != (APP / "STEAMOS.md").read_bytes():
        raise ValueError("Outdated portable README")
    expected = {name: sha256(data).hexdigest() for name, data in install_files(files).items()}
    deb = DIST / f"{PACKAGE}_{RELEASE}_amd64.deb"
    rpm = DIST / f"{PACKAGE}-{RELEASE}.x86_64.rpm"
    arch = DIST / f"{PACKAGE}-{RELEASE}-x86_64.pkg.tar.zst"
    for package in (deb, rpm, arch):
        command = (["dpkg-deb", "--fsys-tarfile", package] if package == deb else
                   ["bsdtar", "-cf", "-", "--format", "ustar", "@" + str(package)])
        raw = run(command, stdout=subprocess.PIPE).stdout
        with tarfile.open(fileobj=BytesIO(raw), mode="r:") as archive:
            items = read_files(archive, package == arch)
        if expected != items:
            changed = [key for key in expected.keys() | items.keys() if items.get(key) != expected.get(key)]
            raise ValueError(f"Incorrect payload in {package.name}: {sorted(changed)}")
        print(f"PASS {package.name} ({len(items)} files)")
    print(f"Matching Linux executable: {recorded}")


if __name__ == "__main__":
    verify()
