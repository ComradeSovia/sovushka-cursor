"""One fixed isometric world with a rolling ball, a slide and a blink.

Synthetic mouse positions enter the real Rust controller. No desktop events
are sent. The sphere shader and the light direction are shared with the app.
"""

from pathlib import Path
import json
import subprocess
import sys
import tempfile
from math import sin, pi
import numpy as np
from run_reel import draw, paper, Camera, Character, Effects, FPS, png
from skeleton import snap_expression

WIDTH, HEIGHT, UNIT = 1440, 900, 260
COUNT, STEP = 750, 0.02


def path():
    x, y = 318, 664
    for i in range(COUNT):
        k = 5 if not i else -1
        if 28 <= i <= 98:
            t = (i - 27) / 71
            x = 318 + 556 * t
            y = 664 - 556 * t / 3**0.5
            k = 0
        if i == 172:
            k, x, y = 0, 657, 493
        if i == 175:
            k = 1
        if i == 178:
            k = 2
        if i == 261:
            k, x, y = 0, 247, 316
        if i == 267:
            k = 3
        if i == 360:
            k, x, y = 0, 1133, 703
        if i == 386:
            k = 1
        if i == 389:
            k = 2
        if 460 <= i <= 512:
            t = (i - 459) / 53
            x = 1133 - 65 * sin(t * pi)
            y = 703 - 365 * t
            k = 0
        if 616 <= i <= 699:
            t = (i - 615) / 84
            x = 1133 - 670 * t
            y = 338 + 670 * t / 3**0.5 - 72 * sin(t * pi)
            k = 0
        yield [i * STEP, k, x, y, UNIT, WIDTH, HEIGHT]


def sequence():
    events = list(path())
    data = "".join(" ".join(map(str, row)) + "\n" for row in events)
    trace = subprocess.run(
        ["cargo", "run", "--release", "--quiet", "--offline", "--example", "trace"],
        input=data,
        check=True,
        capture_output=True,
        text=True,
    )
    rows = [json.loads(line) for line in trace.stdout.splitlines()]
    names = [
        n for n, *_ in json.loads(Path("art/rigged/rig.json").read_text())["tracks"]
    ]
    groups = []
    for i, (p, e) in enumerate(zip(rows, events)):
        clip = names[p[4]]
        assert np.allclose(p[19:23], e[2:4] * 2, atol=0.0001)
        assert abs(p[7][3] - 1 / 3**0.5) < 1e-6
        if not groups or groups[-1][1] != clip:
            groups.append((i, clip))
    print("Map", groups, flush=True)
    assert len(rows) == len(events) == COUNT
    assert {g[1] for g in groups}.issuperset({"Run", "Slide", "Blink", "Tap", "Kick"})
    assert not {g[1] for g in groups}.intersection({"Hop", "Glide"})
    return rows, events


def board(height=HEIGHT):
    h, w = height, WIDTH
    yy, xx = np.ogrid[:h, :w]
    img = paper(w, h).astype("f4")
    # Snow on a square lattice in XZ. The projected diagonals have slopes
    # +/-1/sqrt(3), with no convergence or parallax.
    d1 = (xx + (yy - 34) * 3**0.5) / (68 * 3**0.5)
    d2 = (-xx + (yy - 34) * 3**0.5) / (68 * 3**0.5)
    alt = (np.floor(d1) + np.floor(d2)) % 2
    img += alt[:, :, None] * [5, 4, 3]
    for d in (d1, d2):
        rim = np.maximum(0, 1 - np.abs((d + 0.52) % 1 - 0.50) * 49.0)
        img += rim[:, :, None] * [13, 10, 7]
    flecks = np.random.default_rng(42).uniform(-1.6, 1.6, size=(h, w, 1))
    return np.clip(img + flecks, 0, 255).astype("u1")


def echo(cam, base, row, history):
    opacity, x, y, alpha, yaw = row[31]
    if not alpha:
        return base
    out = base.copy()
    pose = history[8]
    mat = np.array(pose[4:]).reshape(-1, 3, 4)
    snap_expression(mat, int(pose[1]))
    pixels = cam.image(mat, UNIT * 3 // 2, yaw, 0.61547970867, ss=2, shadow=0)
    x, y = round(x - UNIT * 0.75), round(y - UNIT * 0.75)
    dst = out[y : y + len(pixels), x : x + len(pixels)]
    a = pixels[:, :, 3:] * float(0.54 * alpha / 255)
    rgb = pixels[:, :, :3] * 0.28 + np.array([0.46, 0.65, 0.71]) * 255
    dst[:] = np.clip(rgb * a + dst * (1 - a), 0, 255)
    return out


def main():
    rows, events = sequence()
    bg = board()
    cam = Camera(Character())
    fx = Effects()

    def paint(i):
        j = i
        while j and rows[j][31][3] > 0:
            j -= 1
        base = echo(cam, bg, rows[i], rows[max(0, j - 1)])
        return draw(cam, base, fx, rows[i], events[i])

    keys = [8, 70, 120, 181, 194, 270, 273, 281, 393, 507]
    for i in keys:
        png(f"work/rig/map-{i}.png", paint(i))
    png("reports/ground.png", paint(181))
    if "--sheet" in sys.argv:
        return
    with tempfile.TemporaryDirectory(dir="work/rig") as temp:
        target = Path(temp) / "map.mp4"
        args = [
            "work/rig/movie",
            str(target),
            str(WIDTH),
            str(FPS),
            str(COUNT),
            str(HEIGHT),
        ]
        with subprocess.Popen(args, stdin=subprocess.PIPE) as writer:
            bgra = np.full((HEIGHT, WIDTH, 4), 255, dtype="u1")
            for i in range(COUNT):
                bgra[:, :, :3] = paint(i)[:, :, ::-1]
                writer.stdin.write(bgra.tobytes())
            writer.stdin.close()
            if writer.wait():
                raise RuntimeError("Movie verification failed")
        target.replace("dist/Sovushka-map.mp4")


if __name__ == "__main__":
    main()
