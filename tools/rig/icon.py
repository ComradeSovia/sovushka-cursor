"""Render the app and extension icons from the weighted character."""

from pathlib import Path
import numpy as np
from render import Camera, png
from skeleton import deform
from actions import ACTIONS, sample


def make_icon(c):
    # A portrait camera centered on the owl hood in a three-quarter pose.
    camera = Camera(c)
    rot, dt, _ = sample(next(a for a in ACTIONS if a.name == "Tilt"), 0.13)
    matrix = deform(rot, dt)
    yaw = -0.49
    scale = 1.81
    matrix *= scale
    matrix[:, 0, 3] += 0.078
    matrix[:, 1, 3] -= 0.423
    matrix[:, 2, 3] += 0.064 * (1 - scale)
    n = 1024
    rgba = camera.image(matrix, n, yaw, 0.08, ss=3, shadow=0)
    y, x = (np.arange(n)[:, None] + 0.5) / n, (np.arange(n)[None, :] + 0.5) / n
    t = y[:, :, None]
    sky = np.array([219.0, 242.0, 255.0]) * (1.0 - t) + np.array([107.0, 174.0, 213.0]) * t
    sky = sky + np.exp(-3.9 * ((x - 0.56) ** 2 + (y - 0.39) ** 2))[:, :, None] * [29, 16, 6]
    for u, v, r in (
        (0.202, 0.335, 0.043),
        (0.251, 0.278, 0.021),
        (0.824, 0.578, 0.045),
        (0.77, 0.675, 0.02),
    ):
        glint = (np.sqrt(abs((x - u) * 1.25)) + np.sqrt(abs(y - v))) ** 2
        k = np.clip((r - glint) * n, 0, 1)[:, :, None]
        sky = sky * (1 - k) + np.array([255, 251, 221]) * k
    a = rgba[:, :, 3:] / 255.0
    rgb = rgba[:, :, :3] * a + (1 - a) * sky
    dst = Path("art/runtime/icons")
    dst.mkdir(parents=True, exist_ok=True)
    for mac in (False, True):
        inset = 0.082 if mac else 0.015
        r = 0.5 - inset
        mask = np.clip(
            (r - (abs(x - 0.5) ** 4.75 + abs(y - 0.5) ** 4.75) ** (1 / 4.75)) * n + 0.5, 0.0, 1.0
        )
        art = np.concatenate([rgb, mask[:, :, None] * 255], axis=2).clip(0, 255)
        if mac:
            png("art/rigged/portrait.png", art)
            continue
        for s in (16, 32, 48, 128):
            if s == 48:
                # Downsample the middle 1008 px, keeping the outer transparent rim.
                pixels = art[8:-8, 8:-8]
            else:
                pixels = art
            f = len(pixels) // s
            result = pixels.reshape(s, f, s, f, 4).mean((1, 3))
            png(dst / (str(s) + ".png"), result)
