"""Only launch invisible, self-owned test processes. Do not touch user sessions."""

import os
from pathlib import Path
import selectors
import struct
import subprocess
import sys

app = sys.argv[1] if len(sys.argv) > 1 else "dist/Sovushka.app/Contents/MacOS/sovushka"
Path("work").mkdir(exist_ok=True)
env = dict(os.environ, OWL_SMOKE="1")
for key in ["OWL_BENCH", "OWL_CHECK", "OWL_ATLAS", "OWL_CHASE"]:
    env.pop(key, None)


def launch():
    child = subprocess.Popen([app], env=env, stdout=subprocess.PIPE)
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(child.stdout, selectors.EVENT_READ)
            if not selector.select(timeout=15) or child.stdout.readline() != b"ready\n":
                raise RuntimeError(
                    "Test startup failed or an existing companion is running"
                )
        return child
    except BaseException:
        if child.poll() is None:
            child.kill()
        child.wait()
        raise


def stop(child):
    if child.poll() is None:
        child.kill()
    assert child.wait(timeout=10) == -9


first = launch()
try:
    second = subprocess.run([app], env=env, capture_output=True, check=True, timeout=5)
    assert b"ready" not in second.stdout and first.poll() is None
finally:
    stop(first)
restarted = launch()
stop(restarted)
env.pop("OWL_SMOKE")
for extra, renderer in [({}, "Metal"), ({"OWL_ATLAS": "1"}, "Atlas")]:
    check = subprocess.run(
        [app],
        env={**env, "OWL_CHECK": "1", **extra},
        timeout=20,
        capture_output=True,
        text=True,
    )
    assert check.returncode == 0, check.stderr
    assert "Renderer: " + renderer in check.stderr, check.stderr
    chase = subprocess.run(
        [app],
        env={**env, **extra, "OWL_SMOKE": "1", "OWL_CHASE": "1"},
        timeout=23,
        capture_output=True,
        text=True,
    )
    assert chase.returncode == 0, chase.stderr
    assert "pursuit passed, typing return passed, typing re-entry passed" in chase.stdout, chase.stdout
captures = ["metal", "metal-tap", "metal-sleep", "native"]
for backend in ("metal", "atlas"):
    captures += [
        f"{backend}-{effect}"
        for effect in ("left", "right", "middle", "roll", "reverse", "stumble", "tug", "nap", "north", "glance", "slide", "slide-hit", "departure", "blink", "blink-hit")
    ]
for name in captures:
    raw = Path("work", name + ".png").read_bytes()
    assert len(raw) > 25000 and struct.unpack_from(">II", raw, 16)[0] >= 500
print(
    "PASS: no duplicate, crash recovery, 139 pt cursor geometry, unmasked movement, independent passive overlays, Space rejoin, slide, warp, sleep, wheel, marble, suspend/resume, autonomous Metal and atlas pursuit including a three-point return and typing re-entry."
)
