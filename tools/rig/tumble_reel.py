"""Fixed-camera proof of two wheel directions and a mid-air phase reversal.

No scripted body transforms. Each frame samples the production Rust motion
controller at 0.40x speed and draws the signed, skinned mesh and its effects.
"""

from pathlib import Path
import sys
import tempfile
import json
import subprocess
import numpy as np
from run_reel import Camera, Character, Effects, FPS, HEIGHT, WIDTH, paper, draw, png

COUNT, STEP, SIZE = 480, 0.016, 400
X, Y = 602, 589
# Two impulses 480 ms apart carry two full turns. Finish the rise before
# starting on the other shoulder, then reverse once while still prone.
ORDERS = {0: 5, 24: 4, 54: 4, 176: 7, 206: 7, 332: 4, 362: 7}


def motion():
    events = [(i * STEP, ORDERS.get(i, -1), X, Y, SIZE, WIDTH, HEIGHT) for i in range(COUNT)]
    trace = subprocess.run(
        ["cargo", "run", "--quiet", "--offline", "--release", "--example", "trace"],
        input="".join(" ".join(map(str, row)) + "\n" for row in events),
        text=True,
        check=True,
        capture_output=True,
    )
    rows = [json.loads(row) for row in trace.stdout.splitlines()]
    names = [entry[0] for entry in json.loads(Path("art/rigged/rig.json").read_text())["tracks"]]
    groups = []
    for i, row in enumerate(rows):
        clip = names[row[4]]
        assert row[19:23] == [X, Y, X, Y]
        assert abs(row[0] + SIZE * (0.75 + row[11][0]) - X) < 1e-4
        assert abs(row[1] + SIZE * (0.75 + row[11][1]) - Y) < 1e-4
        if clip == "Roll":
            assert row[8][2] > 0.9999 and row[11][1] > 0.64
        if not groups or groups[-1][1] != clip:
            groups.append((i, clip))
    assert len(rows) == len(events)
    assert [s for _, s in groups if s in {"Curl", "Roll", "Rise"}] == ["Curl", "Roll", "Rise"] * 3
    assert rows[60][9] == 1 and rows[210][9] == -1 and rows[361][9] == rows[362][9]
    print("Wheel frames", groups, flush=True)
    return rows, events


def strip(rows, cam, fx):
    """Render a sequence of live skin poses, preserving the fixed red targets."""
    cell, height, size = 464, 464, 236
    keys = [21, 27, 35, 46, 61, 118, 155, 168]
    assert rows[118][15] == 0 and rows[118][2] > 0.39
    assert rows[118][8] == rows[132][8]
    page = np.vstack([paper(cell * 4, height) for _ in range(2)])
    for number, frame in enumerate(keys):
        state = rows[frame].copy()
        line, column = divmod(number, 4)
        x, y = column * cell + 105, line * height + 348
        state[0] = x - size * (0.75 + state[11][0])
        state[1] = y - size * (0.75 + state[11][1])
        page = draw(cam, page, fx, state, (frame * STEP, -1, x, y, size, cell, height))
    Path("reports").mkdir(exist_ok=True)
    png("reports/tumble.png", page)


def main():
    rows, events = motion()
    cam = Camera(Character())
    fx = Effects()
    strip(rows, cam, fx)
    if "--sheet" in sys.argv:
        return
    bg = paper()
    with tempfile.TemporaryDirectory(dir="work/rig") as temp:
        path = Path(temp) / "tumble.mp4"
        args = ["work/rig/movie", str(path), str(WIDTH), str(FPS), str(COUNT), str(HEIGHT)]
        with subprocess.Popen(args, stdin=subprocess.PIPE) as writer:
            bgra = np.full((HEIGHT, WIDTH, 4), 255, dtype="u1")
            for i, (row, event) in enumerate(zip(rows, events)):
                image = draw(cam, bg, fx, row, event)
                if i in (0, 38, 47, 51, 58, 66, 74, 92, 125, 141, 200, 209, 386, 415):
                    png("work/rig/roll-" + str(i) + ".png", image)
                bgra[:, :, :3] = image[:, :, ::-1]
                writer.stdin.write(bgra.tobytes())
            writer.stdin.close()
            if writer.wait():
                raise RuntimeError("Movie verification failed")
        path.replace("dist/Sovushka-roll.mp4")


if __name__ == "__main__":
    main()
