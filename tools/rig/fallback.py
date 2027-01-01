"""Generate compact 12 x 15 directional atlases from the same weighted character."""

from math import pi, atan2
import json
import subprocess
from skeleton import snap_expression
import numpy as np
from render import Camera, png
from export import ASSETS
from actions import ACTIONS

SPECIAL = [
    ("Rest", 0),
    ("Watch", 0.11),
    ("Watch", 0.38),
    ("Wake", 0.60),
    ("Tap", 0.06),
    ("Tap", 0.25),
    ("Tap", 0.52),
    ("Tap", 0.73),
    ("Tilt", 0.40),
    ("Tilt", 0.75),
    ("Hold", 0.28),
    ("Hold", 0.74),
    ("Flutter", 0.32),
    ("Flutter", 0.68),
    ("Land", 0.35),
    ("Land", 0.68),
    ("Sleep", 0.61),
    ("Sleep", 1.0),
]


def contacts():
    """Bake both feet and wings at actual contact using the live controller."""
    requests = []
    output = {}
    for button in [3, 1]:
        for side in (-1, 1):
            x = 1320 if side > 0 else 520
            t = len(requests) * 2.0
            requests.append((t, 100 + button, x, 470, 180, 1440, 900))
            for u in [0.065, 0.25, 0.49, 0.79]:
                requests.append(
                    (t + (0.48 if button == 1 else 0.36) * u, -1, x, 470, 180, 1440, 900)
                )
            requests.append((t + 0.51, 2, x, 470, 180, 1440, 900))
    for x in (520, 1320):
        t = len(requests) * 2.0
        requests.append((t, 105, x, 470, 180, 1440, 900))
        for u in (0.193, 0.32):
            requests.append((t + 2.76 + 1.68 * u, -1, x, 470, 180, 1440, 900))
    # The compact hold cells use real braced legs and both sleeve chains.
    # Sample a quiet grip followed by a short pull in its original octant.
    for sign, x in [(-1,520),(1,1320)]:
        t = len(requests)*2.0
        for dt, event, dx, dy in [
            (0.,101,0,0), (.04,0,4,0), (.16,0,11,4), (.26,-1,11,4),
            (.55,0,16,6), (.63,0,39,19), (.642,-1,39,19)
        ]:
            requests.append((t+dt,event,x+sign*dx,470+dy,180,1440,900))
    data = "".join(" ".join(map(str, row)) + "\n" for row in requests)
    rows = subprocess.run(
        ["cargo", "run", "--offline", "--quiet", "--example", "trace"],
        input=data,
        stdout=subprocess.PIPE,
        text=True,
        check=True,
    )
    for request, line in zip(requests, rows.stdout.splitlines()):
        if request[1] != -1:
            continue
        row = json.loads(line)
        pose = row[8]
        m = np.array(pose[4:]).reshape(-1, 3, 4)
        snap_expression(m, round(pose[1]))
        output[row[3]] = (m, atan2(row[7][1], row[7][0]), 77, atan2(row[7][3], row[7][2]))
    assert len(output) == 24 and {10,11,28,29,*range(164,168)} <= output.keys(), list(output)
    return output


def locomotion():
    """All eight run, hop and flight headings are solved by the live rig."""
    data = subprocess.run(
        ["cargo", "run", "--offline", "--quiet", "--example", "directions"],
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    )
    poses = {}
    for line in data.stdout.splitlines():
        index, view, pose = json.loads(line)
        mat = np.array(pose[4:]).reshape(-1, 3, 4)
        snap_expression(mat, int(pose[1]))
        yaw, pitch = atan2(view[1], view[0]), atan2(view[3], view[2])
        poses[index] = (mat, yaw, round(77 - max(0.0, pose[0]) * 280), pitch)
    assert set(poses) == set(range(36, 112))
    return poses


