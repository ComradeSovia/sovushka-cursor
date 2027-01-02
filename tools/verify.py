"""Dependency-free checks for the packaged offline assets, skin and browser code."""

import base64
import hashlib
import json
import math
import os
from pathlib import Path
import plistlib
import re
import struct
import subprocess
import sys
import zipfile

WEB = Path("web")
ART = Path("art/runtime")
BROWSER = Path("apps/browser")
ASSETS = ART / "assets"
DIST = Path(os.environ.get("SOVUSHKA_DIST") or "dist")
RIG = Path("art/rigged")
SIZES = (32, 48, 64, 96, 128, 192, 256, 320)
VERSION = "0.11.1"
AUTHORING = (RIG / "rig.json").is_file()
META = json.loads(((RIG / "rig.json") if AUTHORING else (ART / "model.json")).read_text())
NAMES = [a[0] for a in META["tracks"]]
BONES = [b["name"] for b in META["bones"]] if AUTHORING else []


def check_png(path, w, h):
    with path.open("rb") as f:
        header = f.read(24)
    assert header[:8] == b"\x89PNG\r\n\x1a\n", path
    assert struct.unpack_from(">II", header, 16) == (w, h), path


def english_surfaces():
    # Check source strings as well as shipped layouts. The browser has no
    # localization fetch, so labels are available even during a cold start.
    for path in [
        WEB / "index.html", WEB / "options.html", WEB / "popup.html",
        Path("apps/browser/starpost/index.html"), DIST / "Sovushka.html", DIST / "Sovushka-liquid.html",
    ]:
        assert '<html lang="en"' in path.read_text()[:250], path
    for path in [
        Path("apps/macos/src/settings.h"), Path("apps/macos/src/mac.m"), Path("apps/macos/src/behavior.h"), Path("apps/macos/src/scene.h"),
        Path("tools/duet.m"), Path("tools/duet-input.h"), Path("apps/windows/src/platform/ui.rs"),
        *Path("apps/windows/src/platform/ui").rglob("*.rs"),
        WEB / "popup.html", WEB / "popup.js",
        WEB / "options.html", WEB / "options.js", WEB / "rehearsal.js", WEB / "index.html",
        Path("apps/browser/starpost/en.json"), *Path("tools").rglob("*.en.json"),
    ]:
        text = path.read_text()
        if path.suffix == ".json":
            text = str(json.loads(text))
        assert not re.search(r"[\u3400-\u9fff]", text), path
        if path.stem in ("popup", "options"):
            assert "fetch(" not in text and "data-ui=" not in text, path
    for folder in (WEB, Path("apps/browser/starpost"), Path("tools")):
        assert not list(folder.rglob("*zh.json")), folder
    print("PASS: English settings, menus, extension, scenes and demo captions.")


class Model:
    def __init__(self, path):
        raw = path.read_bytes()
        magic, version, total, length, chunk = struct.unpack_from("<4sIIII", raw)
        assert (
            magic == b"glTF"
            and version == 2
            and total == len(raw)
            and chunk == 0x4E4F534A
        )
        self.doc = json.loads(raw[20 : 20 + length])
        n, tag = struct.unpack_from("<II", raw, 20 + length)
        assert tag == 0x004E4942 and n == len(raw) - 28 - length
        self.bin = memoryview(raw)[28 + length :]
        assert len(self.bin) == self.doc["buffers"][0]["byteLength"]
        for view in self.doc["bufferViews"]:
            start = view.get("byteOffset", 0)
            assert start % 4 == 0 and start + view["byteLength"] <= len(self.bin)

    def view(self, k):
        v = self.doc["bufferViews"][k]
        start = v.get("byteOffset", 0)
        return self.bin[start : start + v["byteLength"]]

    def accessor(self, index):
        acc = self.doc["accessors"][index]
        view = self.view(acc["bufferView"])
        ct = {5121: "B", 5123: "H", 5126: "f"}[acc["componentType"]]
        length = {"VEC2": 2, "VEC3": 3, "VEC4": 4, "SCALAR": 1, "MAT4": 16}[acc["type"]]
        fmt = "<" + str(length) + ct
        assert acc["count"] * struct.calcsize(fmt) == len(view)
        return struct.iter_unpack(fmt, view)

    def image(self, i):
        return self.view(self.doc["images"][i]["bufferView"])


