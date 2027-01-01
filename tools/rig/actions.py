"""Authored actions sampled at 25 Hz for GLB, Metal, WebGL and fallback atlases.

Coordinates are world metres and degrees. The right wing is on screen left.
Only the performance is bilateral. Neither the mesh nor the UVs are reflected.
"""

from math import sin, cos, pi
from collections import namedtuple
import numpy as np
from skeleton import INDEX, REST, EXPRESSIONS, LASHES, quat_xyz, deform

FPS = 25
Action = namedtuple("Action", "name frames loop function")
ACTIONS = []


def action(name, frames, loop=False):
    def register(f):
        ACTIONS.append(Action(name, frames, loop, f))
        return f

    return register


def ease(a, b, t):
    v = max(0.0, min(1.0, (t - a) / (b - a)))
    return v * v * (3.0 - 2.0 * v)


def keys(t, *knots):
    for (a, x), (b, y) in zip(knots, knots[1:]):
        if t <= b:
            return x + (y - x) * ease(a, b, t)
    return knots[-1][1]


def pulse(t, a, peak, end):
    return ease(a, peak, t) * (1 - ease(peak, end, t))


def bell(t, at, width):
    return max(0.0, 1.0 - ((t - at) / width) ** 2) ** 2


class Pose:
    def __init__(self, side):
        self.rot = np.zeros_like(REST)
        self.pos = np.zeros_like(REST)
        self.lift = 0.0
        self.side = side
        self.grounded = True
        self.face = 0
        self.gaze(0.0, -0.0012)
        self.turn("Head", 1.8, -side * 11, -side * 3.6)
        self.turn("Spine", -1.6, 0, -side * 1.0)
        self.turn("Wing.L", 0, -2, 2)
        self.turn("Wing.R", 0, 2, -2)

    def turn(self, bone, x=0.0, y=0.0, z=0.0):
        self.rot[INDEX[bone]] += (x, y, z)

    def move(self, bone, x=0.0, y=0.0, z=0.0):
        self.pos[INDEX[bone]] += (x, y, z)

    def gaze(self, x, y):
        for suffix in (".L", ".R"):
            self.pos[INDEX["Gaze" + suffix]] = (x, y, -x * (0.18 if suffix == ".L" else -0.07))

    def expression(self, kind):
        self.face = {
            "Lids": 1,
            "Wink.R": 2,
            "Mouth": 4,
            "Sleep": 5,
            "Yawn": 17,
            "Wink.L": 8,
            "Smile": 10,
            "Gasp": 16,
            "Squeeze": 32,
            "Brace": 36,
        }[kind]
        if self.face & (1 | 2 | 8 | 32):
            self.gaze(0.0, 0.0)
        for name, bits, shift in LASHES:
            if self.face & bits:
                self.move(name, *shift)
        for bit, (name, depth) in enumerate(EXPRESSIONS):
            if self.face & (1 << bit):
                self.move(name, z=depth)

    def wings(self, rise, bend=0, fan=0, sweep=0, roll=0, offset=0):
        for s in (-1, 1):
            self.wing(s, rise + offset * s, bend, fan, sweep, roll)

    def wing(self, s, rise, bend=0, fan=0, sweep=0, roll=0):
        suffix = ".R" if s < 0 else ".L"
        self.turn("Wing" + suffix, roll, -s * sweep, rise * s)
        self.turn("Elbow" + suffix, roll * 0.22, -s * sweep * 0.33, bend * s)
        self.turn("Primaries" + suffix, 0, 0, fan * s)

    def leg(self, s, thigh=0, knee=0, boot=0, abduct=0):
        suffix = ".R" if s < 0 else ".L"
        self.turn("Thigh" + suffix, -thigh, s * abduct * 0.25, s * abduct)
        self.turn("Knee" + suffix, knee * 0.5)
        self.turn("Shin" + suffix, knee)
        self.turn("Boot" + suffix, thigh - knee + boot)

    def accessories(self, swing, wind=0, flick=0):
        self.turn("Ribbon", wind * 0.28, swing * 0.39, -swing * 0.45)
        self.turn("Kerchief", wind * 0.66, 0, -swing * 0.4)
        self.turn("Satchel", -wind * 0.2, swing * 0.24, swing * 0.29)
        for k, s in [(".L", 1), (".R", -1)]:
            self.turn("Scarf" + k, -wind * 0.65, 0, swing * 0.73 + s * wind * 0.34)
            self.turn("Tuft" + k, flick * 0.25, 0, s * flick)

    def finish(self):
        quat = quat_xyz(self.rot)
        m = deform(quat, self.pos)
        # Pin the supporting boot to the rest plane, then add only authored flight.
        sole = []
        for s, key in [(-1, "Boot.R"), (1, "Boot.L")]:
            for dx, z in [(-0.022, 0.052), (0.022, 0.052), (-0.018, 0.123), (0.018, 0.123)]:
                shoe = np.array([0.003 + 0.046 * s + dx, -0.50, z, 1.0])
                sole.append((m[INDEX[key]] @ shoe)[1])
        ground = -0.5 - min(sole) if self.grounded else 0.0
        self.move("Root", y=self.lift + ground)
        return quat, self.pos, [self.lift, float(self.face), 0.0, 0.0]


