"""Two equal-scale, synchronized playbacks of the shipping controller.

One fifth speed, with a different ground gap on each lane. The camera, ball
radius and input timestamps are identical. Press, release and new orders all
go through the Rust trace, not an animation-specific shortcut.
"""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import numpy as np
from run_reel import draw, Character, Camera, Effects, png, FPS, contact_error
from map_reel import WIDTH, HEIGHT, UNIT, board, echo

LANE = HEIGHT // 2
FRAMES = 350
STEP = 0.2 / FPS
FIRST, SECOND = 35, 188


def play(near):
    turns = {
        0: (5, 1014, 348),
        FIRST - 10: (0, 688 if near else 254, 332),
        FIRST: (1,),
        FIRST + 7: (2,),
        SECOND - 10: (0, 1164, 354),
        SECOND: (3,),
    }
    events = []
    for i in range(FRAMES):
        k, *pos = turns.get(i, (-1,))
        if pos:
            x, y = pos
        events.append((i * STEP, k, x, y, UNIT, WIDTH, LANE))
    stdin = "".join(" ".join(map(str, e)) + "\n" for e in events)
    trace = subprocess.run(
        ["cargo", "run", "--quiet", "--offline", "--release", "--example", "trace"],
        input=stdin,
        text=True,
        capture_output=True,
        check=True,
    )
    rows = [json.loads(line) for line in trace.stdout.splitlines()]
    names = [
        a[0] for a in json.loads(Path("art/rigged/rig.json").read_text())["tracks"]
    ]
    groups = []
    for i, (r, e) in enumerate(zip(rows, events, strict=True)):
        name = names[r[4]]
        if not groups or groups[-1][1] != name:
            groups.append((i, name))
        assert np.allclose(r[19:23], e[2:4] * 2, atol=1e-5)
        assert abs(r[7][3] - 1 / np.sqrt(3)) < 1e-6
    print("Close" if near else "Far", groups, flush=True)
    skill = "Slide" if near else "Blink"
    for start, hit in [(FIRST, "Kick"), (SECOND, "Tap")]:
        assert (start, skill) in groups
        follow = next(i for i, s in groups if i > start and s == hit)
        assert 0.163 <= (follow - start) * STEP < 0.301
        assert min(contact_error(r, UNIT) for r in rows[follow : follow + 38]) < 0.01
        if not near:
            # At the 90 ms cut the position changes in a single sample.
            assert (
                len({(round(r[0], 4), round(r[1], 4)) for r in rows[start:follow]}) == 2
            )
            assert np.isclose(rows[start + 11][0], rows[start][0])
            assert abs(rows[start + 12][0] - rows[start][0]) > UNIT
    return rows, events


def captions():
    text = json.loads(Path("tools/rig/comparison.en.json").read_text())
    labels = []
    for role, value in enumerate(text):
        width = 210 if role < 2 else 298
        raw = subprocess.check_output(
            ["work/rig/caption", value, str(width), str(role)]
        )
        labels.append(np.frombuffer(raw, "u1").reshape(68, width, 4))
    return labels


def place(image, label, x, y):
    h, w, _ = label.shape
    dst = image[y : y + h, x : x + w]
    high = label.astype("u2")
    dst[:] = np.minimum(
        255, high[:, :, :3] + (dst * (255 - high[:, :, 3:]) + 127) // 255
    )


def main():
    playback = [play(True), play(False)]
    labels = captions()
    cam = Camera(Character())
    fx = Effects()
    floors = [board(LANE), board(LANE)]
    # An equal grid and fixed shadow direction make the change of distance
    # easy to judge. Keep the lanes simultaneous instead of moving a camera.
    for i, floor in enumerate(floors):
        place(floor, labels[i], 34, 30)

    def frame(i):
        lanes = []
        for (rows, events), ground in zip(playback, floors, strict=True):
            prev = FIRST if i < SECOND else SECOND
            base = echo(cam, ground, rows[i], rows[prev - 1])
            lanes.append(draw(cam, base, fx, rows[i], events[i]))
        whole = np.vstack(lanes)
        whole[LANE - 3 : LANE + 3] = [255, 252, 242]
        banner = labels[2 if i < SECOND - 10 else 3]
        place(whole, banner, (WIDTH - banner.shape[1]) // 2, LANE - 34)
        return whole

    for j in (FIRST + 15, FIRST + 48, SECOND + 18, SECOND + 42):
        target = (
            "reports/comparison.png" if j == FIRST + 15 else f"work/rig/compare-{j}.png"
        )
        png(target, frame(j))
    if "--sheet" in sys.argv:
        return
    with tempfile.TemporaryDirectory(dir="work/rig") as temp:
        path = Path(temp) / "compare.mp4"
        args = [
            "work/rig/movie",
            str(path),
            str(WIDTH),
            str(FPS),
            str(FRAMES),
            str(HEIGHT),
        ]
        with subprocess.Popen(args, stdin=subprocess.PIPE) as writer:
            bgra = np.full((HEIGHT, WIDTH, 4), 255, dtype="u1")
            for j in range(FRAMES):
                bgra[:, :, :3] = frame(j)[:, :, ::-1]
                writer.stdin.write(bgra.tobytes())
            writer.stdin.close()
            if writer.wait():
                raise RuntimeError("Movie verification failed")
        path.replace("dist/Sovushka-compare.mp4")


if __name__ == "__main__":
    main()