def rig():
    path = Path(META["source"])
    assert hashlib.sha256(path.read_bytes()).hexdigest() == META["sha256"]
    original = Model(path)
    model = Model(DIST / "Sovushka.glb")
    d = model.doc
    assert Path("art/Sovushka.glb").read_bytes() == (DIST / "Sovushka.glb").read_bytes()
    assert "Comrade Sovia | CC BY 4.0" in d["asset"]["copyright"]
    assert not re.search(r"[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}", json.dumps(d))
    assert len(d["skins"]) == len(d["meshes"]) == 1 and len(d["images"]) == 3
    for i in range(3):
        assert original.image(i) == model.image(i)
    assert len(d["animations"]) == 39
    assert [a["name"] for a in d["animations"]] == NAMES + [
        "TapLeftWing",
        "TiltLeftWing",
        "HoldLeftWing",
        "SleepRight",
        "WakeRight",
        "RollRight",
        "StumbleRight",
        "KickLeftBoot",
        "CurlRight",
        "RiseRight",
        "GlanceRight",
        "TugLeftWing",
        "SlideRight",
    ]
    skin = d["skins"][0]
    assert len(BONES) == 36 and [d["nodes"][i]["name"] for i in skin["joints"]] == BONES
    assert len(list(model.accessor(skin["inverseBindMatrices"]))) == len(BONES)
    counts = []
    total = 0
    for prim in d["meshes"][0]["primitives"]:
        attrs = prim["attributes"]
        assert {"POSITION", "NORMAL", "JOINTS_0", "WEIGHTS_0"} <= set(attrs)
        n = d["accessors"][attrs["POSITION"]]["count"]
        assert all(d["accessors"][k]["count"] == n for k in attrs.values())
        assert d["accessors"][attrs["WEIGHTS_0"]].get("normalized")
        for weight, joint in zip(
            model.accessor(attrs["WEIGHTS_0"]), model.accessor(attrs["JOINTS_0"])
        ):
            assert sum(weight) == 255 and max(joint) < len(BONES) and weight[0] > 0
            assert all(w or not j for j, w in zip(joint, weight))
        if prim["material"] == 0:
            assert {"TEXCOORD_0", "TANGENT"} <= set(attrs)
            for tangent in model.accessor(attrs["TANGENT"]):
                assert abs(math.hypot(*tangent[:3]) - 1) < 1e-5 and abs(tangent[3]) == 1
        for indices in model.accessor(prim["indices"]):
            assert indices[0] < n
        total += n
        counts.append(d["accessors"][prim["indices"]]["count"])
    assert (
        counts[0] == 44844 * 3
        and sum(counts) == META["indices"]
        and total == META["vertices"]
    )
    for action in d["animations"]:
        channels = action["channels"]
        targets = {(ch["target"]["node"], ch["target"]["path"]) for ch in channels}
        assert len(channels) == len(targets) and (0, "scale") in targets
        for ch in channels:
            target = ch["target"]
            sampler = action["samplers"][ch["sampler"]]
            times = [t for (t,) in model.accessor(sampler["input"])]
            assert all(abs(t - j / 25) < 1e-5 for j, t in enumerate(times))
            values = list(model.accessor(sampler["output"]))
            assert len(values) == len(times)
            assert all(math.isfinite(x) for v in values for x in v)
            if target["path"] == "rotation":
                assert all(abs(math.hypot(*q) - 1) < 1e-5 for q in values)
            if target["node"] >= META["lashes"][0][0]:
                assert sampler["interpolation"] == "STEP"
    print(
        "PASS: original materials, indexed mesh, 36 joints, normalized weights and 39 animation clips."
    )