@action("Rest", 48, True)
def rest(p, t):
    breath = 0.5 - 0.5 * cos(t * 2 * pi)
    p.turn("Head", -1.2 * breath, 0, p.side * breath * 0.65)
    p.move("Spine", y=0.004 * breath)
    p.wings(1.7 * breath, -0.4 * breath)
    p.accessories(0.9 * breath, 1.5 * breath, -0.55 * breath)


@action("Watch", 38)
def watch(p, t):
    lean = pulse(t, 0.05, 0.38, 0.99)
    p.turn("Head", 5.5 * lean, 4.0 * p.side * lean, -p.side * 9 * lean)
    p.turn("Spine", 2 * lean)
    p.gaze(0.0038 * p.side * lean, -0.0012 - 0.0031 * lean)
    p.wings(3 * lean, -2 * lean, offset=-p.side * 4 * lean)
    p.accessories(-3 * lean, 1.2 * lean, 3.8 * bell(t, 0.33, 0.13))
    if 0.071 <= t <= 0.144:
        p.expression("Lids")


@action("Hop", 24, True)
def hop(p, t):
    # Two hops per loop. An early compression, ballistic rise, then heel contact.
    cycle = (2 * t) % 1
    stance = -1 if t < 0.5 else 1
    jump = max(0.0, 1 - ((cycle - 0.52) / 0.36) ** 2)
    squash = bell(cycle, 0.105, 0.105) + bell(cycle, 0.917, 0.083)
    p.lift = 0.109 * jump
    p.grounded = False
    p.lift -= 0.015 * squash
    p.turn("Hips", 2 * jump, 0, stance * 4 * jump)
    p.turn("Spine", 6 * jump + 8 * squash, 0, -stance * 4 * jump)
    p.turn("Head", -5 * jump - 3 * squash, p.side * 10, -stance * 4 * jump)
    for s in (-1, 1):
        up = 1 if stance == s else 0
        p.leg(
            s,
            16 * squash + (30 * up - 8) * jump,
            30 * squash + (15 + 33 * up) * jump,
            9 * squash + (15 + 19 * up) * jump,
            4 * jump,
        )
    flap = sin((cycle - 0.04) * 2 * pi)
    p.wings(
        19 + 16 * flap,
        -5 + 6 * cos(cycle * 2 * pi),
        -8 * jump,
        -6 * jump,
        -8 * jump,
        stance * 6 * jump,
    )
    p.accessories(4 * flap, 10 * jump + 4 * flap, 4 * flap)
    p.gaze(0.0, 0.001)


@action("Glide", 26, True)
def glide(p, t):
    phase = t * 2 * pi
    beat = sin(phase)
    p.grounded = False
    p.lift = 0.095 + 0.017 * sin(phase - 0.9)
    p.turn("Hips", 33, 0, 2 * cos(phase))
    p.turn("Spine", 14 + 2 * beat)
    p.turn("Head", -50 - 2 * beat, p.side * 11, -3.0 * cos(phase))
    p.wings(
        58 + 13 * beat,
        -3 + 11 * sin(phase - 0.75),
        -1 + 9 * sin(phase - 1.4),
        -12 + 3 * beat,
        0,
        2 * cos(phase),
    )
    p.leg(-1, -5, 26, 24, 7)
    p.leg(1, 7, 31, 20, 6)
    p.accessories(7 * cos(phase), 18 + 6 * beat, 3 * beat)
    p.gaze(0.0, 0.0025)


