"""Pack exactly the files listed in the repository's root .gitignore."""

from pathlib import Path, PurePosixPath
from tempfile import NamedTemporaryFile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
PREFIX = "sovushka-cursor/"
OUTPUT = ROOT / "dist/Sovushka-source.zip"


def members():
    """Only literal paths are supported. List each directory before its files."""
    lines = (ROOT / ".gitignore").read_text(encoding="utf-8").splitlines()
    rules = [s for s in lines if s and not s.startswith("#")]
    if not rules or rules[0] != "*":
        raise ValueError("The first rule must ignore all files")
    dirs = {ROOT}
    files = []
    seen = set()
    for rule in rules[1:]:
        name = rule[2:].rstrip("/")
        path = PurePosixPath(name)
        if (not rule.startswith("!/") or not name or path.is_absolute()
                or name != path.as_posix() or ".." in path.parts
                or any(c in name for c in "*?[]\\:") or name.casefold() in seen):
            raise ValueError(f"Expected a unique literal project path: {rule}")
        seen.add(name.casefold())
        entry = ROOT / path
        if entry.parent not in dirs or entry.is_symlink():
            raise ValueError(f"Unexpected directory or symbolic link: {name}")
        if rule.endswith("/") and entry.is_dir():
            dirs.add(entry)
        elif not rule.endswith("/") and entry.is_file():
            files.append(name)
        else:
            raise FileNotFoundError(name)
    return sorted(files)


def package():
    files = members()
    OUTPUT.parent.mkdir(exist_ok=True)
    with NamedTemporaryFile(dir=OUTPUT.parent, suffix=".part", delete=False) as tmp:
        path = Path(tmp.name)
    try:
        with ZipFile(path, "w") as archive:
            for name in files:
                item = ZipInfo(PREFIX + name)
                item.create_system = 3
                item.external_attr = (0o100755 if name.endswith(".sh") else 0o100644) << 16
                item.compress_type = ZIP_DEFLATED
                archive.writestr(item, (ROOT / name).read_bytes())
        with ZipFile(path) as archive:
            if archive.testzip() or archive.namelist() != [PREFIX + name for name in files]:
                raise ValueError("Invalid source archive")
        path.replace(OUTPUT)
    finally:
        path.unlink(missing_ok=True)
    print(f"Packed {len(files)} files in {OUTPUT.name} ({OUTPUT.stat().st_size} bytes)")


if __name__ == "__main__":
    package()
