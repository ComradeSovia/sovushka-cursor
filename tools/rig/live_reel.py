"""Silent slow proof of actual Rust input, IK, gaze, animation and effects.

Only a synthetic coordinate stream is fed to the trace example. No accessibility
events or mouse movements are posted to the user's desktop.
"""

from pathlib import Path
import json
from math import atan2, cos, sin, tanh, ceil
import subprocess
import numpy as np
from skeleton import snap_expression
from sparks import tiles, RECORD, SLOTS, TILE

SIZE = 192
START = (2590.0, 1220.0)
# Output frames, seconds of simulation, input kind, X/Y displacement in points.
# -1 advances time with no input. Dwell on impact and allow complete recovery.
STORY = [
    (109, 2.88, 5, 0, 0),
    (57, 0.54, 1, 0, 0),
    (57, 0.54, 3, 0, 0),
    (48, 0.65, 10, 0, 0),
    (9, 0.09, 1, 0, 0),
    (86, 1.05, 0, 112, 25),
    (38, 0.57, 2, 0, 0),
    (54, 0.94, 0, -58, -13),
    (70, 1.18, 0, -255, -50),
    (64, 2.30, -1, 0, 0),
    (94, 1.92, 0, -1632, -251),
    (44, 0.78, 1, -147, 0),
    (162, 2.04, 4, 0, 0),
    (162, 2.04, 7, 0, 0),
    (104, 1.43, 8, 0, 0),
    (70, 1.83, "shift", 0, 0),
    (48, 1.22, "tilt", 0, 0),
    (76, 2.02, "groom", 0, 0),
    (72, 1.85, "observe", 0, 0),
    (80, 1.99, "play", 0, 0),
    (80, 2.15, "stretch", 0, 0),
    (107, 1.96, "sleep", 0, 0),
    (51, 0.81, 5, 0, 0),
]


def stream():
    frames = []
    t = active = 0.0
    x, y = START
    for part, (count, duration, kind, sx, sy) in enumerate(STORY):
        if isinstance(kind, str):
            # Skip only the long idle gaps, without accelerating the actions.
            t = (
                active
                + {
                    "shift": 2.64,
                    "tilt": 5.06,
                    "groom": 6.96,
                    "observe": 9.54,
                    "play": 12.41,
                    "stretch": 15.02,
                    "sleep": 19.93,
                }[kind]
            )
            kind = -1
        for k in range(count):
            u = k / count
            emit = kind if not k or kind == 0 else -1
            if kind in (4, 7) and k == 57:
                emit = kind
            if (part == 1 or part == 3) and k == 12:
                emit = 2 if kind == 1 else 11
            f = (k + 1) / count if kind == 0 else 0
            if part == 8:
                f=min(1.,f*2.5)
                if k>=28:emit=-1
            if part == 10:
                f = min(1.0, f * 4.8)
                if k > 20:
                    emit = 3 if k==39 else -1
            if part==11:
                f=1
                if k==6:emit=2
            if emit >= 0:
                active = t + duration * u
            frames.append((t + duration * u, emit, x + sx * f, y + sy * f, SIZE, 4400, 2700))
        x += sx
        y += sy
        t += duration
    return frames


def contact_error(row, height):
    """Distance to the intended point on the visible sphere, in body heights."""
    boot = row[4] == 14
    side = row[9]
    tip = row[(23 if boot else 12) + int(side < 0)]
    x,y,z = (-.71*side,.28,-.64) if boot else (-.355*side,.83,-.4)
    cp,sp=row[7][2:]
    normal=np.array([x,z*sp-y*cp])/np.linalg.norm([x,y,z])
    r=row[30]/height
    return np.linalg.norm(np.array(tip)-row[11]-normal*r)


def trace():
    frames = stream()
    text = "".join(" ".join(map(str, f)) + "\n" for f in frames)
    answer = subprocess.run(
        ["cargo", "run", "--offline", "--quiet", "--example", "trace"],
        input=text,
        check=True,
        text=True,
        capture_output=True,
    )
    names = [a[0] for a in json.loads(Path("art/rigged/rig.json").read_text())["tracks"]]
    result = []
    hits = set()
    for event, line in zip(frames, answer.stdout.splitlines()):
        row = json.loads(line)
        x, y = event[2:4]
        name = names[row[4]]
        assert abs(row[0] + SIZE * (0.75 + row[11][0]) - x) < 1e-5
        assert abs(row[1] + SIZE * (0.75 + row[11][1]) - y) < 1e-5
        if name in ("Kick", "Tap"):
            if contact_error(row, SIZE) < 1e-4:
                hits.add(name)
        point = (
            0.309 + 0.09 * tanh((x - START[0]) / 168.0),
            0.731 + 0.056 * tanh((y - START[1]) / 96.0),
        )
        result.append((name, row, point))
    assert hits == {"Kick", "Tap"}, hits
    assert set(name for name, _, _ in result) == set(names)-{"Hop","Glide"}, set(names)-{"Hop","Glide"} - set(
        name for name, _, _ in result
    )
    assert len(result) == len(frames)
    return result