@action("Land", 9)
def land(p, t):
    fold = 1 - ease(0.04, 1, t)
    compress = bell(t, 0.34, 0.33)
    settle = bell(t, 0.73, 0.24)
    p.turn("Hips", 3 * fold)
    p.turn("Spine", 12 * compress - 3 * settle)
    p.turn("Head", -6 * compress + 3 * settle)
    for s in (-1, 1):
        p.leg(s, 26 * compress, 46 * compress, 3 * compress)
    p.wings(32 * fold - 6 * compress, -6 * fold, 10 * compress, -4 * fold)
    p.accessories(-4 * compress, 9 * compress - 4 * settle, 6 * compress - 3 * settle)
    if 0.21 < t < 0.42:
        p.expression("Lids")


@action("Tap", 9)
def tap(p, t):
    s = p.side
    press = keys(t, (0, 0.38), (0.20, 1), (0.34, 1), (0.68, -0.10), (1, 0))
    k = max(press, 0.0)
    follow = bell(t, 0.54, 0.31)
    p.turn("Hips", 0, -s * 6 * k, -s * 4 * press)
    p.turn("Spine", 10 * k, -s * 7 * k, -s * 22 * press)
    p.turn("Head", 3 * k, s * 5 * k, -s * 4 * press + s * 5 * follow)
    p.wing(s, 14 * press, 4 * press, -2 * k, 22 * k, -9 * k)
    p.wing(-s, 58 * press, 6 * press, 7 * k, -3 * k, 0)
    p.leg(s, 9 * k, 82 * k, 48 * k, 6 * k)
    p.leg(-s, 27 * k, 49 * k, 0.0, 0.0)
    p.move("Hips", s * 0.015 * k, 0, 0)
    p.accessories(-s * (16 * k - 7 * follow), 16 * k - 3 * follow, 6 * follow)
    p.gaze(s * 0.005 * k, -0.004 * k)
    if 0.36 < t < 0.63:
        p.expression("Wink.L" if s > 0 else "Wink.R")
    elif 0.63 <= t <= 0.75:
        p.expression("Smile")


@action("Tilt", 22)
def tilt(p, t):
    k = keys(t, (0, 0), (0.21, 1.07), (0.39, 0.94), (0.65, 1.0), (1, 0))
    s = p.side
    p.turn("Head", 6 * k, 9 * s * k, -s * 21 * k)
    p.turn("Neck", 1.0 * k, 1.5 * s * k, -s * 2 * k)
    p.turn("Spine", 1 * k, 0, s * 2 * k)
    p.wing(s, 10 * k, -6 * k, 0, 7 * k)
    p.wing(-s, 3 * k)
    p.gaze(s * 0.0048 * k, -0.0041 * k - 0.0012)
    p.accessories(2 * s * k, 2 * k, 4 * bell(t, 0.3, 0.2))


@action("Hold", 25, True)
def hold(p, t):
    wave = sin(t * 2 * pi)
    s = p.side
    p.turn("Hips", 1)
    p.turn("Spine", 11 + 1.35 * wave, 0, -s * 8)
    p.turn("Head", -1 + 1.2 * wave, 4 * s, -s * 2.0)
    p.wing(s, -1, -30, -24, 67 + 3 * wave, -22)
    p.wing(-s, -1, -33, -20, 66 + 3 * wave, -24)
    for leg in [-1, 1]:
        p.leg(leg, 20 + wave, 43 + wave * 2, 2, 4)
    p.accessories(wave * 3, 6 + wave * 2, 1.2 * wave)
    p.gaze(s * 0.0027, -0.0043)
    if 0.48 < t < 0.65:
        p.expression("Mouth")
    elif 0.70 < t < 0.85:
        p.expression("Smile")


@action("Flutter", 11)
def flutter(p, t):
    beat = sin(t * 2 * pi)
    u = sin(t * pi)
    p.wings(32.0 * u + 16 * beat, -8.0 * u - 8 * beat, -7.0 * u, 5.0 * u, -4 * u, 3.0 * u)
    p.turn("Spine", -3 * beat)
    p.turn("Head", -2 * u, 0, 5 * beat)
    p.lift = 0.018 * u
    p.accessories(6 * beat, 9 * u, 4 * beat)
    if 0.13 < t < 0.32:
        p.expression("Gasp")
    elif 0.43 < t < 0.74:
        p.expression("Smile")


