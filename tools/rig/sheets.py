"""Front, side, and back bind-pose orthographic views plus a flight turntable."""

from pathlib import Path
from math import pi
import numpy as np
from actions import ACTIONS, sample
from render import Camera, composite, png
from skeleton import REST, quat_xyz, deform


def sheets(c):
    root = Path("reports")
    root.mkdir(exist_ok=True)
    camera = Camera(c)
    neutral = deform(quat_xyz(REST * 0), REST * 0)
    views = []
    for yaw in [0, -pi / 2, pi]:
        pic = camera.image(neutral, 840, yaw, 0, ss=3, shadow=68, orthographic=True)
        views.append(composite(pic, (235, 244, 249))[66:-66, 142:-142])
    png(root / "views.png", np.hstack(views))
    clip = next(a for a in ACTIONS if a.name == "Glide")
    rotation, pos, _ = sample(clip, 0.22)
    m = deform(rotation, pos)
    frames = [
        composite(camera.image(m, 480, k * pi / 4, 0.125, ss=3, shadow=50), (246, 241, 231))[
            24:-24, 18:-18
        ]
        for k in range(8)
    ]
    png(root / "turn.png", np.vstack([np.hstack(frames[:4]), np.hstack(frames[4:])]))
    print("Rendered orthographic views and eight flight angles.")