def runtime():
    check_png(ASSETS / "acting.png", 1728, 1728)
    if AUTHORING:
        for size in (1024, 2048):
            check_png(Path(f"art/rigged/albedo-{size}.png"), size, size)
    acting = (ASSETS / "acting.bin").read_bytes()
    props = (ASSETS / "letter.bin").read_bytes()
    assert len(acting) == 2 * 327 * 724
    assert len(props) == 273 * 3 * 32
    # Check every face mask and basis against the authored root and head
    # scales in skeleton.py. The rounded entries use signed Q1.14.
    masks = set()
    for key in struct.iter_unpack("<362h", acting):
        masks.add(key[1])
        assert 0 <= key[1] < 256
        for i in range(2, 362, 4):
            joint = (i - 2) // 12
            scale = 0.933 * (1.16 if joint in (4, 7, 16, 17, 26, 27, 28, 29) else 1)
            assert abs(math.hypot(*key[i:i + 3]) - 16384 * scale) < 2
    assert any(v & 64 for v in masks) and any(v & 128 for v in masks)
    assert acting[:len(acting) // 2] != acting[len(acting) // 2:]
    assert set(props[20::32]) == {36, 37}
    for i in range(0, len(props), 96):
        assert len(set(props[i + 20:i + 96:32])) == 1
        for j in range(i, i + 96, 32):
            assert all(math.isfinite(v) for v in struct.unpack_from("<3f", props, j))
            assert abs(math.hypot(*struct.unpack_from("<3b", props, j + 12)) - 127) < 1
            assert props[j + 24:j + 28] == bytes([255, 0, 0, 0]) and props[j + 31] == 255
    for n in SIZES:
        dx = 3 if n == 32 else 8 if n == 64 else round(n * 0.15) - 1
        dy = 2 if n == 32 else round(n * 0.112) - 1
        w, h = n * 3 // 2 - 2 * dx, n * 3 // 2 - 2 * dy
        check_png(ASSETS / f"{n}.png", w * 12, h * 15)
    check_png(ASSETS / "echo.png", 640, 320)
    check_png(ASSETS / "ball.png", 216, 216)
    for n in [16, 32, 48, 128]:
        check_png(WEB / f"icons/{n}.png", n, n)
    check_png(ASSETS / "effects.png", 768, 384)
    assert (ASSETS / "fx.bin").stat().st_size == META["half"] * 2 * 12 * 12
    mesh = (ASSETS / "owl.bin").read_bytes()
    db = json.loads(
        ((ART / "mesh.js") if AUTHORING else (WEB / "model.js"))
        .read_text()
        .split("globalThis.OwlData=", 1)[1]
        .strip()
        .rstrip(";")
    )
    for key in [
        "version",
        "vertices",
        "indices",
        "bodyIndices",
        "tracks",
        "fps",
        "half",
        "stride",
        "head",
        "lid",
        "lashes",
        "gaze",
    ]:
        assert db[key] == META[key], key
    for key, name in [
        ("mesh", "owl.bin"),
        ("motion", "motion.bin"),
        ("support", "support.bin"),
        ("albedo", "plumage.jpg"),
        ("fx", "fx.bin"),
        ("effects", "effects.png"),
        ("echo", "echo.png"),
        ("ball", "ball.png"),
    ]:
        if AUTHORING or key in ("effects", "echo", "ball"):
            assert base64.b64decode(db[key], validate=True) == (ASSETS / name).read_bytes()
        else:
            assert (WEB / "engine.wasm").read_bytes().count((ASSETS / name).read_bytes()) == 1
    for key, width in [("marble", 96), ("cursor", 21)]:
        if key == "marble" and not AUTHORING:
            continue
        image = base64.b64decode(db[key], validate=True)
        assert image[:8] == b"\x89PNG\r\n\x1a\n"
        assert struct.unpack_from(">II", image, 16) == (width, width)
    surface = (BROWSER / "renderer/surface.glsl").read_text()
    assert (ART / "icons/cursor.png").read_bytes() == base64.b64decode(db["cursor"])
    metadata = json.loads((ART / "model.json").read_text())
    assert metadata == {k: v for k, v in db.items() if k not in {
        "echo", "ball", "mesh", "motion", "support", "albedo", "effects",
        "marble", "cursor", "fx", "surface"
    }}
    assert db["surface"] == surface
    for width in (2, 3, 4):
        surface = surface.replace(f"vec{width}", f"float{width}")
    assert surface in (ASSETS / "owl.metal").read_text()
    assert len(mesh) == db["vertices"] * 32 + db["indices"] * 2
    assert (ASSETS / "motion.bin").stat().st_size == db["stride"] * db["half"] * 2 * 4
    indices = memoryview(mesh)[db["vertices"] * 32 :].cast("H")
    assert max(indices) < db["vertices"] < 65536
    for i, v in enumerate(indices):
        assert (mesh[v * 32 + 20] >= db["lid"]) == (i >= db["bodyIndices"])
    for path in [*WEB.glob("*.js"), *Path("tools/browser").glob("*.mjs"),
                 *Path("tools/browser").glob("*.js"), *BROWSER.glob("studio/proof.js")]:
        subprocess.run(["node", "--check", str(path)], check=True)
    identity = json.loads((WEB / "manifest.json").read_text())
    assert identity["manifest_version"] == 3 and identity["version"] == VERSION
    assert identity["permissions"] == ["storage"] and "host_permissions" not in identity
    assert identity["author"] == "Comrade Sovia"
    assert identity == json.loads((BROWSER / "extension/manifest.json").read_text())
    for item in identity["content_scripts"]:
        for name in item["js"]:
            assert "/" not in name and (WEB / name).is_file()
    engine = (WEB / "engine.wasm").read_bytes()
    assert engine.startswith(b"\0asm") and b"/Users/" not in engine
    for name in ("motion.bin", "fx.bin", "support.bin", "owl.bin", "acting.bin", "letter.bin"):
        assert engine.count((ASSETS / name).read_bytes()) == 1, name
    assert identity["options_page"] == "options.html"
    print(
        "PASS: signed-normalized layout, web / native binary identity, JS, MV3 and eight DPI tiers."
    )


def starpost():
    scene = Path("apps/browser/starpost")
    html = (DIST / "Sovushka-StarPost.html").read_text()
    assert '<html lang="en">' in html[:250]
    assert "default-src 'none'" in html and "connect-src 'none'" in html
    assert not re.search(r"<script[^>]+src=|@(?:css|scripts|valley|data)@", html)
    assert "postFrame" not in html and "data-check=" not in html
    scripts = re.findall(r"<script>(.*?)</script>", html, re.S)
    assert len(scripts) == 10
    for src in scripts:
        subprocess.run(["node", "--check"], input=src.encode(), check=True)
    for path in [scene / "scene.css", scene / "valley.svg"]:
        assert path.read_text() in html
    for path in [
        *(scene / f"{script}.js" for script in ("scene", "player", "village")),
        ART / "mesh.js",
        *(BROWSER / "studio" / f"{name}.js" for name in ("kinematics", "pursuit", "animation")),
        *(BROWSER / "renderer" / f"{name}.js" for name in ("sparks", "renderer")),
    ]:
        assert path.read_text() in scripts, path
    for path in [scene / "check.js", scene / "film.mjs"]:
        subprocess.run(["node", "--check", str(path)], check=True)
    block = scripts[0].split("globalThis.StarData=", 1)[1]
    data, end = json.JSONDecoder().raw_decode(block)
    text = block[end:].split("globalThis.StarText=", 1)[1]
    assert json.JSONDecoder().raw_decode(text)[0] == json.loads(
        (scene / "en.json").read_text()
    )
    assert list(data["tracks"]) == [
        "Dizzy",
        "Nuzzle",
        "Comfort",
        "Collect",
        "Dash",
        "Deliver",
    ]
    poses = tiles = 0
    for begin, length, tile, count in data["tracks"].values():
        assert (begin, tile) == (poses, tiles)
        poses += length + 1
        tiles += count + 1
    assert (poses, tiles, data["columns"]) == (338, 118, 11)
    motion = base64.b64decode(data["motion"], validate=True)
    assert len(motion) == poses * META["stride"] * 4
    assert all(map(math.isfinite, memoryview(motion).cast("f")))
    atlas = base64.b64decode(data["atlas"], validate=True)
    assert atlas[:8] == b"\x89PNG\r\n\x1a\n"
    assert struct.unpack_from(">II", atlas, 16) == (234 * data["columns"],) * 2
    print(
        "PASS: standalone offline Star Post scene, 338 poses and 118 fallback frames."
    )


def package():
    english_surfaces()
    assert Path("LICENSE").read_text().startswith("MIT License\n\nCopyright (c) 2026 Comrade Sovia\n")
    html = (DIST / "Sovushka.html").read_text()
    assert Path("LICENSE").read_text() in html
    assert Path("art/LICENSE.md").read_text() in html
    assert base64.b64encode((WEB / "engine.wasm").read_bytes()).decode() in html
    assert (DIST / "Sovushka-liquid.html").read_text() == html.replace(
        '<html lang="en">', '<html lang="en" data-initial="liquid">', 1
    )
    assert "<script src" not in html and '<link rel="stylesheet"' not in html
    assert 'globalThis.OwlAtlas="data:image/png;base64,' in html
    for src in re.findall(r"<script>(.*?)</script>", html, re.S):
        subprocess.run(["node", "--check"], input=src.encode(), check=True)
    for name in [
        "model.js", "runtime.js", "preferences.js",
        "kinematics.js",
        "pursuit.js",
        "animation.js",
        "sparks.js",
        "renderer.js",
        "sovushka.js",
        "preview.js",
        "field.js",
        "studio.css",
    ]:
        assert (WEB / name).read_text() in html
    for name in ["macOS", "browser", "source", "rigged"]:
        path = DIST / f"Sovushka-{name}.zip"
        if name in ("source", "rigged") and "--all" not in sys.argv and not (name == "source" and path.exists()):
            continue
        with zipfile.ZipFile(path) as a:
            assert not a.testzip(), path
            names = a.namelist()
            assert len(set(names)) == len(names)
            for file in names:
                assert not file.startswith("/") and not set(
                    Path(file).parts
                ).intersection(
                    {
                        ".tripo",
                        "task.json",
                        "work",
                        "target",
                        "__pycache__",
                        "..",
                        ".env",
                    }
                )
            if name == "browser":
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                assert path.with_suffix(".zip.sha256").read_text().strip() == f"{digest}  {path.name}"
                assert {"manifest.json", "assets/320.png", "assets/perch.png",
                        "engine.wasm", "model.js", "runtime.js", "LICENSE", "assets/acting.png",
                        "preferences.js", "rehearsal.js", "options.html", "options.css", "options.js",
                        "popup.html", "popup.js"}.issubset(names)
                assert not any(n.endswith((".metal", ".bin")) for n in names)
                assert a.read("LICENSE") == Path("LICENSE").read_bytes()
                assert a.read("MODEL-LICENSE.md") == Path("art/LICENSE.md").read_bytes()
                assert set(names) == {str(p.relative_to(WEB)) for p in WEB.rglob("*")
                                      if p.is_file() and not p.name.startswith(".")}
                for n in names:
                    assert a.read(n) == (WEB / n).read_bytes(), n
            elif name == "macOS":
                assert "Sovushka.app/Contents/MacOS/sovushka" in names
                for file in names:
                    if not file.endswith("/") and not file.startswith("__MACOSX/"):
                        assert a.read(file) == (DIST / file).read_bytes(), file
            elif name == "source":
                from source import PREFIX, members
                expected = members()
                assert names == [PREFIX + file for file in expected]
                assert {"README.md", "LICENSE", "media/sovushka.gif", "Cargo.lock",
                        "Cargo.toml", "Makefile", "packages/core/src/lib.rs", "apps/browser/src/lib.rs",
                        "apps/linux/src/main.cpp", "apps/linux/src/lib.rs", "apps/linux/src/pointer.h",
                        "apps/linux/src/hyprland.cpp", "apps/linux/src/hyprland.h",
                        "apps/linux/tests/hyprland.cpp", "tools/linux/package.sh",
                        "apps/macos/src/main.rs", "apps/windows/src/main.rs",
                        "tools/source.py", "art/runtime/model.json"} <= set(expected)
                assert [n for n in expected if Path(n).name == "README.md"] == ["README.md"]
                md = a.read(PREFIX + "README.md").decode()
                assert "art/LICENSE.md" in md and "art/Sovushka.glb" in md
                assert "CC BY 4.0" in md and "Comrade Sovia" in md
                assert {"art/LICENSE.md", "art/Sovushka.glb", "media/release.png",
                        "docs/guide.md", "docs/build.md", "AGENTS.md"} <= set(expected)
                check_png(Path("media/release.png"), 1728, 384)
                base = "https://github.com/ComradeSovia/sovushka-cursor/releases"
                from release.manifest import ASSETS as installers, VERSION as update_version
                assert update_version == VERSION
                prefix = f"{base}/download/v{VERSION}/"
                for asset in (*installers.values(), "Sovushka-browser.zip", "SHA256SUMS.txt"):
                    assert md.count(f'href="{prefix}{asset}"') == 1, asset
                assert f'href="{base}"' in md and f"Releases · v{VERSION}" in md
                assert md.count("<table") == 1 and 'href="docs/guide.md"' in md
                guide = a.read(PREFIX + "docs/guide.md").decode()
                for asset in ("Sovushka-macOS.zip", "Sovushka-Windows-x64.zip"):
                    assert f"]({prefix}{asset})" in guide
                for text in (md, guide, a.read(PREFIX + "docs/build.md").decode()):
                    assert all(url.startswith(prefix) for url in re.findall(
                        re.escape(base + "/download/") + r'[^"\s)]+', text))
                for card, width, height in [
                    ("sovushka", 864, 400), ("download", 864, 244), ("star", 864, 196),
                    ("download-small", 432, 398), ("star-small", 432, 228),
                ]:
                    attribute = "srcset" if card.endswith("-small") else "src"
                    assert f'{attribute}="media/{card}.gif"' in md
                    gif = a.read(PREFIX + f"media/{card}.gif")
                    assert gif.startswith(b"GIF89a") and b"NETSCAPE2.0" in gif and gif.endswith(b";")
                    assert struct.unpack_from("<HH", gif, 6) == (width, height)
                assert a.read(PREFIX + "LICENSE").startswith(b"MIT License")
                for file in expected:
                    assert not file.startswith((
                        "refs/", "reports/", "work/", "dist/", "web/", "art/rigged/",
                        "art/tripo", "art/input/", ".tripo/",
                    )), file
                    data = a.read(PREFIX + file)
                    assert data == Path(file).read_bytes(), file
                    if not file.endswith((".png", ".jpg", ".gif", ".bin", ".icns", ".glb")):
                        assert not re.search(r"[\u3400-\u9fff]", data.decode()), file
            else:
                assert a.read("Sovushka/LICENSE") == Path("LICENSE").read_bytes()
                assert a.read("Sovushka/MODEL-LICENSE.md") == Path("art/LICENSE.md").read_bytes()
                assert a.read("Sovushka/RIG.md") == Path("art/rigged/RIG.md").read_bytes()
                for name in ("Slide", "Blink", "Run", "Walk"):
                    assert "Sovushka/renders/" + name + ".png" in names
                for item in ("ground.png", "comparison.png", "geometry.json"):
                    assert (
                        a.read("Sovushka/" + item)
                        == (Path("reports") / item).read_bytes()
                    )
                for ext in ["glb", "blend"]:
                    assert (
                        a.read("Sovushka/Sovushka." + ext)
                        == (DIST / ("Sovushka." + ext)).read_bytes()
                    )
    app = DIST / "Sovushka.app"
    contents = app / "Contents"
    plist = plistlib.loads((contents / "Info.plist").read_bytes())
    assert plist["LSUIElement"] and plist["CFBundleShortVersionString"] == VERSION
    assert plist["CFBundleVersion"] == "30"
    assert plist["LSMinimumSystemVersion"] == "12.0"
    for arch in ("arm64", "x86_64"):
        subprocess.run(["lipo", str(contents / "MacOS/sovushka"), "-verify_arch", arch], check=True)
    assert plist["NSHumanReadableCopyright"] == "Copyright (c) 2026 Comrade Sovia"
    assert plist["CFBundleDevelopmentRegion"] == "en" and plist["CFBundleLocalizations"] == ["en"]
    assert not list((contents / "Resources").rglob("*zh.json"))
    for f in [
        *(str(n) + ".png" for n in SIZES),
        "owl.bin",
        "owl.metal",
        "plumage.jpg",
        "small.jpg",
        "effects.png",
        "echo.png",
        "ball.png",
        "perch.png",
    ]:
        assert (contents / "Resources" / f).read_bytes() == (ASSETS / f).read_bytes()
    assert (contents / "Resources/LICENSE").read_bytes() == Path("LICENSE").read_bytes()
    assert (contents / "Resources/MODEL-LICENSE.md").read_bytes() == Path("art/LICENSE.md").read_bytes()
    assert (contents / "Resources/Sovushka.icns").read_bytes() == (ART / "icons/Sovushka.icns").read_bytes()
    binary = (contents / "MacOS" / "sovushka").read_bytes()
    assert (contents / "Resources/acting.png").read_bytes() == (ASSETS / "acting.png").read_bytes()
    for name in ["acting.bin", "letter.bin", "motion.bin", "fx.bin", "support.bin"]:
        assert (ASSETS / name).read_bytes() in binary
    subprocess.run(["codesign", "--verify", "--deep", "--strict", "--all-architectures", str(app)], check=True)
    print(
        "PASS: self-contained HTML, archive contents, application signature and embedded action table."
    )


if __name__ == "__main__":
    runtime()
    if (AUTHORING and (DIST / "Sovushka.glb").is_file()) or "--all" in sys.argv:
        rig()
    package()
    if (DIST / "Sovushka-StarPost.html").is_file() or "--all" in sys.argv:
        starpost()