def atlas(c, frames, ranges):
    camera = Camera(c)
    lengths = {a.name: a.frames for a in ACTIONS}
    poses = []
    taps = contacts()
    travel = locomotion()
    for i in range(180):
        pitch = np.arcsin(1 / np.sqrt(3))
        if i in taps:
            poses.append(taps[i])
            continue
        if i < 36:
            side = -1 if i < 18 else 1
            yaw = side * pi / 4
            action, t = SPECIAL[i % 18]
        elif i >= 176:
            side = 1 if i >= 178 else -1
            yaw = side * pi / 4
            action, t = "Blink", 0.205 if i % 2 == 0 else 0.72
        elif i >= 168:
            yaw = (i-168) * pi / 4
            side = 1 if 169 <= i <= 172 else -1
            action, t = "Slide", 0.48
        elif i >= 162:
            assert i in (162,163)
            side = 1 if i == 163 else -1
            yaw = side * pi / 4
            action, t = "Glance", 0.60
        elif i >= 156:
            octant = [0,2,3,4,5,6][i-156]
            side = 1 if 0 < octant <= 4 else -1
            yaw = octant*pi/4
            action, t = "Rest", 0.0
        elif i >= 148:
            side = 1 if i >= 152 else -1
            yaw = side * pi / 4
            action, t = [("Shuffle", 0.34), ("Preen", 0.59), ("Peek", 0.51), ("Stretch", 0.42)][
                (i - 148) % 4
            ]
        elif i >= 144:
            side = 1 if i >= 146 else -1
            yaw = side * 0.16
            action, t = "Curl", 0.43 if i % 2 == 0 else 0.715
        elif i >= 140:
            side = 1 if i % 2 else -1
            yaw = side * pi / 4
            action, t = "Sleep", 0.115 if i < 142 else 0.32
        elif i >= 124:
            side = 1 if i >= 128 else -1
            yaw = side * 0.41
            action, t = "Stumble", [0.14, 0.36, 0.55, 0.83][(i - 124) % 4]
        elif i >= 112:
            side = 1 if i >= 118 else -1
            yaw = side * 0.16
            action, t = "Roll", [0, 0.16, 0.33, 0.50, 0.66, 0.85][(i - 112) % 6]
        else:
            poses.append(travel[i])
            continue
        f = frames[ranges[(action, side)] + round(lengths[action] * t)]
        if action in ("Sleep","Wake"):
            yaw = side * (pi / 4 - (pi / 4 - 0.09) * f[2])
        poses.append((f[4:].reshape(-1, 3, 4), yaw, round(77 - max(0.0, f[0]) * 280), pitch))
    # A separate, transparent render for the settings window. Its ball has
    # its own layer so both controls can preview their real logical sizes.
    m, yaw, shadow, pitch = poses[163]
    png(ASSETS / "perch.png", camera.image(m, 768, yaw, pitch, 3, shadow))
    for size in (96, 192, 32, 48, 64, 128, 256, 320):
        res = size * 3 // 2
        # Remove only empty margins. Keep the 1.5H anchor and at least one
        # transparent pixel at each edge, including the widest sleeping pose.
        dx, dy = round(0.15 * size) - 1, round(0.112 * size) - 1
        if size == 32:
            dx, dy = 3, 2
        if size == 64:
            dx = 8
        width, height = res - 2 * dx, res - 2 * dy
        out = np.zeros((height * 15, width * 12, 4), "u1")
        for k, (m, yaw, shadow, pitch) in enumerate(poses):
            row, col = divmod(k, 12)
            image = camera.image(
                m,
                res,
                yaw,
                pitch,
                4 if size <= 96 else 2,
                shadow,
                lying=(112 <= k < 124 or 144 <= k < 148 or k in (16,17,34,35)),
            )
            alpha = image[:, :, 3]
            y, x = np.nonzero(alpha)
            assert x.min() > dx and x.max() < res - dx - 1, (size, k, x.min(), x.max())
            assert y.min() > dy and y.max() < res - dy - 1, (size, k, y.min(), y.max())
            out[row * height : (row + 1) * height, col * width : (col + 1) * width] = image[
                dy:-dy, dx:-dx
            ]
        png(ASSETS / f"{size}.png", out)
        print("Baked", size, flush=True)
