"""Compatibility entry point for local release commands."""
from pathlib import Path
import runpy

if __name__ == "__main__":
    runpy.run_path(str(Path(__file__).resolve().parents[3] / "tools/windows/package.py"), run_name="__main__")
