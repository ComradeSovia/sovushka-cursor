"""Build separate portable companions and explicitly opted-in cursor experiments."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import struct
import zipfile

ROOT = Path(__file__).resolve().parents[2]
WIN = ROOT / "apps/windows"
DIST = Path(os.environ.get("SOVUSHKA_DIST") or ROOT / "dist")
NAME = "Sovushka-Windows-x64"
LAB = "Sovushka-Windows-x64-Cursor-Lab"


def imports(binary, start):
    """Read PE32+ name thunks, excluding strings used by help or tests."""
    header = start + 24
    count, = struct.unpack_from("<H", binary, start + 6)
    optional, = struct.unpack_from("<H", binary, start + 20)
    sections = [
        struct.unpack_from("<4I", binary, header + optional + i * 40 + 8)
        for i in range(count)
    ]

    def offset(rva):
        for _, va, size, pos in sections:
            if va <= rva < va + size:
                return pos + rva - va
        raise ValueError(f"Unmapped import address {rva}")

    table, length = struct.unpack_from("<II", binary, header + 120)
    start = offset(table)
    names = set()
    for i in range(start, start + length, 20):
        lookup, _, _, module, address = struct.unpack_from("<5I", binary, i)
        if not module:
            return names
        cursor = offset(lookup or address)
        while True:
            thunk, = struct.unpack_from("<Q", binary, cursor)
            if not thunk:
                break
            cursor += 8
            if thunk & (1 << 63):
                continue
            pos = offset(thunk) + 2
            names.add(binary[pos:binary.index(b"\0", pos)].decode("ascii"))
    raise ValueError("Incomplete import directory")


def inspect(binary, lab=False):
    assert binary[:2] == b"MZ"
    start, = struct.unpack_from("<I", binary, 60)
    assert binary[start:start+4] == b"PE\0\0"
    machine, = struct.unpack_from("<H", binary, start + 4)
    magic, = struct.unpack_from("<H", binary, start + 24)
    subsystem, = struct.unpack_from("<H", binary, start + 24 + 68)
    assert (machine, magic, subsystem) == (0x8664, 0x20B, 2)
    names = imports(binary, start)
    if ("SetSystemCursor" in names) != lab:
        raise ValueError("Cursor experiment and package type do not match.")
    if not lab and b"SetSystemCursor\0" in binary:
        raise ValueError("Cursor replacement found in standard build.")
    for symbol in (
        "UpdateLayeredWindow", "SetWindowPos", "RegisterRawInputDevices", "GetRawInputData",
        "Shell_NotifyIconW", "SetWaitableTimer", "WTSRegisterSessionNotification",
        "WinHttpSendRequest", "WinHttpQueryHeaders", "WinHttpReceiveResponse",
    ):
        assert symbol in names, symbol
    for symbol in (
        # Early Windows 10 cannot resolve these imports at startup.
        "GetDpiForWindow", "AdjustWindowRectExForDpi", "GetDpiForSystem",
        "SetCursorPos", "ShowCursor", "SetCursor",
        "SetWindowsHookExW", "SendInput", "GetAsyncKeyState", "timeBeginPeriod",
        "RegSetValueExW", "RegSetKeyValueW",
        "WinHttpReadData", "URLDownloadToFileW", "URLDownloadToFileA",
    ):
        if symbol in names:
            raise ValueError(f"Unexpected desktop API: {symbol}")
    assert b"PerMonitorV2, PerMonitor" in binary
    assert b"{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}" in binary
    assert "Copyright (c) 2026 Comrade Sovia".encode("utf-16le") in binary
    assert b"asInvoker" in binary
    assert b"uiAccess=\"false\"" in binary
    assert b"/Users/" not in binary


def zipped(path, contents):
    part = path.with_suffix(".part")
    with zipfile.ZipFile(part, "w", zipfile.ZIP_DEFLATED, compresslevel=8) as archive:
        for name, data in sorted(contents.items()):
            item = zipfile.ZipInfo(name, (2027, 1, 1, 0, 0, 0))
            item.create_system = 0
            item.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(item, data)
    with zipfile.ZipFile(part) as archive:
        assert archive.testzip() is None
        assert set(archive.namelist()) == set(contents)
        for name, data in contents.items():
            assert archive.read(name) == data
            assert not ({".tripo", "work", "target", ".git", "..", ".env"} & set(Path(name).parts))
    os.replace(part, path)
    digest = sha256(path.read_bytes()).hexdigest()
    print(f"{path.name}  {path.stat().st_size} bytes  {digest}")
    path.with_suffix(".zip.sha256").write_text(f"{digest}  {path.name}\n")


def contents(binary, lab):
    inspect(binary, lab)
    name = LAB if lab else NAME
    digest = sha256(binary).hexdigest()
    members = {
        "Sovushka.exe": binary,
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
        "MODEL-LICENSE.md": (ROOT / "art/LICENSE.md").read_bytes(),
        "README.md": (WIN / "WINDOWS.md").read_bytes(),
        "SHA256.txt": f"{digest}  Sovushka.exe\r\n".encode(),
    }
    if lab:
        guide = (WIN / "CURSOR-LAB.md").read_bytes()
        members["CURSOR-LAB.md"] = guide
    for license_name in ("llvm.txt", "rust-library.html", "rust.txt", "windows-rs.txt"):
        members[f"licenses/{license_name}"] = (WIN / "licenses" / license_name).read_bytes()
    members["licenses/updates.txt"] = (ROOT / "packages/update/licenses/updates.txt").read_bytes()
    for data in members.values():
        for marker in ("/Users/", str(ROOT), str(Path.home()), "ghp_", "github_pat_", "-----BEGIN PRIVATE KEY-----"):
            if marker in ("/", "."):
                continue
            if any(marker.encode(enc) in data for enc in ("utf-8", "utf-16le")):
                raise ValueError("A local path or secret is present in the release.")
    return {f"{name}/{k}": v for k, v in members.items()}


def verify(path, lab=False):
    name = LAB if lab else NAME
    expected = f"{sha256(path.read_bytes()).hexdigest()}  {path.name}"
    if path.name != name + ".zip" or path.with_suffix(".zip.sha256").read_text().strip() != expected:
        raise ValueError(f"{name} checksum or filename mismatch")
    with zipfile.ZipFile(path) as archive:
        binary = archive.read(f"{name}/Sovushka.exe")
        wanted = contents(binary, lab)
        if sorted(archive.namelist()) != sorted(wanted) or archive.testzip() is not None:
            raise ValueError("Unexpected archive members")
        for key, value in wanted.items():
            if archive.read(key) != value:
                raise ValueError(f"Stale package member: {key}")
    print(f"PASS: {name}  {len(binary)} bytes  {sha256(binary).hexdigest()}")


def package(exe, lab=False):
    binary = exe.read_bytes()
    members = contents(binary, lab)
    DIST.mkdir(exist_ok=True, parents=True)
    path = DIST / ((LAB if lab else NAME) + ".zip")
    zipped(path, members)
    verify(path, lab)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path)
    parser.add_argument("--cursor-lab", action="store_true", help="Require a build with cursor-lab.")
    parser.add_argument("--verify", action="store_true", help="Verify an existing ZIP and checksum.")
    args = parser.parse_args()
    if args.verify:
        verify(args.path, args.cursor_lab)
    else:
        package(args.path, args.cursor_lab)
