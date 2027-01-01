"""Build system packages from the same x86-64 executable as the SteamOS archive."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
import gzip
import os
import re
import shutil
import subprocess
import sys
import tarfile

from package import APP, DIST, ROOT, payload

PACKAGE = "sovushka-cursor"
DESKTOP = "work.sovia.Sovushka"
EXTENSION = "sovushka@sovia.work"
TEMPLATES = APP / "packaging"
VERSION = re.search(r'^version = "(\d+\.\d+\.\d+)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
RELEASE = VERSION + "-1"
# Stable timestamps for reproducible packages. A release builder can override this.
EPOCH = int(os.environ.get("SOURCE_DATE_EPOCH", "1798761600"))


def run(args, cwd=None, **options):
    env = dict(os.environ, LC_ALL="C", SOURCE_DATE_EPOCH=str(EPOCH))
    return subprocess.run(args, cwd=cwd, env=env, check=True, **options)


def glibc_requirement(exe):
    versions = run(["readelf", "--version-info", exe], stdout=subprocess.PIPE, text=True).stdout
    required = re.findall(r"Name: GLIBC_(\d+)\.(\d+)\b", versions)
    if not required:
        raise ValueError("Missing versioned libc dependencies")
    major, minor = max((int(a), int(b)) for a, b in required)
    return f"{major}.{minor}"


def install_files(data):
    doc = "usr/share/doc/" + PACKAGE
    licenses = "usr/share/licenses/" + PACKAGE
    files = {
        "usr/bin/sovushka": data["Sovushka"],
        f"{doc}/README.md": (APP / "LINUX.md").read_bytes(),
        f"{doc}/STEAMOS.md": data["README.md"],
        f"{doc}/copyright": data["LICENSE"] + b"\n" + data["MODEL-LICENSE.md"],
        f"{licenses}/LICENSE": data["LICENSE"],
        f"{licenses}/MODEL-LICENSE.md": data["MODEL-LICENSE.md"],
    }
    for k, v in data.items():
        if k.startswith("licenses/"):
            files[f"{licenses}/{Path(k).name}"] = v
    for name in ("extension.js", "metadata.json"):
        files[f"usr/share/gnome-shell/extensions/{EXTENSION}/{name}"] = (APP / "gnome" / name).read_bytes()
    for folder, suffix in (("applications", "desktop"), ("metainfo", "metainfo.xml")):
        name = f"{DESKTOP}.{suffix}"
        files[f"usr/share/{folder}/{name}"] = (TEMPLATES / name).read_bytes()
    for side in (16, 32, 48, 128):
        icon = ROOT / f"art/runtime/icons/{side}.png"
        files[f"usr/share/icons/hicolor/{side}x{side}/apps/{DESKTOP}.png"] = icon.read_bytes()
    return dict(sorted(files.items()))


def mode(name):
    return 0o755 if name == "usr/bin/sovushka" else 0o644


def pack_files(files, target):
    with target.open("wb") as stream, gzip.GzipFile(
        filename="", fileobj=stream, mode="wb", mtime=EPOCH, compresslevel=2
    ) as gz, tarfile.open(fileobj=gz, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        for name, data in files.items():
            f = tarfile.TarInfo(name)
            f.size, f.mtime, f.mode = len(data), EPOCH, mode(name)
            tar.addfile(f, BytesIO(data))


def debian(files, build, glibc):
    root = build / "deb"
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        path.chmod(mode(name))
    meta = root / "DEBIAN"
    meta.mkdir()
    # On Ubuntu 24.04 and Debian 13 some Qt libraries carry the t64 suffix.
    # Older Debian releases still provide the original binary package names.
    qt = [f"libqt6{lib}6t64 (>= 6.4) | libqt6{lib}6 (>= 6.4)" for lib in ("core", "dbus", "gui", "network", "widgets")]
    # Ubuntu 26.04 puts the Wayland platform plugin in libqt6waylandclient6.
    # A QPA package alone does not pull that module in.
    deps = [f"libc6 (>= {glibc})", "libstdc++6", "libgcc-s1", *qt, "qt6-qpa-plugins",
            "libqt6waylandclient6 (>= 6.10) | qt6-wayland",
            "libwayland-client0", "libx11-6", "libxi6", "libxext6", "libxrender1", "hicolor-icon-theme"]
    size = sum((len(data) + 1023) // 1024 for data in files.values())
    (meta / "control").write_text(f"""Package: {PACKAGE}
