"""Silent slow-motion proof rendered from the shipping skin and motion table."""

from pathlib import Path
from math import sin, pi
import json
import subprocess
import sys
import tempfile
import numpy as np
from character import Character
from render import Camera, png
from skeleton import snap_expression
from live_reel import trace, render, Effects

FPS = 25
# Label, seconds, loops, time to reach final pose, yaw at end, transition in seconds.
# The orbit uses continuous azimuth. Match the first and final breathing pose
# so the movie can loop with no jump in the camera or the feet.
orbit_shots = [
    ("Rest", 2.4, 1, 1.0, None, 0.30),
    ("Watch", 2.4, 1, 1.0, None, 0.24),
    ("Hop", 3.2, 1, 1.0, None, 0.28),
    ("Glide", 14.0, 6, 1.0, None, 0.56),
    ("Land", 1.2, 1, 1.0, None, 0.32),
    ("Flutter", 1.6, 1, 1.0, None, 0.21),
    ("Rest", 3.2, 1, 1.0, None, 0.32),
]


def smooth(t):
    t = min(1.0, max(0.0, t))
    return t * t * (3.0 - 2.0 * t)


def performance(timeline):
    meta = json.loads(Path("art/rigged/rig.json").read_text())
    frames = np.fromfile("art/runtime/assets/motion.bin", "<f4").reshape(-1, meta["stride"]).astype(float)
    lookup = {name: (k, n, loop) for name, k, n, loop in meta["tracks"]}
    previous = frames[0]
    start = -40
    total = sum(round(shot[1] * FPS) for shot in timeline)
    index = 0
    for name, length, loops, portion, target, transition in timeline:
        offset, count, loop = lookup[name]
        for tick in range(round(length * FPS)):
            u = tick / (round(length * FPS) - 1)
            phase = loops * min(1.0, u / portion)
            f = (phase % 1 if loop else phase) * count
            k = int(f)
            a = frames[offset + k]
            b = frames[offset + min(count, k + 1)]
            aim = a + (b - a) * (f - k)
            w = smooth(tick / (FPS * transition))
            pose = previous + (aim - previous) * w
            expression = round(previous[1] if w < 0.45 else (b if f - k >= 0.5 else a)[1])
            pose[1] = expression
            m = pose[4:].reshape(-1, 3, 4).copy()
            snap_expression(m, expression)
            angle = (
                -40 + 360 * index / total
                if target is None
                else start + (target - start) * smooth(u)
            )
            yaw = angle * pi / 180
            yield name, m, yaw, max(0.0, pose[0])
            index += 1
        previous = pose
        start = target


def backdrop(size):
    y, x = (np.arange(size)[:, None] + 0.5) / size, (np.arange(size)[None, :] + 0.5) / size
    glow = np.exp(-((x - 0.46) ** 2 + (y - 0.45) ** 2) * 4.2)[:, :, None]
    sky = np.array([184.0, 216.0, 240.0]) + glow * [61, 36, 13]
    floor = np.clip((y - 0.61) / 0.42, 0.0, 1.0)[:, :, None]
    return np.rint(sky * (1 - floor) + np.array([240, 243, 239]) * floor).clip(0, 255).astype("u2")


def main():
    preview = "--quick" in sys.argv
    orbit = "--orbit" in sys.argv
    timeline = orbit_shots
    n = 448 if preview else 960
    c = Character()
    camera = Camera(c)
    background = backdrop(n)
    name = "orbit" if orbit else "slow"
    out = Path("work/rig/test.mp4") if preview else Path(f"dist/Sovushka-{name}.mp4")
    count = sum(round(shot[1] * FPS) for shot in timeline)
    if orbit:
        planned = list(performance(timeline))
        assert len(planned) == count
        headings = np.rad2deg([entry[2] for entry in planned])
        assert np.allclose(headings, np.linspace(-40, 320, count, endpoint=False))
        assert np.allclose(planned[0][1], planned[-1][1])
    else:
        planned = trace()
        count = len(planned)
        fx = Effects()
    interval = count // 2
    if preview:
        count = 20
    with tempfile.TemporaryDirectory(dir="work/rig") as temp:
        path = Path(temp) / "clip.mp4"
        with subprocess.Popen(
            ["work/rig/movie", str(path), str(n), str(FPS), str(count)], stdin=subprocess.PIPE
        ) as writer:
            for i, entry in enumerate(planned[:count]):
                name = entry[0]
                if orbit:
                    _, pose, yaw, lift = entry
                    pitch = 0.124 + 0.038 * sin(2 * pi * i / interval)
                    rgba = camera.image(pose, n, yaw, pitch, ss=2, shadow=round(84 - lift * 320))
                    a = rgba[:, :, 3:].astype("u2")
                    frame = np.empty_like(rgba)
                    frame[:, :, :3] = ((rgba[:, :, :3] * a + background * (255 - a) + 127) // 255)[
                        :, :, ::-1
                    ]
                else:
                    frame = np.empty((n, n, 4), "u1")
                    frame[:, :, :3] = render(camera, background, fx, entry)[:, :, ::-1]
                frame[:, :, 3] = 255
                writer.stdin.write(frame.tobytes())
                if orbit and (i % 70 == 0 or i == count - 1):
                    png("work/rig/orbit-" + str(i) + ".png", frame[:, :, 2::-1])
                if not orbit and i in (
                    0,
                    119,
                    124,
                    127,
                    176,
                    184,
                    232,
                    315,
                    500,
                    605,
                    709,
                    776,
                    851,
                    875,
                    915,
                    961,
                    1236,
                    1374,
                    1453,
                    1031,
                    1100,
                    1140,
                ):
                    png("work/rig/reel-" + str(i) + ".png", frame[:, :, 2::-1])
                if i % 100 == 0:
                    print("Rendered", i, name, flush=True)
            writer.stdin.close()
            if writer.wait() != 0:
                raise RuntimeError("Movie encoder or verification failed")
        path.replace(out)


if __name__ == "__main__":
    main()