def nest(p, down, tuck, nod, stretch, brace, lag):
    """Load the knees, support the cheek on a sleeve, then settle the scarf."""
    s = p.side
    p.grounded = False
    angle = -s * (64 * down + 1.2 * nod * down)
    a = angle * pi / 180
    p.turn("Root", -2 * down, -s * 16 * down, angle)
    # Transfer weight to the low boot before the hip rolls onto the sleeve.
    pivot = .473 - .083 * brace
    p.move("Root", pivot * sin(a) + s * .021 * brace, .473 * (1 - cos(a)), -.016 * brace)
    p.turn("Hips", 3 * tuck + 5.5 * brace, -s * 4 * brace, -s * (6 * down - 3 * brace))
    p.turn("Spine", 7 * tuck + 6 * brace, 2 * s * tuck, -s * (4 * down + 4 * brace))
    p.turn("Head", 7 * nod + 5 * tuck - 8 * stretch - 4 * brace, s * (9 * down + 4 * brace),
           s * (5 * down + 8 * brace + 2.5 * lag))
    for k in (-1, 1):
        lead = k * s
        p.leg(k, (78 - lead * 10) * tuck + (17 + lead * 4) * brace,
              (115 - lead * 7) * tuck + 17 * brace, 6 * tuck + (3 - lead * 4) * brace, 6 * tuck)
    # The satchel and asymmetric sleeves put the two support edges at
    # different heights. Plant the downhill primaries, then fold up to cup
    # the cheek as weight passes to the hood.
    cradle = keys(down, (0., 0.), (.12, 4.), (.362, 24.5),
                  (.58, 14.8 if s < 0 else 8.6), (.79, 15.6 if s < 0 else 6.5),
                  (1., 12.25 if s < 0 else 4.1))
    p.wing(s, -15 * tuck + 23 * stretch - 7 * brace + cradle, -19 * tuck - 8 * brace, -4 * down,
           40 * tuck - 21 * brace, -18 * down - 12 * brace)
    p.wing(-s, -14 * tuck + 37 * stretch + 12 * brace, -24 * tuck - 7 * brace, -5 * tuck,
           47 * tuck + 6 * brace, -25 * tuck + 11 * brace)
    p.turn("Satchel", -6 * tuck + 8 * lag, 3 * s * down, 4 * down + 7 * brace)
    p.accessories(s * (4 * nod + 9 * lag), 4 * tuck + 9 * stretch + 7 * lag,
                  -6 * tuck + 8 * stretch + 9 * lag)


@action("Sleep", 56)
def sleep(p, t):
    nod = .59 * bell(t, .14, .13) + .64 * bell(t, .385, .14) + .44 * bell(t, .884, .11)
    tuck = ease(.245, .704, t)
    down = ease(.35, .89, t)
    brace = pulse(t, .26, .51, .85)
    lag = bell(t, .592, .24) - .38 * bell(t, .84, .15)
    nest(p, down, tuck, nod, bell(t, .255, .20), brace, lag)
    if t >= .47:
        p.expression("Sleep")
    elif t > .30:
        p.expression("Yawn")
    elif t > .18:
        p.expression("Gasp")
    elif t > .07:
        p.expression("Lids")


@action("Wake", 22)
def wake(p, t):
    down = 1 - ease(.095, .765, t)
    tuck = 1 - ease(.295, .866, t)
    brace = pulse(t, .15, .55, .817)
    stretch = bell(t, .732, .263)
    lag = -bell(t, .472, .31) + .52 * bell(t, .785, .208)
    nest(p, down, tuck, -bell(t, .195, .191) + .42 * bell(t, .825, .17), stretch, brace, lag)
    # Rise off the planted sleeve. The feet stay in contact even at full extension.
    if t < .08:
        p.expression("Sleep")
    elif t < .18:
        p.expression("Lids")
    elif t < .49:
        p.expression("Gasp")
    elif t < .745:
        p.expression("Smile")


