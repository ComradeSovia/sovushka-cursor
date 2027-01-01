"""One small RGBA sprite sheet and a bounded particle track per motion sample.

All offsets use character heights with +Y down. A contact-anchored particle is
translated by the real input hotspot, independently of the character's lag.
"""

from math import cos, sin, pi, tau
from pathlib import Path
import struct
import numpy as np
from render import png
from actions import ease, bell

TILE = 96
SLOTS = 12
ASSETS = Path("art/runtime/assets")
NAMES = [
    "sun",
    "ice",
    "warm",
    "cool",
    "star",
    "drop",
    "pink",
    "puff",
    "dash",
    "wind",
    "wave",
    "hoop",
    "pulse",
    "glow",
    "heart",
    "sleep",
    "sweat",
    "watch",
    "dust",
    "cloud",
    "spark",
    "streak",
    "flash",
    "locator",
    "twirl",
    "pearl",
    "bubble",
    "sheen",
    "ring",
    "windup",
    "shine",
    "soft",
]
# One-byte glyph and opacity, two signed offsets, size, and an angle in radians.
RECORD = struct.Struct("<BBhhHHh")


def marble(x, y):
    """Orthographic sphere with a lacquer coat, diffuse key and lower bounce.

    The geometric centre is always (0,0). The floor shadow is a distinct
    pass, so a change of illumination cannot move the actual hotspot.
    Return premultiplied sRGB as used by the rest of the glyph generator.
    """
    r = np.hypot(x, y)
    a, b = x / 0.715, y / 0.715
    z = np.sqrt(np.clip(1 - a * a - b * b, 0, 1))
    key = np.clip(-0.49 * a - 0.63 * b + 0.596 * z, 0, 1)
    bounce = np.exp(-((b - 0.62) / 0.30) ** 2 - ((a - 0.23) / .86) ** 2)
    fresnel = (1 - z) ** 2.2
    # A saturated cherry core and a thin warm caustic at the lower edge.
    rgb = np.stack([132 + 106 * np.sqrt(key) + 35 * z,
                    3 + 25 * key + 13 * key**4,
                    19 + 10 * z + 28 * key**2], axis=-1)
    rgb += bounce[..., None] * [83, 11, 12] + fresnel[..., None] * [46, 37, 46]
    rim = np.exp(-((r/.715-.83)/.075)**2) * np.maximum(.3*a+.9*b, 0)**2
    rgb += rim[..., None] * [116, 87, 47]
    # The reflected soft box and the two pin lights follow the normal field.
    hx = a + .31
    hy = b + .435
    highlight = ((hx - hy * .55) / .37)**2 + ((hy + hx * .55) / .235)**2
    box = np.exp(-highlight**2 * 1.65)
    halo = np.exp(-highlight * .52)
    pin = np.exp(-((a+.59)**2+(b+.095)**2)/.009)
    side = np.exp(-((a-.665)**2+(b-.24)**2)/.012)
    spec = np.clip(.92*box + .35*halo + .97*pin + .63*side,0,1)
    rgb = np.minimum(rgb,255)*(1-spec[...,None]) + spec[...,None]*[255,255,248]
    out = np.zeros((*x.shape,4))
    shadow = np.hypot((x-.036)/.83,(y-.756)/.24)
    out[...,3]=.47*np.maximum(0,1-shadow**2)**2
    out[...,:3]=out[...,3:]*[59,18,44]
    for boundary, color in [(0.856,[68,14,39]),(.807,[255,248,235]),(.715,rgb)]:
        pick=r<=boundary
        out[pick,:3]=color if isinstance(color,list) else color[pick]
        out[pick,3]=1
    return out


def cursor_icon():
    # Odd dimensions place the CSS cursor pivot in the centre pixel.
    axis = 2 * (np.arange(21 * 10) + 0.5) / (21 * 10) - 1
    pixels=marble(*np.meshgrid(axis,axis)).reshape(21,10,21,10,4).mean(axis=(1,3))
    pixels[..., :3] /= np.maximum(pixels[..., 3:],.0001)
    pixels[..., 3] *= 255
    return np.rint(pixels).clip(0,255).astype("u1")


