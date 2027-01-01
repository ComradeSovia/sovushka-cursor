"""Short performances for the snowbound post office. Times are in seconds."""

from math import sin, cos, pi
from actions import Action, keys, bell, ease, pulse

TAU = pi * 2


def arc(time, start, end):
    return max(0.0, 1.0 - ((2 * time - start - end) / (end - start)) ** 2)


def seated(p, seat, wobble, nod, spread, beat):
    """The heels slide forward as the weight transfers from the soles to the coat."""
    p.turn("Hips", -10 * seat, 0, -wobble * 4)
    p.turn("Spine", 7 * seat + 6 * nod, 2 * wobble, 11 * wobble)
    p.turn("Head", -6 * seat + 10 * nod, -8 * seat - 6 * wobble, 9 * wobble + 4 * seat)
    p.move("Hips", 0.012 * wobble, 0, -0.02 * seat)
    for sign in (-1, 1):
        p.leg(
            sign,
            79 * seat + sign * 4 * beat + 17 * spread,
            11 * seat + 21 * spread + sign * 3 * beat,
            -68 * seat + 8 * sign * beat,
            14 * seat + 8 * spread,
        )
        p.wing(
            sign,
            5 * seat + 51 * spread - 9 * sign * wobble,
            -7 * seat + 7 * spread,
            4 * spread,
            -13 * seat - 17 * spread,
            8 * seat,
        )


def dizzy(p, t):
    t *= 3.92
    spin = ease(0.03, 1.04, t)
    wind = pulse(t, 0, 0.31, 1.32)
    fly = arc(t, 0.23, 0.79)
    # A full rotation around the vertical axis, not the camera normal.
    p.turn("Root", 0, -360 * spin, 0)
    p.turn("Hips", 3 * wind, 4 * wind, -5 * wind)
    p.turn("Head", -5 * wind, -21 * pulse(t, 0.10, 0.36, 1.1), -5 * wind)
    p.leg(1, 46 * fly, 81 * fly, 40 * fly, 7 * fly)
    p.leg(-1, -8 * fly, 12 * fly, 17 * fly)
    p.wings(51 * wind, 7 * wind, -5 * wind, -24 * wind, 6 * wind, 21 * sin(spin * TAU) * wind)
    seat = keys(t, (0, 0), (0.91, 0), (1.33, 1), (2.98, 1), (3.17, 0.93), (3.61, 0), (3.92, 0))
    sway = keys(t, (0, 0), (0.73, 0), (1, -0.93), (1.37, 1), (1.77, -0.84), (2.16, 0.55),
                (2.54, -0.34), (2.96, 0.20), (3.38, -0.05), (3.92, 0))
    nod = 1.2 * bell(t, 1.32, 0.15) - 0.6 * bell(t, 1.60, 0.28) + bell(t, 3.17, 0.19)
    spread = 0.77 * bell(t, 1.15, 0.44) + bell(t, 3.43, 0.39)
    seated(p, seat, sway, nod, spread, seat * sin(t * TAU * 1.57))
    p.lift = 0.072 * fly + 0.036 * arc(t, 1.33, 1.61) + 0.082 * arc(t, 3.33, 3.73)
    p.accessories(22 * wind + 15 * sway, 20 * wind + 5 * seat, 12 * nod + 9 * spread)
    p.gaze(-0.005 * sin(t * 9), 0.0040 * seat)
    if 0.15 < t < 0.89 or 1.65 < t < 2.2:
        p.expression("Gasp")
    elif 1.02 < t < 1.60 or 2.2 <= t < 2.61:
        p.expression("Brace")
    elif 2.61 <= t < 2.79 or 3.17 < t < 3.34:
        p.expression("Lids")
    elif 2.79 <= t < 3.17:
        p.expression("Mouth")
    elif 3.44 < t < 3.74:
        p.expression("Wink.R")


def nuzzle(p, t):
    t *= 2.48
    happy = pulse(t, 0, 0.24, 2.33)
    head = keys(t, (0, 0), (0.32, 0.93), (0.83, -0.94), (1.31, 0.87), (1.63, -0.25), (2.15, 0.37), (2.48, 0))
    dip = 0.71 * bell(t, 0.35, 0.31) + 0.65 * bell(t, 0.93, 0.33) + bell(t, 1.5, 0.21) + 0.59 * bell(t, 2.07, 0.17)
    jump = arc(t, 1.61, 2.05)
    tuck = pulse(t, 0.04, 0.46, 1.61)
    flap = pulse(t, 1.52, 1.79, 2.33)
    p.turn("Head", -11 * happy + 6 * dip, -8 * happy - 8 * head, -17 * head)
    p.turn("Spine", 3 * dip - 3 * jump, 0, 5 * head)
    p.move("Hips", 0.019 * head)
    for s in (-1, 1):
        p.leg(s, 22 * dip + (21 - 13 * s) * jump, 43 * dip + (50 - 14 * s) * jump, 20 * jump, 5 * happy)
        p.wing(s, 54 * tuck + 51 * flap, 65 * tuck + 4 * flap, 22 * tuck + 8 * flap,
               55 * tuck - 17 * flap, -23 * tuck, )
    p.lift = jump * 0.135
    p.accessories(10 * head, 12 * jump, 5 * happy + 6 * sin(t * 22) * happy)
    if 0.11 < t < 1.34 or 1.63 < t < 2.09:
        p.expression("Smile")
    elif 1.34 <= t <= 1.63:
        p.expression("Sleep")
    elif 2.12 < t < 2.34:
        p.expression("Wink.L")