def footfall(p, t, sprint):
    """Solve a complete heel-to-toe stance on each half-cycle.

    The contact point advances around the curved sole. The ankle retreats by
    the exact world distance travelled, corrected by the sole's roll arc.
    The second half of a leg's cycle swings it forward while its mate plants.
    """
    from math import atan2, acos, degrees, hypot
    stride = 0.648 if sprint else 0.376
    phase = 2*pi*t
    beat = sin(phase)
    weight = sin(phase)**2
    hip = (0.244 + 0.024*weight) if sprint else (0.257 + 0.016*weight)
    p.move("Hips", 0.007*beat, hip/0.933-0.305, 0)
    p.turn("Spine", (15 if sprint else 5) - 2*weight, -8*beat, 2.4*beat)
    p.turn("Head", (-22 if sprint else -12) + 2.8*weight, p.side*10+3.5*beat, -2*beat)
    p.grounded = False
    reach = 0.116 if sprint else 0.077
    heel = -0.29 if sprint else -0.10
    push = 0.72 if sprint else 0.30
    arc = 0.119 if sprint else 0.111
    trailing = reach - stride/2 + arc*(push-heel)
    l, m = 0.933*hypot(0.084, 0.004), 0.933*hypot(0.109, 0.012)
    for sign in (-1, 1):
        u=(t+(0.5 if sign<0 else 0))%1.0
        if u <= 0.50:
            pitch = heel*(1-ease(0,0.12,u)) + push*ease(0.29,0.50,u)
            z = reach - stride*u + arc*(pitch-heel)
            lift = 0.0
        else:
            f = 2*u-1
            pitch = keys(f,(0,push),(.23,1.08 if sprint else .53),(.83,heel),(1,heel))
            z = trailing+(reach-trailing)*ease(.065,.935,f)-.016*sin(2*pi*f)
            lift = (.067 if sprint else .037)*sin(pi*f)**1.55
        # The lower hull of the boot is refined against all skinned vertices
        # when the clips and their subframe contact intervals are exported.
        sole = .1045*cos(pitch)+(.083 if pitch>0 else -.035)*sin(pitch)
        y = hip-sole-lift
        fwd = z-0.014*0.933
        r = min(l+m-.0004, max(abs(l-m)+.0001, hypot(y,fwd)))
        front = atan2(fwd,y)+acos(np.clip((l*l+r*r-m*m)/(2*r*l),-1,1))
        bend = acos(np.clip((r*r-l*l-m*m)/(2*l*m),-1,1))
        thigh = degrees(front+atan2(.004,.084))
        knee = degrees(bend+atan2(.004,.084)-atan2(.012,.109))
        p.leg(sign,thigh,knee,degrees(pitch),3)
        swing = cos(phase-.54)*sign
        p.wing(sign, (21 if sprint else 7)-5*swing, -9 if sprint else -1, -6,
               (-19 if sprint else -5)-(32 if sprint else 21)*swing, 3*weight)
    p.accessories(-10*beat, (16 if sprint else 7)+5*weight, 5*weight)
    p.gaze(0., .002)


@action("Run", 24, True)
def run(p, t):
    footfall(p,t,True)


def tumble(p, amount, spin, tuck, push=0):
    """Tilt the whole rig onto a shoulder, then roll around its long axis."""
    s = p.side
    phase = spin * 2 * pi * s
    p.grounded = False
    angle = -s * (71.5 * amount + 4.2 * sin(phase * 2) * amount)
    rad = angle * pi / 180
    p.turn("Root", 0, spin * 360 * s, angle)
    # Centre the long axis in the small window. Ground height is solved from
    # the complete deformed mesh in export.py, including the hood and tufts.
    p.move("Root", 0.465 * sin(rad), 0.465 * (1 - cos(rad)), 0.0)
    p.turn("Hips", 3 * tuck, 0, -s * 4 * amount)
    p.turn("Spine", 8 * tuck + 5 * push, 0, s * 4 * amount)
    p.turn("Head", -8 * tuck, s * 10 * amount, s * (4 * amount + 2.8 * sin(phase)))
    for k in (-1, 1):
        p.leg(k, (68 + k * s * 11) * tuck, (95 - k * s * 7) * tuck, 13 * tuck, 5 * tuck)
        p.wing(
            k, -15 * tuck + (31 + 17 * s * k) * push, -21 * tuck, -7 * tuck, 48 * tuck, -15 * tuck
        )
    p.accessories(9 * s * amount + 9 * sin(phase), 7 * tuck, 4 * tuck + 5 * cos(phase) * amount)
    if amount > 0.81:
        if spin < 0.08 or spin > 0.92:
            p.expression("Smile")
        elif spin < 0.24 or spin > 0.78:
            return
        elif spin < 0.33:
            p.expression("Smile")
        else:
            p.expression("Squeeze")


@action("Roll", 16, True)
def roll(p, t):
    tumble(p, 1, t, 1)


