"""Pack exactly the files listed in the repository's root .gitignore."""

import os
import re
from pathlib import Path, PurePosixPath
from tempfile import NamedTemporaryFile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[1]
PREFIX = "sovushka-cursor/"
OUTPUT = Path(os.environ.get("SOVUSHKA_DIST") or ROOT / "dist") / "Sovushka-source.zip"

_PRIVATE = {".tripo", ".aws", ".ssh", ".codex", ".git", "work", "dist", "target",
            "node_modules", "__pycache__", "credentials", "id_rsa", "id_ed25519"}
_LOCAL = {".key", ".pfx", ".p12", ".pem", ".mobileprovision", ".log", ".sqlite", ".db",
          ".wav", ".mp3", ".aac", ".flac", ".m4a", ".mp4", ".mov", ".zip"}
_CREDENTIAL = re.compile(
    rb"(?:gh[pousr]_[A-Za-z0-9_]{25,}|github_pat_[A-Za-z0-9_]{28,}|(?:AKIA|ASIA)[A-Z0-9]{16}"
    rb"|sk[-_](?:live[_-]|proj-)?[a-zA-Z0-9_-]{20,}|xox[bpaors]-[0-9a-zA-Z-]{15,}"
    rb"|-----BEGIN (?:OPENSSH |EC |DSA |RSA |ENCRYPTED )?PRIVATE KEY-----\s+[a-zA-Z0-9/+]{36,})"
)


def public_bytes(name):
    """Block common mistakes, in addition to the explicit path allowlist."""
    path = PurePosixPath(name.casefold())
    if (_PRIVATE.intersection(path.parts) or path.suffix in _LOCAL or
            any(part.startswith((".env", "._")) for part in path.parts)):
        raise ValueError(f"Local-only file in source list: {name}")
    data = (ROOT / name).read_bytes()
    for location in (ROOT, Path.home()):
        if len(location.parts) > 1:
            for encoding in ("utf-8", "utf-16le"):
                if str(location).encode(encoding) in data:
                    raise ValueError(f"Build path in source file: {name}")
    if _CREDENTIAL.search(data):
        raise ValueError(f"Possible credential in source file: {name}")
    return data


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
    # An allowlist can be internally consistent yet omit an entire workspace
    # member. Stop before replacing a usable source archive.
    required = {"Cargo.toml", "Cargo.lock", "packages/core/Cargo.toml", "packages/update/Cargo.toml",
                "apps/browser/Cargo.toml", "apps/linux/Cargo.toml", "apps/macos/Cargo.toml",
                "apps/windows/Cargo.toml"}
    missing = required.difference(files)
    if missing:
        raise ValueError(f"Missing workspace files in .gitignore: {', '.join(sorted(missing))}")
    OUTPUT.parent.mkdir(exist_ok=True, parents=True)
    with NamedTemporaryFile(dir=OUTPUT.parent, suffix=".part", delete=False) as tmp:
        path = Path(tmp.name)
    try:
        with ZipFile(path, "w") as archive:
            for name in files:
                item = ZipInfo(PREFIX + name)
                item.create_system = 3
                item.external_attr = (0o100755 if name.endswith(".sh") else 0o100644) << 16
                item.compress_type = ZIP_DEFLATED
                archive.writestr(item, public_bytes(name))
        with ZipFile(path) as archive:
            if archive.testzip() or archive.namelist() != [PREFIX + name for name in files]:
                raise ValueError("Invalid source archive")
        path.replace(OUTPUT)
    finally:
        path.unlink(missing_ok=True)
    print(f"Packed {len(files)} files in {OUTPUT.name} ({OUTPUT.stat().st_size} bytes)")


if __name__ == "__main__":
    package()
