"""Build the per-user installer from a verified standard portable ZIP."""
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import zipfile

from package import DIST, NAME, verify


def build():
    source = DIST / f"{NAME}.zip"
    verify(source)
    with TemporaryDirectory(dir=DIST) as temp:
        stage = Path(temp)
        with zipfile.ZipFile(source) as archive:
            archive.extractall(stage)
        (stage / NAME).rename(stage / "payload")
        shutil.copyfile(Path(__file__).with_name("setup.nsi"), stage / "setup.nsi")
        subprocess.run(["makensis", "-V2", "setup.nsi"], cwd=stage, check=True)
        setup = stage / "Sovushka-Setup-x64.exe"
        if setup.read_bytes()[:2] != b"MZ" or setup.stat().st_size < 1_000_000:
            raise ValueError("Invalid installer")
        setup.replace(DIST / setup.name)
        print(f"Built {setup.name}")


if __name__ == "__main__":
    build()