@action("Stumble", 30)
def stumble(p, t):
    """Lose balance toward the swipe, counterstep twice, and recover."""
    s = p.side
    panic = pulse(t, 0, 0.12, 0.87)
    sway = s * keys(
        t, (0, 0), (0.14, 1), (0.34, -0.88), (0.53, 0.58), (0.71, -0.25), (0.86, 0.09), (1, 0)
    )
    lag = s * keys(
        t, (0, 0), (0.19, 1), (0.4, -0.78), (0.58, 0.47), (0.75, -0.21), (0.92, 0.08), (1, 0)
    )
    p.move("Hips", 0.049 * sway, 0, 0)
    p.turn("Hips", 3 * panic, 3 * lag, -12 * sway)
    p.turn("Spine", 4 * panic, 0, -13 * sway)
    p.turn("Head", -8 * panic, s * 11 * panic, 10 * sway - 5 * lag)
    p.gaze(-0.0043 * lag, 0.003 * panic)
    for sign in (-1, 1):
        lift = max(0.0, -sway * sign)
        p.leg(
            sign, 16 * panic + 32 * lift, 30 * panic + 36 * lift, 12 * lift, 9 * panic + 15 * lift
        )
        p.wing(
            sign,
            53 * panic - sign * 31 * lag,
            -6 * panic + sign * 10 * sway,
            7 * panic,
            3 * lag,
            -8 * panic,
        )
    p.accessories(25 * lag, 6 * panic, 10 * abs(lag))
    if 0.04 < t <= 0.33 or 0.46 < t < 0.62:
        p.expression("Gasp")
    elif 0.33 < t <= 0.46:
        p.expression("Brace")
    elif 0.68 < t <= 0.77:
        p.expression("Lids")
    elif 0.77 < t < 0.9:
        p.expression("Mouth")


@action("Kick", 12)
def kick(p, t):
    """Plant one sole. Raise the other knee, extend, recoil, and set it down."""
    s = p.side
    chamber = pulse(t, 0, 0.155, 0.31)
    drive = keys(t, (0, 0), (0.115, 0.10), (0.255, 1), (0.37, 1), (0.665, 0.05), (0.91, 0))
    rebound = pulse(t, 0.37, 0.55, 0.91)
    spread = pulse(t, 0, 0.30, 0.98)
    balance = 0.24 * chamber + drive + 0.55 * rebound
    p.move("Hips", -s * 0.012 * balance, 0, 0.006 * drive)
    p.turn("Hips", -3 * drive, -9 * s * drive, s * 3 * balance)
    p.turn("Spine", 10 * chamber - 9 * drive + 4 * rebound, 5 * s * drive, s * 7 * balance)
    p.turn("Head", 18 * drive + 4 * rebound, 5 * s * drive, -s * 5 * spread)
    p.leg(
        s,
        54 * chamber + 55 * drive + 37 * rebound,
        84 * chamber + 12 * drive + 64 * rebound,
        13 * chamber - 28 * drive + 8 * rebound,
        10 * balance,
    )
    p.leg(
        -s,
        18 * chamber + 10 * drive + 15 * rebound,
        32 * chamber + 15 * drive + 28 * rebound,
        3 * balance,
        3 * spread,
    )
    p.wing(-s, 47 * spread, 8 * drive, 2 * spread, -13 * balance, -6 * balance)
    p.wing(s, 26 * spread, -4 * spread, 2 * drive, -34 * balance, 8 * spread)
    p.accessories(-s * (15 * drive - 9 * rebound), 13 * spread, 9 * chamber + 8 * rebound)
    p.gaze(s * 0.004, -0.004)
    if 0.395 < t < 0.58:
        p.expression("Wink.L" if s > 0 else "Wink.R")
    elif 0.58 <= t < 0.74:
        p.expression("Smile")


@action("Curl", 7)
def curl(p, t):
    tumble(p, ease(0.06, 1, t), 0.0, ease(0, 0.75, t), bell(t, 0.34, 0.33))


@action("Rise", 10)
def rise(p, t):
    a = 1 - ease(0, 0.83, t)
    tumble(p, a, 0.0, 1 - ease(0.17, 1, t), bell(t, 0.41, 0.40))
    p.turn("Head", -6 * bell(t, 0.75, 0.22))
    if 0.45 < t < 0.68:
        p.expression("Gasp")


@action("Shuffle", 36)
def shuffle(p, t):
    """Rock onto the supporting foot, tap a toe twice, and settle."""
    s = p.side
    weight = pulse(t, 0, 0.30, 1)
    step = bell(t, 0.34, 0.19) + 0.67 * bell(t, 0.68, 0.155)
    p.move("Hips", -0.026 * s * weight)
    p.turn("Spine", 1.8 * weight, 0, 3.4 * s * weight)
    p.turn("Head", 5 * step, 0, -6 * s * weight)
    p.leg(s, 29 * step, 45 * step, 16 * step, 7 * step)
    p.leg(-s, 4 * step, 8 * step)
    p.wings(4 * weight + 3 * step, 0, 0, 0, 0, -6 * s * step)
    p.accessories(s * 5 * weight, 3 * step, 6 * step)
    if 0.43 < t < 0.51:
        p.expression("Lids")