def tiles(raw=False):
    n = TILE * 3
    axis = 2 * (np.arange(n) + 0.5) / n - 1
    x, y = np.meshgrid(axis, axis)
    r = np.hypot(x, y)
    angle = np.arctan2(y, x)
    canvas = np.zeros((n, n, 4))

    def layer(alpha, color):
        v = np.clip(np.asarray(alpha, dtype=float), 0, 1)[:, :, None]
        canvas[:, :, :3] *= 1 - v
        canvas[:, :, :3] += np.array(list(bytes.fromhex(color))) * v
        canvas[:, :, 3:] += v * (1 - canvas[:, :, 3:])

    def disk(u, v, rx, ry):
        return np.hypot((x - u) / rx, (y - v) / ry)

    def cut(t, edge=0.012):
        return np.clip(0.5 - t / edge, 0, 1)

    def path(points):
        d = np.ones_like(x) * 5
        for (u, v), (a, b) in zip(points, points[1:]):
            dx, dy = a - u, b - v
            k = np.clip(((x - u) * dx + (y - v) * dy) / (dx * dx + dy * dy), 0, 1)
            d = np.minimum(d, np.hypot(x - u - dx * k, y - v - dy * k))
        return d

    def outlined(distance, inside, outline, width, shine=True):
        if shine:
            layer(cut(distance - width - 0.052) * 0.95, "fffaf0")
        layer(cut(distance - width), outline)
        layer(cut(distance), inside)

    def arc(rad, width, color, outline):
        d = np.abs(r - rad)
        layer(cut(d - width * 1.6) * 0.8, outline)
        layer(cut(d - width), color)

    sheet = np.zeros((TILE * 4, TILE * 8, 4), "u1")
    for number, name in enumerate(NAMES):
        canvas.fill(0.0)
        if name in ("sun", "ice", "spark", "shine"):
            star = (np.sqrt(np.abs(x) * 1.32) + np.sqrt(abs(y))) ** 2
            tint = {"sun": "ffd65c", "ice": "9eeaff", "spark": "ff9372", "shine": "fff6b8"}[name]
            rim = {"sun": "e67924", "ice": "468bc6", "spark": "d83b48", "shine": "ffb63a"}[name]
            outlined(star - 0.633, tint, rim, 0.15)
            layer(cut(star - 0.335), "fffef0")
        elif name == "star":
            a = (angle + pi / 2 + pi / 5) % (tau / 5) - pi / 5
            edge = r * (np.cos(a) + 1.55 * np.abs(np.sin(a)))
            outlined(edge - 0.74, "ffdc66", "dd7527", 0.094)
            layer(cut(edge - 0.50), "fff4a8")
        elif name in ("drop", "sweat"):
            outlined(
                disk(0, 0.18, 0.4, 0.55)
                + 1.16 * np.maximum(-y, 0.0) * abs(x)
                - 0.42 * np.maximum(-y, 0.0)
                - 1.0,
                "65d9ff",
                "317abc",
                0.121,
            )
            layer(cut(disk(-0.135, 0.24, 0.082, 0.146) - 1), "dbffff")
        elif name in ("warm", "cool", "dash", "wind", "pulse", "streak"):
            color, edge = {
                "warm": ("ffce49", "d45934"),
                "cool": ("80f4ff", "417ad0"),
                "dash": ("fff6d2", "d78045"),
                "wind": ("ffffff", "76afd5"),
                "pulse": ("ff6071", "bf3442"),
                "streak": ("d1f6ff", "6bafcb"),
            }[name]
            d = (
                disk(0.0, 0.0, 0.77, 0.41)
                if name in ("wind", "streak", "dash")
                else path([(-0.45, 0.0), (0.45, 0.0)]) / 0.32
            )
            outlined(d - 1.0, color, edge, 0.158)
            layer(cut(disk(-0.09, -0.075, 0.5, 0.092) - 1) * 0.92, "fffdf6")
        elif name in ("wave", "hoop", "pink", "bubble", "ring"):
            edge, color = {
                "wave": ("367ad0", "b0faff"),
                "hoop": ("d96832", "fff085"),
                "pink": ("bd2c57", "ff899a"),
                "bubble": ("7492db", "fffaff"),
                "ring": ("c63f40", "ff505d"),
            }[name]
            arc(0.802, 0.054, color, edge)
            layer(cut(abs(r - 0.775) - 0.023) * cut(y + 0.22), "fffef6")
        elif name in ("flash", "glow", "soft"):
            color = {"flash": "fff9b2", "glow": "fffdf1", "soft": "b8f5ff"}[name]
            layer(np.clip(1.0 - r, 0, 1) ** 1.4, color)
        elif name in ("twirl", "sheen", "windup"):
            tint = "fff5bf" if name == "twirl" else "cdf5ff" if name == "sheen" else "ffc095"
            select = np.clip(1.0 - (angle / 1.26) ** 2, 0.0, 1.0)
            layer(
                cut(abs(r - 0.79) - 0.08 * select) * select,
                "bf7747" if name != "sheen" else "436ac3",
            )
            layer(cut(abs(r - 0.79) - 0.056 * select) * select, tint)
        elif name == "heart":
            k, y2 = x * 1.78, -y * 1.76
            d = k * k + (y2 - 0.58 * np.cbrt(k * k) + 0.20) ** 2
            outlined(d - 0.89, "ff788a", "c33d54", 0.14)
            layer(cut(disk(-0.255, -0.28, 0.116, 0.085) - 1.0) * 0.95, "fff6db")
        elif name == "sleep":
            d = path([(-0.44, -0.48), (0.46, -0.48), (-0.46, 0.48), (0.44, 0.48)])
            outlined(d - 0.131, "9888db", "503777", 0.065)
        elif name == "watch":
            ts = np.linspace(-2.9, 0.45, 24)
            points = [(0.38 * cos(t), -0.26 + 0.37 * sin(t)) for t in ts] + [
                (0.005, 0.20),
                (0.005, 0.245),
            ]
            d = np.minimum(path(points), np.hypot(x - 0.01, y - 0.61) - 0.014)
            outlined(d - 0.124, "ffca58", "a95c31", 0.06)
        elif name in ("dust", "puff"):
            # Soft, asymmetric wisps along the floor. No isolated circular
            # flecks, hard rims or bright centre that could read as a cursor.
            trail = y - .12 * np.sin(3.1 * x + .24) + .11 * x
            taper = np.maximum(0., 1. - x * x) ** 1.7
            broad = np.exp(-((trail - .10) / (.30 + .10 * x)) ** 2)
            crest = np.exp(-((trail + .06 + .11 * x) / .143) ** 2)
            layer(.32 * taper * broad, "9eabc0")
            layer(.68 * taper * crest, "fffaf3")
            if name == "puff":
                haze = np.exp(-disk(-.06, -.15, .55, .316) ** 2)
                layer(.39 * haze * taper, "f0f3f6")
        elif name == "cloud":
            d = np.minimum.reduce([
                disk(-0.44, 0.14, 0.312, 0.31),
                disk(-0.03, -0.06, 0.454, 0.48),
                disk(0.405, 0.095, 0.34, 0.36),
                disk(0.03, 0.24, 0.48, 0.263),
            ])
            layer(cut(d - 1.10) * 0.9, "80bedd")
            layer(cut(d - 1), "d3f0ff")
            layer(cut(d - 0.74) * 0.92, "fffdf3")
        elif name == "pearl":
            outlined(r - 0.44, "c3f5ff", "4a9cd4", 0.106)
        elif name == "locator":
            canvas[:] = marble(x,y)
        else:
            raise ValueError(name)
        pixels = canvas.reshape(TILE, 3, TILE, 3, 4).mean(axis=(1, 3))
        pixels[:, :, :3] /= np.maximum(pixels[:, :, 3:], 0.0001)
        pixels[:, :, 3] *= 255
        row, col = divmod(number, 8)
        sheet[row * TILE : (row + 1) * TILE, col * TILE : (col + 1) * TILE] = np.rint(pixels).clip(
            0, 255
        )
    if raw:
        return sheet
    png(Path("work/rig/marble.png"),sheet[2*TILE:3*TILE,7*TILE:8*TILE])
    png(Path("work/rig/cursor.png"),cursor_icon())
    png(ASSETS / "effects.png", sheet)
    return (ASSETS / "effects.png").read_bytes()


