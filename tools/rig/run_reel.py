"""Fixed-camera, half-speed demonstration. Use the actual Rust controller.

Each output frame advances 20 ms of simulation, with no synthetic movement
between discrete orders. A final short curved route exercises live steering.
"""

import json
from pathlib import Path
import tempfile
import subprocess
from math import atan2, cos, sin, pi
import numpy as np
from character import Character
from render import Camera, png
from skeleton import snap_expression
from live_reel import Effects, contact_error

WIDTH, HEIGHT, UNIT = 1440, 864, 204
FPS, STEP, COUNT = 25, 0.02, 750
ORDERS = {
    0: (5, 253, 467),
    23: (0, 1160, 484),
    107: (1, 268, 675),
    110: (2, 268, 675),
    205: (0, 1162, 350),
    237: (0, 282, 374),
    311: (3, 1082, 660),
    499: (0, 696, 695),
    572: (10, 696, 695),
    575: (11, 696, 695),
    610: (4, 696, 695),
    688: (8, 696, 695),
}


def commands():
    frames = []
    for i in range(COUNT):
        kind = -1
        if i in ORDERS:
            kind, x, y = ORDERS[i]
        if 405 <= i <= 476:
            f = (i - 404) / 72
            x = 1082 - 786 * (0.5 - 0.5 * cos(pi * f))
            y = 660 - 290 * f - 116 * sin(f * pi)
            kind = 0
        frames.append((i * STEP, kind, x, y, UNIT, WIDTH, HEIGHT))
    return frames


def trace():
    frames = commands()
    text = "".join(" ".join(map(str, row)) + "\n" for row in frames)
    answers = subprocess.run(
        ["cargo", "run", "--quiet", "--offline", "--example", "trace"],
        input=text,
        capture_output=True,
        text=True,
        check=True,
    )
    rows = [json.loads(line) for line in answers.stdout.splitlines()]
    assert len(rows) == len(frames)
    seen = set()
    for event, row in zip(frames, rows):
        x, y = event[2:4]
        assert abs(row[0] + UNIT * (0.75 + row[11][0]) - x) < 1e-5
        assert abs(row[1] + UNIT * (0.75 + row[11][1]) - y) < 1e-5
        if row[4] in (5, 14):
            if contact_error(row, UNIT) < 1e-4:
                seen.add(row[4])
    assert seen == {5, 14}, seen
    assert rows[23][15] and rows[23][0] == rows[22][0] and rows[23][16] > 0.9
    assert 465 < rows[70][0] - rows[23][0] < 505
    assert rows[237][14][0] > 0 > rows[263][14][0]
    return rows, frames


def paper(width=WIDTH, height=HEIGHT):
    y, x = np.ogrid[:height, :width]
    horizon = (y / height)[:, :, None]
    sky = np.array([184, 215, 237]) + (1.0 - (x / width - 0.5) ** 2 * 1.6)[:, :, None] * [12, 11, 7]
    img = sky * (1 - horizon) + np.array([247.0, 244.0, 230.0]) * horizon
    glow = np.exp(-((x / width - 0.42) ** 2 + (y / height - 0.56) ** 2) * 7)
    img += glow[:, :, None] * [19, 12, 10]
    # Subtle isometric paper grid. This remains stationary throughout.
    for sign in (-1, 1):
        diagonal = (x * (1/3**.5) + sign * y + 34) % 68
        fade = 1.0 - np.minimum(1.0, np.minimum(diagonal, 68 - diagonal) / 1.15)
        img -= fade[:, :, None] * [21, 17, 15]
    return np.clip(img, 0, 255).astype("u1")


def draw(camera, background, fx, row, event):
    unit = event[4]
    v = row[7]
    pose = row[8]
    mat = np.array(pose[4:]).reshape(-1, 3, 4)
    snap_expression(mat, int(pose[1]))
    rgba = camera.image(
        mat,
        unit * 3 // 2,
        atan2(v[1], v[0]),
        atan2(v[3], v[2]),
        ss=3,
        shadow=round(84 - max(0.0, pose[0]) * 320),
        lying=pose[2] > 0.5,
    )
    x, y = round(row[0]), round(row[1])
    out = background.copy()
    # The transparent texture margin can straddle the frame when the
    # character fills a small contact sheet cell. Clip in screen space.
    x0, y0 = max(x, 0), max(y, 0)
    x1, y1 = min(x+rgba.shape[1], out.shape[1]), min(y+rgba.shape[0], out.shape[0])
    dst = out[y0:y1, x0:x1]
    clipped = rgba[y0-y:y1-y, x0-x:x1-x]
    assert clipped.size and np.count_nonzero(rgba[:,:,3] > 4) == np.count_nonzero(clipped[:,:,3] > 4), (x,y,unit)
    rgba = clipped
    a = np.rint(rgba[:, :, 3:]*row[31][0]).astype("u2")
    dst[:] = (rgba[:, :, :3] * a + dst * (255 - a) + 127) // 255
    fx.draw(
        out,
        row[10],
        unit,
        row[0] + unit * 0.75,
        row[1] + unit * 0.75,
        event[2],
        event[3],
        row[18],
        row[16],
        row[17],
        unit,
        row[26],
        (camera,row),
    )
    return out


def main():
    rows, frames = trace()
    cam = Camera(Character())
    bg = paper()
    fx = Effects()
    samples = [
        23,
        42,
        61,
        83,
        107,
        137,
        166,
        183,
        237,
        251,
        264,
        285,
        311,
        344,
        364,
        378,
        451,
        515,
        554,
    ]
    with tempfile.TemporaryDirectory(dir="work/rig") as temp:
        path = Path(temp) / "pursuit.mp4"
        args = [
            "work/rig/movie",
            str(path),
            str(WIDTH),
            str(FPS),
            str(COUNT),
            str(HEIGHT),
        ]
        with subprocess.Popen(args, stdin=subprocess.PIPE) as writer:
            bgra = np.full((HEIGHT, WIDTH, 4), 255, dtype="u1")
            for i, (row, event) in enumerate(zip(rows, frames)):
                image = draw(cam, bg, fx, row, event)
                if i in samples:
                    png("work/rig/chase-" + str(i) + ".png", image)
                bgra[:, :, :3] = image[:, :, ::-1]
                writer.stdin.write(bgra.tobytes())
                if i % 100 == 0:
                    print("Rendered", i, flush=True)
            writer.stdin.close()
            if writer.wait():
                raise RuntimeError("Movie verification failed")
        path.replace("dist/Sovushka-chase.mp4")


if __name__ == "__main__":
    main()