@action("Preen", 44)
def preen(p, t):
    """Brush the cheek with a feathery cuff. Blink on the second stroke."""
    s = p.side
    lift = keys(t, (0, 0), (0.30, 1), (0.67, 1), (0.99, 0))
    pat = bell(t, 0.36, 0.12) + 0.9 * bell(t, 0.62, 0.13)
    p.turn("Hips", 0, 0, -1.6 * s * lift)
    p.turn("Spine", 3 * lift, 0, s * 1.6 * lift)
    p.turn("Head", 1 * lift, 6 * s * lift, -s * (10 * lift + 4 * pat))
    p.wing(s, 61 * lift, 64 * lift + 5 * pat, 34 * lift, 49 * lift, -21 * lift)
    p.wing(-s, 6 * lift, -5 * lift, 2 * pat)
    p.accessories(s * 3 * lift, 4 * lift, 4 * pat)
    if 0.32 < t < 0.44:
        p.expression("Wink.L" if s > 0 else "Wink.R")
    elif 0.54 < t < 0.70:
        p.expression("Smile")


@action("Peek", 34)
def peek(p, t):
    """Crouch and peer at the destination, ears quivering."""
    s = p.side
    k = keys(t, (0, 0), (0.26, 1), (0.44, 0.84), (0.62, 1), (0.99, 0))
    flick = bell(t, 0.41, 0.13) + 0.75 * bell(t, 0.68, 0.10)
    p.turn("Hips", 2 * k, 0, -2 * s * k)
    p.turn("Spine", 12 * k, 0, -6 * s * k)
    p.turn("Head", -4 * k, 6 * s * k, s * 9 * k)
    p.leg(1, 21 * k, 42 * k)
    p.leg(-1, 21 * k, 42 * k)
    p.wings(10 * k, -4 * k, -3 * k, -14 * k, 0, -s * 4 * k)
    p.gaze(s * 0.003, -0.005)
    p.accessories(-4 * s * k, 4 * k, 8 * flick)
    if 0.39 < t < 0.60:
        p.expression("Gasp")
    if 0.71 < t < 0.78:
        p.expression("Lids")


@action("Stretch", 45)
def stretch(p, t):
    """Lift and relax both wings lazily before sleep."""
    s = p.side
    k = keys(t, (0, 0), (0.25, 0.55), (0.41, 0.98), (0.56, 1), (0.9, -0.05), (1, 0))
    wobble = bell(t, 0.46, 0.13)
    p.turn("Spine", -5 * k, 0, 4 * s * k)
    p.turn("Head", -8 * k, 0, -6 * s * k)
    p.wings(52 * k + 5 * wobble, 8 * k, 7 * k, -5 * k, 0, 7 * s * k)
    p.accessories(-6 * s * k, 6 * k, 5 * wobble)
    if 0.25 < t < 0.62:
        p.expression("Yawn")
    elif 0.62 <= t < 0.79:
        p.expression("Sleep")


@action("Glance", 40)
def glance(p, t):
    """Two pivot steps, then meet the viewer's gaze over the shoulder."""
    s = p.side
    first = bell(t, 0.15, 0.145)
    second = bell(t, 0.36, 0.145)
    glance = keys(t, (0, 0), (0.25, 0.48), (0.52, 1), (0.78, 1), (1, 0))
    tilt = pulse(t, 0.39, 0.67, 1)
    p.turn("Spine", -4 * glance, -s * 4 * glance, s * (4 * first - 3 * second))
    p.turn("Head", -28 * glance, -s * (26 * glance + 8 * first), -s * 10 * tilt)
    p.leg(s, 26 * first, 40 * first, 9 * first, 8 * first)
    p.leg(-s, 24 * second, 40 * second, 11 * second, 8 * second)
    p.wings(8 * glance, 1 * tilt, 2 * tilt, -6 * glance, 0, s * (10 * first - 9 * second))
    p.gaze(-0.002 * s * glance, 0.004 * glance)
    p.accessories(s * (11 * first - 9 * second), 5 * (first + second), 8 * bell(t, 0.57, 0.15))
    if 0.31 < t < 0.39:
        p.expression("Lids")
    elif 0.63 < t < 0.76:
        p.expression("Wink.L" if s > 0 else "Wink.R")