def particles(clip, t, s):
    data = []

    def add(name, x, y, width, alpha=1.0, angle=0.0, height=None, pin=False):
        if alpha <= 0.007 or width < 0.002:
            return
        height = height or width
        data.append(
            RECORD.pack(
                NAMES.index(name) + (32 if pin else 0),
                round(min(alpha, 1) * 255),
                round(x * 1000),
                round(y * 1000),
                round(width * 1000),
                round(height * 1000),
                round(angle * 1000),
            )
        )

    def hit(*args, **kwargs):
        add(*args, pin=True, **kwargs)

    if clip in ("Kick", "Tap"):
        warm = clip == "Kick"
        impact = 0.235 if warm else 0.195
        if t < impact:
            hit("windup" if warm else "sheen", 0, 0, 0.30 - t * 0.65, 0.62, -1.85)
        else:
            u = min(1.0, (t - impact) / (1 - impact))
            burst = 1.0 - (1.0 - u) ** 3
            fade = 1 - ease(0.34, 0.99, u)
            hit("flash" if warm else "soft", 0, 0, 0.30 + 0.17 * burst, 0.58 * (1 - u) ** 2)
            hit(
                "hoop" if warm else "wave",
                0,
                0,
                0.142 + 0.368 * burst,
                0.94 * (1 - ease(0.1, 0.77, u)),
            )
            if not warm:
                hit("wave", 0, 0, 0.11 + 0.26 * burst, 0.82 * (1 - u))
            for i, a in enumerate((-0.24, -1.08, -1.97, -2.62, -3.35, 0.76, 1.98)):
                a += 0.16 * s * (u - 0.5)
                radius = 0.073 + (0.265 if i % 2 else 0.21) * burst
                x, y = cos(a) * radius, sin(a) * radius
                if i in (0, 2, 4, 6):
                    glyph = (
                        ("star" if i == 2 else "sun") if warm else ("ice" if i % 4 == 0 else "drop")
                    )
                    hit(
                        glyph,
                        x,
                        y + 0.066 * u * u,
                        0.165 * (1 - 0.46 * u),
                        fade,
                        a + pi / 2 + u * 0.88 * s,
                    )
                else:
                    hit(
                        "warm" if warm else "cool",
                        x,
                        y,
                        0.17 * (1 - 0.62 * u),
                        fade,
                        a,
                        0.071 * (1 - 0.65 * u),
                    )
    elif clip == "Hold":
        a = t * tau
        for k in (-1, 1):
            hit(
                "windup",
                k * 0.022,
                0,
                0.223 + 0.03 * sin(a),
                0.92,
                0.17 * sin(a) + (pi if k < 0 else 0.0),
            )
        add(
            "heart",
            -0.29 * s + 0.024 * sin(a),
            -0.16 - 0.31 * t,
            0.14 + 0.05 * sin(pi * t),
            sin(pi * t) ** 0.6,
            0.18 * s,
        )
    elif clip == "Flutter":
        f = 1 - ease(0.34, 1, t)
        hit("ring", 0, 0, 0.18 + 0.57 * ease(0, 1, t), f)
        hit("pink", 0, 0, 0.1 + 0.36 * ease(0, 0.85, t), f * 0.84)
        for k in range(4):
            a = k * pi / 2
            r = 0.11 + 0.24 * t
            hit("pulse", r * cos(a), r * sin(a), 0.099, f, a, 0.051)
    elif clip in ("Run", "Walk", "Hop"):
        # One tapered wake per toe-off, close to the floor through the step.
        u = t * 2 % 1.
        fade = sin(pi * u) ** .9
        alpha = .58 if clip == "Run" else .28
        add("puff", -s * (.064 + .175 * u), .412 - .019 * u,
            .158 + .113 * u, fade * alpha, s * .076, .075 + .033 * u)
    elif clip == "Slide":
        # Ground-parallel scrape and a short, fading spray of snow.
        for i in range(4):
            q=(t*1.35+i*.24)%1
            a=sin(pi*q)*sin(pi*t)**.6
            add("puff",-s*(.10+.32*q),.398-.026*q-.015*(i%2),.12*(1-.5*q),a*.82)
            add("spark",-s*(.146+.32*q),.39-.11*sin(q*pi)-i*.012,.070*(1-q),a,s*q)
        add("streak",-s*.188,.411,.50*sin(pi*t),.78*sin(pi*t),0,.031)
    elif clip == "Blink":
        # The source and destination sit on the same isometric plane.
        local=t/.375 if t<.375 else (t-.375)/.625
        power=sin(pi*local)**.64
        r=(.72-.43*local) if t<.375 else (.38+.69*local)
        add("ice",0,.402,r,power,0,r*.57735)
        add("shine",0,-.013,.65+.45*power,power*.76,0,1.24)
        for i in range(4):
            a=2*pi*i/4+.48
            x=.32*cos(a)*(.65+.44*local)
            y=.33-local*(.65+.21*(i%2))
            add("streak",x,y+.063,.44,power*.81,pi/2,.045)
            add("star" if i%2 else "sheen",x,y-.095,.15*power,power,pi*local*.75)
    elif clip == "Glide":
        for i in range(5):
            u = (t + i * 0.38) % 1.0
            a = sin(u * pi)
            add(
                "streak" if i % 2 else "wind",
                -s * (0.235 + 0.22 * u),
                -0.03 + 0.092 * i + 0.06 * u,
                0.37 * a,
                0.98 * a,
                -s * 0.25,
                0.043 if i % 2 else 0.03,
            )
        add(
            "ice", -s * 0.39, 0.282 + 0.075 * sin(t * tau), 0.096 + 0.039 * cos(t * tau), 0.87, 0.22
        )
    elif clip == "Stumble":
        for i in range(3):
            a = t * tau * 1.6 * s + i * tau / 3.0
            opacity = ease(0, 0.11, t) * (1 - ease(0.53, 0.87, t))
            add(
                "star" if i != 1 else "sun",
                0.296 * cos(a) + 0.11 * s * sin(10 * t),
                -0.55 + 0.059 * sin(a),
                0.128 + 0.038 * sin(a),
                opacity,
                0.4 + a,
            )
        for k in (-1, 1):
            u = (t - (0.22 if k == 1 else 0)) / 0.49
            if 0 < u < 1:
                add(
                    "sweat",
                    s * k * (0.28 + 0.17 * u),
                    -0.36 + 0.20 * u * u,
                    0.17,
                    sin(pi * u) ** 0.7,
                    -s * k * 0.51,
                )
    elif clip == "Roll":
        for i in range(3):
            u = (t + i / 3) % 1
            k = sin(u * pi) ** 0.75
            add(
                "puff",
                s * (0.23 - 0.62 * u),
                0.455 - 0.05 * u,
                0.19 * k,
                0.88 * k,
                s * 0.24,
                0.12 * k,
            )
            add("dust", s * (.18 - .69 * u), .453 - .036 * u, .26 * k, .65 * k, s * .08, .08)
        for i in (-1, 1):
            a = tau * t + i * 0.9
            add(
                "ice" if i < 0 else "sun",
                0.32 * i + 0.08 * cos(a),
                -0.107 + 0.048 * sin(a),
                0.113,
                0.7 - 0.26 * cos(a),
                a,
            )
    elif clip == "Curl" or clip == "Rise":
        p = t if clip == "Curl" else (1 - t)
        k = bell(p, 0.68, 0.32)
        add("puff", s * (0.27 + 0.17 * p), 0.456, 0.20, k, 0, 0.13)
        add("puff", -s * (0.18 + 0.18 * p), 0.464, 0.137, k, 0, 0.09)
    elif clip == "Shuffle":
        for i in (0.49, 0.82):
            k = bell(t, i, 0.10)
            add("dust", s * (.12 + .09 * k), .429, .186, .42 * k, s * .11, .070)
    elif clip == "Preen":
        k = bell(t, 0.41, 0.13) + bell(t, 0.68, 0.13)
        add("ice", s * 0.30, -0.144 - 0.054 * k, 0.12 * k, k, 0.34)
    elif clip == "Peek":
        k = bell(t, 0.57, 0.27)
        add("watch", -0.31 * s, -0.30 - 0.065 * k, 0.164 * k, k, -0.16 * s)
    elif clip == "Land":
        for sign in (-1, 1):
            u = ease(0.04, 0.94, t)
            f = sin(pi * u) ** 0.57
            add("puff", sign * (0.09 + 0.19 * u), 0.466 - 0.03 * u, 0.21, f, sign * 0.15, 0.127)
            add("dust", sign * (.102 + .276 * u), .426 - .029 * f, .208 + .097 * u, .62 * f, -sign * .12, .085)
            add("dash", sign * (0.125 + 0.23 * u), 0.525, 0.24, f, 0, 0.041)
    elif clip == "Glance":
        u = bell(t, .692, .15)
        add("sun", -.32*s, -.243-.085*u, .14, u, .24*s)
        add("shine", -.39*s, -.16-.04*u, .086, u, -.12*s)
    elif clip == "Tug":
        for k, start in enumerate((.27,.665)):
            u = min(1., max(0., (t-start)/.24))
            f = sin(pi*u)**.67
            hit("twirl", 0, 0, .193+.082*u, .8*f, (1.16+4*u)*s)
            hit("shine", .117*s, -.056-.071*u, .095, f, u*s)
        add("heart", -.256*s, -.412, .152, bell(t,.88,.104), -.21*s)
    elif clip == "Sleep":
        for k in range(2):
            u = ease(0.65 + 0.125 * k, 0.86 + 0.125 * k, t)
            add(
                "sleep",
                s * (0.232 + 0.047 * u + 0.114 * k),
                -0.071 - 0.105 * u - 0.105 * k,
                0.148 + 0.049 * k,
                u,
                -0.21 * s,
            )
    elif clip == "Watch":
        add(
            "watch",
            -0.318 * s,
            -0.33 - 0.061 * bell(t, 0.41, 0.42),
            0.2,
            ease(0.05, 0.24, t) * (1 - ease(0.64, 0.94, t)),
            0.17 * s,
        )
    elif clip in ("Wake", "Tilt"):
        f = sin(pi * t) ** 0.68
        for k in (-1, 1):
            x = k * (0.27 + 0.11 * t) if clip == "Wake" else -s * (0.356 + 0.048 * k)
            add(
                "sun" if k == 1 else "shine",
                x,
                -0.27 - 0.18 * t + 0.094 * k,
                0.164 if k == 1 else 0.119,
                f,
                k * 0.32,
            )
    assert len(data) <= SLOTS, (clip, len(data))
    return b"".join(data).ljust(RECORD.size * SLOTS, b"\0")


def build_effects(clips):
    sheet = tiles()
    tracks = b"".join(
        particles(a.name, i / a.frames, side) for a, side, *_ in clips for i in range(a.frames + 1)
    )
    (ASSETS / "fx.bin").write_bytes(tracks)
    return sheet, tracks