class Effects:
    """Bilinear premultiplied sampling of the same offline vector glyphs as CA."""

    def __init__(self):
        raw = tiles(raw=True).astype("f4") / 255.0
        raw[:, :, :3] *= raw[:, :, 3:]
        self.tex = (
            raw.reshape(4, TILE, 8, TILE, 4).transpose(0, 2, 1, 3, 4).reshape(32, TILE, TILE, 4)
        )
        self.records = Path("art/runtime/assets/fx.bin").read_bytes()

    def blit(self, out, glyph, alpha, x, y, w, h, angle):
        if alpha <= 0 or min(w, h) < 0.5:
            return
        c, s = cos(angle), sin(angle)
        dw, dh = (abs(c) * w + abs(s) * h) * 0.5, (abs(c) * h + abs(s) * w) * 0.5
        x0, y0 = max(0, int(x - dw)), max(0, int(y - dh))
        x1, y1 = min(out.shape[1], ceil(x + dw)), min(len(out), ceil(y + dh))
        if x1 <= x0 or y1 <= y0:
            return
        X = np.arange(x0, x1, dtype="f4")[None, :] + 0.5 - x
        Y = np.arange(y0, y1, dtype="f4")[:, None] + 0.5 - y
        u = np.clip((c * X + s * Y) * (TILE / w) + (TILE - 1) * 0.5, 0, TILE - 1.0001)
        v = np.clip((c * Y - s * X) * (TILE / h) + (TILE - 1) * 0.5, 0, TILE - 1.0001)
        i, j = u.astype("i4"), v.astype("i4")
        a, b = (u - i).astype("f4")[:, :, None], (v - j).astype("f4")[:, :, None]
        tex = self.tex[glyph]
        pix = ((1 - a) * tex[j, i] + a * tex[j, i + 1]) * (1 - b) + (
            (1 - a) * tex[j + 1, i] + a * tex[j + 1, i + 1]
        ) * b
        dst = out[y0:y1, x0:x1, :3]
        dst[:] = np.minimum(
            255, 255 * alpha * pix[:, :, :3] + (1 - alpha * pix[:, :, 3:]) * dst + 0.5
        )

    def draw(
        self,
        out,
        index,
        scale,
        cx,
        cy,
        px,
        py,
        trail=0.0,
        guide=0.0,
        pulse=0.0,
        height=SIZE,
        marble=(0., 0., 0.),
        scene=None,
    ):
        ratio = scale / height
        if guide and scene is None:
            width = max(20.0, min(49.0, height * 0.25)) * (0.80 + 0.20 * guide) * ratio
            self.blit(out, 28, 0.68 * guide, px, py, width, width, 0)
        if pulse:
            width = max(33.0, height * 0.59) * (1.0 - 0.78 * pulse * pulse) * ratio
            self.blit(out, 11, pulse, px, py+.8165*ratio*(scene[1][30] if scene else 0), width, width*.57735, 0)
        for slot in range(SLOTS):
            id_, alpha, x, y, w, h, a = RECORD.unpack_from(
                self.records, (index * SLOTS + slot) * RECORD.size
            )
            if not alpha:
                break
            bx, by = (px, py) if id_ >= 32 else (cx, cy)
            if trail and id_ < 32:
                from math import atan2, hypot
                right, down=cos(trail),sin(trail)/3**.5
                x,y=x*right,y+x*down
                if id_==21:
                    w*=hypot(right,down)
                    a+=1000*atan2(down,right)
            self.blit(
                out,
                id_ & 31,
                alpha / 255,
                bx + scale * x * 0.001,
                by + scale * y * 0.001,
                scale * w * 0.001,
                scale * h * 0.001,
                a * 0.001,
            )
        dx,dy,squash=marble
        if scene is not None:
            camera, row = scene
            camera.ball(out,cx,cy,px+dx*ratio,py+dy*ratio,scale,row[30]*ratio,row[29],guide,squash)
        else:
            size=ratio*2.8*max(5.6,min(20.5,3.15+height*.063))
            self.blit(out,23,1.0,px+dx*ratio,py+dy*ratio,size,size,0.)


def render(camera, background, fx, record):
    name, row, point = record
    pose = row[8]
    mat = np.array(pose[4:]).reshape(-1, 3, 4)
    snap_expression(mat, round(pose[1]))
    v = row[7]
    n = len(background)
    unit = 2 * round(n * 0.272)
    res = unit * 3 // 2
    body = camera.image(
        mat,
        res,
        atan2(v[1], v[0]),
        atan2(v[3], v[2]),
        ss=2,
        shadow=round(84 - max(0.0, pose[0]) * 320),
        lying=pose[2] > 0.5,
    )
    # The close-up camera follows the character when a destination goes
    # outside the shot. Preserve exact marker-to-feather separation even
    # off screen. The separate chase movie has a fixed, full-field camera.
    cx = min(0.625 * n, max(0.375 * n, point[0] * n - row[11][0] * unit))
    cy = min(0.579 * n, max(0.392 * n, point[1] * n - row[11][1] * unit))
    px, py = cx + row[11][0] * unit, cy + row[11][1] * unit
    x, y = round(cx - res * 0.5), round(cy - res * 0.5)
    x0, y0, x1, y1 = max(0, x), max(0, y), min(n, x + res), min(n, y + res)
    rgba = body[y0 - y : y1 - y, x0 - x : x1 - x]
    if rgba.shape != body.shape:
        assert int(rgba[:, :, 3].sum()) == int(body[:, :, 3].sum()), name
    out = background.astype("u1")
    dst = out[y0:y1, x0:x1]
    a = np.rint(rgba[:, :, 3:]*row[31][0]).astype("u2")
    dst[:] = (rgba[:, :, :3] * a + dst * (255 - a) + 127) // 255
    fx.draw(out, row[10], unit, cx, cy, px, py, row[18], row[16], row[17], marble=row[26],scene=(camera,row))
    return out