@action("Tug", 42)
def tug(p, t):
    """Reach for the marble, hug it, lose it, and try once more."""
    s = p.side
    grab = keys(t, (0,0), (0.12,0.12), (0.28,1), (0.45,0.82), (0.57,0.24),
                (0.68,1), (0.78,0.84), (0.92,0), (1,0))
    hug = bell(t, 0.415, 0.118) + 0.82 * bell(t, 0.762, 0.08)
    recoil = bell(t, 0.535, 0.105) + 0.8 * bell(t, 0.86, 0.09)
    p.turn("Hips", 5 * grab, 0, -3 * s * grab)
    p.turn("Spine", 18 * grab - 13 * hug - 7 * recoil, -s * 7 * grab, -s * 7 * grab)
    p.turn("Head", 6 * grab - 5 * hug - 12 * recoil, s * 8 * grab, 8 * s * hug)
    # Bend both knees before the feather touches the marble. The wrists
    # keep their true reach even when the toy radius is small at 320 pt.
    crouch = max(ease(.055,.218,t)*(1-ease(.43,.577,t)),
                 ease(.527,.646,t)*(1-ease(.79,.94,t)))
    p.leg(s, 23 * grab + 31*crouch, 43 * grab + 56*crouch, 3 * grab, 8 * grab)
    p.leg(-s, 13 * grab + 36*crouch - 9 * recoil, 20 * grab + 75*crouch + 13 * recoil, 10 * recoil, 9 * grab)
    p.wing(s, -13 * grab, -17 * grab, -8 * grab, 50 * grab, -13 * hug)
    p.wing(-s, 37 * grab + 14 * recoil, -7 * grab, 5 * grab, -17 * grab + 27 * hug, -4 * grab)
    p.accessories(12 * s * (hug - recoil), 9 * grab, 9 * recoil)
    p.gaze(0.003 * s, -0.005 * grab)
    if 0.37 < t < 0.46:
        p.expression("Squeeze")
    elif 0.49 < t < 0.59:
        p.expression("Gasp")
    elif 0.79 < t < 0.906:
        p.expression("Smile")


@action("Walk", 24, True)
def walk(p,t):
    footfall(p,t,False)


@action("Slide", 10)
def slide(p,t):
    """A low skid, one extended leading boot and an opposite balancing wing."""
    s=p.side
    press=keys(t,(0,.24),(.22,.88),(.53,1),(.72,.93),(1,.11))
    brake=bell(t,.76,.21)
    p.turn("Hips", -14*press, -12*s*press, -4*s*press)
    p.turn("Spine", -14*press+15*brake, 16*s*press, -12*s*press)
    p.turn("Head", 18*press-12*brake, 6*s*press, 7*s*press)
    p.leg(s, 73*press, 12*press, -29*press, 11*press)
    p.leg(-s, 71*press, 146*press, -35*press, 12*press)
    p.wing(s, 77*press, -9*press, 4*press, -42*press)
    p.wing(-s, 61*press, 5*press, -11*press, -22*press)
    p.accessories(s*12*press, 27*press, 9*brake)
    p.gaze(0, -.002)
    if .45<t<.7:
        p.expression("Wink.R" if s<0 else "Wink.L")


@action("Blink", 8)
def blink(p,t):
    """Brace on departure, then open both wings at the new foothold."""
    tuck=bell(t,.25,.35)
    spring=bell(t,.66,.34)
    p.turn("Hips", 7*tuck)
    p.turn("Spine", 14*tuck-4*spring)
    p.turn("Head", -6*tuck-11*spring, 4*p.side*spring)
    for s in (-1,1):
        p.leg(s, 30*tuck+19*spring, 64*tuck+39*spring, 4*tuck, 6*spring)
    p.wings(-7*tuck+55*spring,-10*tuck,0,13*tuck-26*spring)
    p.accessories(4*tuck,8*spring-9*tuck,11*spring)
    if .105<t<.455:
        p.expression("Squeeze")
    elif .455<=t<.77:
        p.expression("Gasp")


def sample(action, t, side=-1):
    p = Pose(side)
    action.function(p, min(1.0, max(0.0, t)))
    return p.finish()


def sequence(action, side=-1):
    return [
        np.stack(items)
        for items in zip(
            *(sample(action, i / action.frames, side) for i in range(action.frames + 1))
        )
    ]