def comfort(p, t):
    t *= 2.56
    seat = 1 - ease(1.69, 2.21, t)
    head = sin(t * 5.5) * seat
    hug = pulse(t, 0.05, 0.50, 1.81)
    flap = bell(t, 2, 0.39)
    seated(p, seat, 0.44 * head, -0.52 * hug + 0.87 * bell(t, 1.7, 0.25), flap, head * 1.15)
    p.turn("Head", -3 * hug, -7 * hug, 8 * head)
    p.wings(46 * hug, 71 * hug, 29 * hug, 65 * hug, -27 * hug)
    p.lift = 0.085 * arc(t, 1.94, 2.37)
    p.accessories(6 * head, 6 * flap, 7 * sin(21 * t) * hug)
    if 0.09 < t < 0.32:
        p.expression("Gasp")
    elif 0.32 <= t < 1.63 or 2 < t < 2.32:
        p.expression("Smile")
    elif 1.63 <= t < 1.85:
        p.expression("Sleep")


def courier(p, hold, beat=0.0):
    p.turn("Head", -5 * hold + 2.8 * beat, -2 * hold, -3 * hold)
    p.turn("Spine", 5 * hold + 2 * beat, 0, 2 * hold)
    p.wings(-16 * hold, -22 * hold, -4 * hold, 56 * hold, -23 * hold)
    p.leg(-1, 13 * hold, 25 * hold, 5 * hold)
    p.leg(1, 11 * hold, 24 * hold, 6 * hold)
    p.accessories(1.6 * hold + 2 * beat, 6 * hold + 3 * beat, 4 * beat)
    p.gaze(0.003 * hold, -0.001)


def collect(p, t):
    bend = pulse(t, 0.03, 0.45, 0.94)
    hold = ease(0.11, 0.90, t)
    courier(p, hold)
    p.turn("Head", 11 * bend, 0, 4 * bend)
    p.turn("Spine", 14 * bend)
    p.wings(21 * bend, -8 * bend, -5 * bend, 14 * bend, -8 * bend)
    for sign in (-1, 1):
        p.leg(sign, 30 * bend, 57 * bend, 0, 5 * bend)
    p.accessories(3 * bend, 2 * bend, -6 * bend)
    if 0.43 < t < 0.57:
        p.expression("Lids")
    elif 0.74 < t < 0.88:
        p.expression("Smile")


def dash(p, t):
    joy = sin(pi * t)**2
    beat = sin(4 * pi * t) * joy
    courier(p, 1, beat)
    p.turn("Hips", 16 * joy, 0, 2 * beat)
    p.turn("Head", -18 * joy, 3 * joy, 2 * joy)
    for sign in (-1, 1):
        p.leg(sign, (-17 + 20 * sign * cos(t * 4 * pi)) * joy, 24 * joy, 15 * joy, 6 * joy)
    p.lift = 0.073 * joy
    p.accessories(5 * beat, 12 * joy, 3 * joy)
    if 0.30 < t < 0.44:
        p.expression("Wink.R")


def deliver(p, t):
    brace = bell(t, 0.16, 0.16)
    throw = pulse(t, 0.14, 0.36, 0.76)
    open_up = pulse(t, 0.27, 0.50, 0.93)
    courier(p, 1 - ease(0.12, 0.41, t))
    p.turn("Spine", 5 * brace - 9 * throw)
    p.turn("Head", -13 * throw, -7 * open_up, 5 * open_up)
    for sign in (-1, 1):
        p.leg(sign, 22 * brace - (12 - 16 * sign) * throw, 41 * brace + 22 * throw, 11 * throw, 6 * throw)
        p.wing(sign, 42 * throw + 19 * open_up, 0, 5 * throw, 18 * throw - 20 * open_up, -9 * throw)
    p.lift = arc(t, 0.18, 0.52) * 0.114
    p.gaze(0.004 * throw, 0.003 * throw)
    p.accessories(-7 * open_up, 13 * throw, 9 * bell(t, 0.63, 0.2))
    if 0.07 < t < 0.17:
        p.expression("Lids")
    elif 0.25 < t < 0.41:
        p.expression("Gasp")
    elif 0.63 < t < 0.86:
        p.expression("Smile")


CLIPS = [
    Action("Dizzy", 98, False, dizzy),
    Action("Nuzzle", 62, False, nuzzle),
    Action("Comfort", 64, False, comfort),
    Action("Collect", 26, False, collect),
    Action("Dash", 38, False, dash),
    Action("Deliver", 44, False, deliver),
]
