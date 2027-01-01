"""Package the verified app without Finder records or build-account metadata.

Only reads a freshly built, unsigned, script-free component package from
package.sh. Signing and notarization of a release installer must happen last.
"""

from gzip import GzipFile
from pathlib import Path
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED


def run(*cmd, cwd=None):
    return subprocess.run(cmd, check=True, stdout=subprocess.PIPE, cwd=cwd).stdout


def require(condition, message):
    if not condition:
        raise ValueError(message)


def app_files(app):
    entries = {}
    for entry in [app, *sorted(app.rglob("*"))]:
        name = entry.relative_to(app.parent).as_posix()
        require(not entry.is_symlink() and (entry.is_dir() or entry.is_file()),
                f"Unexpected app entry {name}")
        require(not any(p.startswith(".") for p in Path(name).parts), "Hidden app entry")
        if entry.is_file():
            data = entry.read_bytes()
            for marker in (b"/Users/", b"/private/var/folders/", b"com.apple.provenance",
                           b"com.apple.quarantine", b"com.apple.metadata:kMDItemWhereFroms"):
                require(marker not in data, f"Local metadata in {name}")
        entries[name] = entry
    return entries


def zip_app(entries, output):
    # Avoid local Unix UID/GID fields in both ZIP headers.
    with ZipFile(output, "w") as archive:
        for name, file in entries.items():
            directory = file.is_dir()
            mode = (stat.S_IFDIR | 0o755) if directory else (stat.S_IFREG | (file.stat().st_mode & 0o755))
            info = ZipInfo(name + ("/" if directory else ""), (2027, 1, 1, 0, 0, 0))
            info.external_attr = (mode << 16) | (0x10 if directory else 0)
            info.create_system = 3
            info.compress_type = ZIP_DEFLATED
            archive.writestr(info, b"" if directory else file.read_bytes())
    with ZipFile(output) as archive:
        require(not archive.testzip() and len(archive.infolist()) == len(entries), "Invalid Mac ZIP")
        for item in archive.infolist():
            file = entries[item.filename.rstrip("/")]
            require(not item.extra and not item.comment, "Unexpected ZIP metadata")
            if not item.is_dir():
                require(archive.read(item) == file.read_bytes(), "Mac ZIP file changed")


def copy_payload(src, dest, entries):
    # pkgbuild's gzip payload is a portable ASCII (odc) cpio archive.
    # Preserve the signed file contents. Reject unrecognized formats and
    # never silently copy account IDs or extra files from the build host.
    seen = set()
    total = 0
    with GzipFile(src, "rb") as unpacked, GzipFile(dest, "wb", mtime=0) as packed:
        while True:
            header = unpacked.read(76)
            require(len(header) == 76 and header[:6] == b"070707", "Unsupported pkgbuild payload")
            length, size = int(header[59:65], 8), int(header[65:76], 8)
            name = unpacked.read(length)
            require(name.endswith(b"\0"), "Unterminated package path")
            body = unpacked.read(size)
            require(len(body) == size, "Truncated package payload")
            path = name[:-1].decode("utf-8")
            if path == "TRAILER!!!":
                require(size == 0 and not unpacked.read().strip(b"\0"), "Unexpected trailer data")
                packed.write(header + name)
                packed.write(b"\0" * (-packed.tell() % 512))
                break
            if Path(path).name.startswith("._"):
                continue
            require(int(header[24:30], 8) == int(header[30:36], 8) == 0, "Non-root package owner")
            require(path not in seen, "Duplicate file in package")
            if path != ".":
                require(path.startswith("./") and path[2:] in entries, "Unknown package path")
                entry = entries[path[2:]]
                require(body == (b"" if entry.is_dir() else entry.read_bytes()), "App file changed")
            seen.add(path)
            total += size
            packed.write(header + name + body)
    require(seen == {"."} | {"./" + name for name in entries}, "Incomplete package")
    return seen, total


def component(stage, entries, tmp):
    raw = stage / "raw.pkg"
    run("xar", f"--dump-toc={tmp / 'input.xml'}", "-f", raw)
    tree = ET.parse(tmp / "input.xml")
    require(not tree.findall(".//signature") and not tree.findall(".//x-signature"),
            "Expected an unsigned installer")
    names = {node.text for node in tree.findall("toc/file/name")}
    require(names == {"Bom", "Payload", "PackageInfo"}, "Only single, script-free packages are supported")
    clean = tmp / "clean"
    clean.mkdir()
    run("xar", "-xf", raw, cwd=tmp)
    paths, total = copy_payload(tmp / "Payload", clean / "Payload", entries)
    listing = run("lsbom", tmp / "Bom").decode().splitlines()
    records = [line for line in listing if line.split("\t")[0] in paths]
    require(len(records) == len(paths), "Incomplete bill of materials")
    (tmp / "list").write_text("\n".join(records) + "\n")
    run("mkbom", "-i", tmp / "list", clean / "Bom")
    require(run("lsbom", clean / "Bom").decode().splitlines() == records, "Inconsistent bill of materials")
    meta = ET.parse(tmp / "PackageInfo")
    payload = meta.find("payload")
    payload.set("numberOfFiles", str(len(paths)))
    payload.set("installKBytes", str((total + 1023) // 1024))
    meta.write(clean / "PackageInfo", encoding="utf-8", xml_declaration=True)
    # Distribution mode excludes user, group and extended attribute records.
    out = stage / "Sovushka-macOS.pkg"
    run("xar", "--distribution", "--no-compress", "^Payload$", "-cf", out,
        "Bom", "Payload", "PackageInfo", cwd=clean)
    run("xar", f"--dump-toc={tmp / 'release.xml'}", "-f", out)
    released = ET.parse(tmp / "release.xml")
    for prop in ("uid", "gid", "user", "group", "ea", "acl"):
        require(not released.findall(f".//{prop}"), f"Unexpected XAR property {prop}")
    require({n.text for n in released.findall("toc/file/name")} == names, "Incomplete XAR")


def main():
    stage = Path(sys.argv[1]).resolve()
    entries = app_files(stage / "Sovushka.app")
    with TemporaryDirectory(dir=stage) as scratch:
        component(stage, entries, Path(scratch))
        zip_app(entries, stage / "Sovushka-macOS.zip")


if __name__ == "__main__":
    main()