Version: {RELEASE}
Architecture: amd64
Maintainer: Sovushka local build <builder@localhost>
Section: utils
Priority: optional
Installed-Size: {size}
Depends: {', '.join(deps)}
Homepage: https://github.com/ComradeSovia/sovushka-cursor
Description: Animated mouse pointer companion
 Follow the mouse across your desktop without blocking clicks.
 Adjust size, animation and pointer effects. GNOME Wayland follow
 uses the optional Sovushka Follow extension.
""")
    # dpkg uses this legacy field for local installed-file verification.
    import hashlib
    (meta / "md5sums").write_text("".join(
        f"{hashlib.md5(data, usedforsecurity=False).hexdigest()}  {name}\n" for name, data in files.items()))
    for item in [root, *root.rglob("*")]:
        if item.is_dir():
            item.chmod(0o755)
        os.utime(item, (EPOCH, EPOCH))
    out = build / f"{PACKAGE}_{RELEASE}_amd64.deb"
    run(["dpkg-deb", "--root-owner-group", "-Zxz", "-z5", "--build", root, out])
    run(["dpkg-deb", "--info", out], stdout=subprocess.DEVNULL)
    return out


def rpm(source, build):
    top = build / "rpm"
    for d in ("BUILD", "BUILDROOT", "RPMS", "SOURCES", "SPECS", "SRPMS"):
        (top / d).mkdir(parents=True)
    shutil.copyfile(source, top / "SOURCES" / source.name)
    spec = top / "SPECS" / (PACKAGE + ".spec")
    spec.write_text((TEMPLATES / spec.name).read_text().replace("@VERSION@", VERSION))
    run(["rpmbuild", "-bb", "--target", "x86_64-linux",
         "--define", f"_topdir {top}", "--define", "_buildhost localhost",
         "--define", "use_source_date_epoch_as_buildtime 1",
         "--define", "clamp_mtime_to_source_date_epoch 1", spec])
    out = top / f"RPMS/x86_64/{PACKAGE}-{RELEASE}.x86_64.rpm"
    requires = run(["rpm", "-qp", "--requires", out], stdout=subprocess.PIPE, text=True).stdout
    for lib in ("libc.so.6", "libQt6Widgets.so.6", "libQt6Network.so.6", "libwayland-client.so.0",
                "libX11.so.6", "libXi.so.6", "libXrender.so.1", "libXext.so.6"):
        if lib not in requires:
            raise ValueError("RPM dependency generator missed " + lib)
    return out


def arch_recipe(source, dest, glibc):
    dest.mkdir()
    shutil.copyfile(source, dest / source.name)
    recipe = (TEMPLATES / "PKGBUILD").read_text().replace("@VERSION@", VERSION)
    recipe = recipe.replace("@GLIBC@", glibc).replace("@SHA256@", sha256(source.read_bytes()).hexdigest())
    (dest / "PKGBUILD").write_text(recipe)


def arch(source, build, glibc):
    path = build / "arch"
    arch_recipe(source, path, glibc)
    # This packages a precompiled binary. Its runtime dependencies are enforced
    # at install time by pacman and need not be installed on a Debian builder.
    run(["makepkg", "--nodeps", "--noconfirm", "--nosign"], cwd=path)
    return path / f"{PACKAGE}-{RELEASE}-x86_64.pkg.tar.zst"


def publish(path):
    if not path.is_file():
        raise FileNotFoundError(path)
    dest = DIST / path.name
    temp = dest.with_name(dest.name + ".part")
    shutil.copyfile(path, temp)
    temp.chmod(0o644)
    temp.replace(dest)
    print("Built", dest.name, sha256(dest.read_bytes()).hexdigest())


def package(exe, xdg):
    formats = os.environ.get("LINUX_FORMATS", "deb rpm arch").split()
    if not formats or set(formats) - {"deb", "rpm", "arch", "arch-recipe"}:
        raise ValueError("Use space-separated LINUX_FORMATS from deb, rpm, arch and arch-recipe")
    DIST.mkdir(parents=True, exist_ok=True)
    files = install_files(payload(exe, xdg))
    glibc = glibc_requirement(exe)
    with TemporaryDirectory(prefix="sovushka-") as work:
        build = Path(work)
        source = build / "sovushka-files.tar.gz"
        pack_files(files, source)
        if "deb" in formats:
            publish(debian(files, build, glibc))
        if "rpm" in formats:
            publish(rpm(source, build))
        if "arch" in formats:
            publish(arch(source, build, glibc))
        if "arch-recipe" in formats:
            recipe = build / "arch-recipe"
            arch_recipe(source, recipe, glibc)
            out = DIST / "arch-recipe"
            out.mkdir(exist_ok=True)
            for path in recipe.iterdir():
                shutil.copyfile(path, out / path.name)


if __name__ == "__main__":
    package(Path(sys.argv[1]), Path(sys.argv[2]))
