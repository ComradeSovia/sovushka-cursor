"""Author the courier's short performances on the same bilateral 36-bone rig.
Run from the repository root with Blender's Python. No scene or network is needed.
"""

from math import sin, pi
from pathlib import Path
import numpy as np
from actions import Action, bell, ease, keys, pulse, sequence
from skeleton import deform

BLUSH = 128
POUT = 64


def window(t, a, b, c, d):
    return ease(a, b, t) * (1 - ease(c, d, t))


def proud(p, t):
    """Plant both boots, set wings on hips, raise chin and wink."""
    s = p.side
    chin = window(t, .06, .30, .77, 1)
    pop = bell(t, .24, .12)
    dip = bell(t, .10, .10) + .62 * bell(t, .88, .11)
    puff = bell(t, .45, .16) + .8 * bell(t, .69, .14)
    p.turn("Hips", 3 * dip, -6 * s * chin, -4 * s * chin)
    p.turn("Spine", 8 * dip - 7 * chin - 2 * puff, -8 * s * chin, 6 * s * chin)
    p.turn("Head", -19 * chin - 4 * pop, -16 * s * chin, s * (8 * chin - 5 * pop))
    p.move("Spine", y=.006 * puff)
    for k in (-1, 1):
        p.leg(k, 19 * dip, 37 * dip, 0, (6 - k * s * 3) * chin)
        p.wing(k, 43 * chin + 12 * pop + 3 * puff, -79 * chin, -24 * chin, 15 * chin, -5 * chin)
    p.gaze(-.004 * s * chin, .005 * chin)
    p.accessories(9 * s * pop, 8 * chin, 11 * pop + 4 * puff)
    if .095 < t < .21:
        p.expression("Lids")
    elif .22 <= t < .49:
        p.expression("Smile")
    elif .58 < t < .77:
        p.expression("Wink.R" if s < 0 else "Wink.L")
    elif .49 <= t <= .58:
        p.expression("Mouth")
    if .16 < t < .86:
        p.face |= BLUSH


def whew(p, t):
    """Collapse over the cuffs, breathe twice and push the slipping hood back."""
    s = p.side
    fall = window(t, 0, .13, .52, .69)
    breathe = bell(t, .24, .087) + .84 * bell(t, .425, .098)
    push = window(t, .525, .69, .81, .995)
    pat = bell(t, .715, .073) + .7 * bell(t, .84, .061)
    p.turn("Hips", 8 * fall, -6 * s * push, -3 * s * fall)
    p.turn("Spine", 41 * fall - 8 * breathe - 5 * pat, -9 * s * push, 4 * s * push)
    p.turn("Head", -27 * fall - 11 * breathe - 13 * push, -9 * s * push,
           -s * (12 * fall + 18 * push - 11 * pat))
    for k in (-1, 1):
        p.leg(k, 53 * fall - 6 * breathe, 111 * fall - 12 * breathe, 4 * fall, 10 * fall)
        p.wing(k, -6 * fall + 7 * breathe, -10 * fall, 5 * fall, 22 * fall, -48 * fall)
    p.wing(s, 78 * push, 58 * push + 8 * pat, 15 * push, 39 * push, -25 * push)
    p.wing(-s, 11 * push, -5 * push)
    p.gaze(.003 * s, .007 * push)
    p.accessories(-7 * s * fall, 9 * breathe + 8 * pat, -14 * fall + 9 * pat)
    if .045 < t < .19:
        p.expression("Brace")
    elif .19 <= t < .49:
        p.expression("Yawn" if breathe > .35 else "Lids")
    elif .49 <= t < .625:
        p.expression("Gasp")
    elif .65 < t < .85:
        p.expression("Wink.L" if s > 0 else "Wink.R")
    if .095 < t < .72:
        p.face |= BLUSH


def stalk(p, t):
    """Crouch, wiggle, pounce on the ground target and peek up."""
    s = p.side
    crouch = window(t, 0, .17, .37, .49)
    arc = max(0., 1 - ((t - .515) / .102)**2)
    land = window(t, .53, .64, .79, .99)
    paws = window(t, .36, .51, .77, .98)
    wiggle = sin(10 * pi * t) * crouch
    p.lift = .074 * arc
    p.move("Hips", x=.018 * wiggle)
    p.turn("Hips", 5 * crouch + 6 * land, -12 * wiggle, 6 * wiggle)
    p.turn("Spine", 16 * crouch + 22 * paws, 5 * wiggle, -5 * s * land)
    p.turn("Head", -9 * crouch - 18 * paws - 21 * bell(t, .815, .16),
           9 * s * crouch - 15 * s * land, s * (4 * crouch - 9 * land))
    for k in (-1, 1):
        p.leg(k, 41 * crouch + 45 * land - 20 * arc, 84 * crouch + 93 * land + 25 * arc,
              21 * arc, 4 * crouch + 7 * paws)
        p.wing(k, 12 * crouch + 18 * arc - 6 * land, -6 * crouch - 11 * land,
               -5 * paws, -20 * crouch + 47 * paws, -13 * paws)
    p.gaze(.005 * s * crouch, -.005 - .002 * crouch)
    p.accessories(9 * wiggle, 22 * arc, 9 * crouch + 11 * arc - 8 * land)
    if .12 < t < .37:
        p.expression("Mouth")
    elif .415 < t < .575:
        p.expression("Gasp")
    elif .575 <= t < .72:
        p.expression("Squeeze")
    elif .79 < t < .926:
        p.expression("Wink.L" if s < 0 else "Wink.R")
        p.face |= BLUSH


def grumble(p, t):
    """Rub one eye with the sleeve, purse the lips, then forgive the viewer."""
    s = p.side
    rub = window(t, .02, .22, .515, .72)
    pat = bell(t, .254, .082) + .93 * bell(t, .434, .091)
    pout = window(t, .42, .65, .82, 1)
    p.turn("Spine", 4 * rub, -12 * s * pout, -3 * s * rub)
    p.turn("Head", 4 * rub - 6 * pat - 18 * pout, s * (9 * rub - 22 * pout),
           -s * (16 * rub + 6 * pat - 8 * pout))
    p.wing(s, 59 * rub, 63 * rub + 7 * pat, 32 * rub, 53 * rub, -23 * rub)
    p.wing(-s, 6 * rub, -4 * rub)
    p.wings(5 * pout, -7 * pout, 0, 5 * pout)
    p.gaze(-.008 * s * pout, .003 * pout)
    p.accessories(-3 * s * rub, 4 * rub, -9 * rub + 6 * pat - 6 * pout)
    if .04 < t < .48:
        p.expression("Sleep" if pat < .53 else "Brace")
    elif .48 <= t < .60:
        p.expression("Wink.L" if s > 0 else "Wink.R")
    elif .60 <= t < .86:
        p.expression("Mouth")
        p.face |= POUT | BLUSH
    elif .86 <= t < .945:
        p.expression("Smile")


def hello(p, t):
    """Notice the viewer. One ear flicks first. A small bashful wave follows."""
    s = p.side
    up = window(t, .06, .39, .79, 1)
    wave = window(t, .33, .53, .73, .94)
    wag = sin((t - .39) * 9.5 * pi) * wave
    shy = bell(t, .82, .155)
    p.turn("Spine", -4 * up + 8 * shy, -9 * s * up, -4 * s * up)
    p.turn("Head", -26 * up + 5 * shy, -25 * s * up, s * (-9 * up + 16 * shy))
    p.wing(-s, 74 * wave + 7 * wag, 23 * wave + 13 * wag, 19 * wag, 19 * wave, -9 * wave)
    p.wing(s, 7 * up, -3 * up, 4 * shy)
    p.leg(s, 8 * shy, 15 * shy)
    p.leg(-s, 8 * up, 19 * up, 6 * up)
    p.gaze(-.003 * s * up, .006 * window(t, 0, .11, .77, .945))
    p.accessories(4 * s * wag, 3 * up, 9 * bell(t, .115, .10) + 4 * wag)
    if .15 < t < .245:
        p.expression("Lids")
    elif .24 <= t < .44:
        p.expression("Gasp")
    elif .60 < t < .81:
        p.expression("Smile")
    if .45 < t < .9:
        p.face |= BLUSH


def letter(p, t):
    """Fetch a letter from the left satchel. A gust lifts it. Hop, catch, hide."""
    s = p.side
    bend = bell(t, .154, .154) + .7 * bell(t, .85, .139)
    fetch = window(t, .015, .18, .275, .45) + window(t, .68, .75, .83, .974)
    look = window(t, .18, .40, .612, .80)
    home = max(0., 1 - ((t - .756) / .073)**2)
    hop = max(0., 1 - ((t - .527) / .104)**2) + .58 * home
    catch = window(t, .371, .51, .615, .8)
    tuck = bell(t, .386, .10) + bell(t, .665, .128)
    p.lift = .068 * hop
    p.turn("Hips", 3 * bend, -7 * s * fetch, -4 * s * catch + 5 * s * home)
    p.turn("Spine", 12 * bend - 3 * look + 5 * tuck, -9 * s * look, -6 * s * catch)
    p.turn("Head", 5 * bend - 22 * look - 14 * fetch, 8 * bend + s * (19 * look - 17 * fetch),
           -7 * bend + s * (8 * look - 6 * fetch))
    p.wings(-16 * fetch, -22 * fetch, -4 * fetch, 56 * fetch, -23 * fetch)
    p.wing(s, 55 * catch, 15 * catch, 7 * catch, 33 * catch, -20 * catch)
    p.wing(-s, 33 * catch, 8 * catch, -4 * catch, -12 * catch)
    for k in (-1, 1):
        p.leg(k, 21 * bend + 29 * tuck + 5 * hop, 37 * bend + 61 * tuck + (31 + k * s * 21) * hop,
              11 * hop, 5 * catch)
    p.gaze(.005 * bend + .008 * s * look, -.006 * bend + .006 * look)
    p.accessories(-6 * s * look, 16 * hop, 9 * hop - 5 * tuck)
    if .112 < t < .177:
        p.expression("Lids")
    elif .314 < t < .513:
        p.expression("Gasp")
    elif .588 < t < .678:
        p.expression("Brace")
    elif .723 < t < .853:
        p.expression("Smile")
        p.face |= BLUSH


CLIPS = [
    Action("Proud", 46, False, proud),
    Action("Whew", 62, False, whew),
    Action("Stalk", 40, False, stalk),
    Action("Grumble", 43, False, grumble),
    Action("Hello", 48, False, hello),
    Action("Letter", 82, False, letter),
]


def bake():
    # Project actual skin contacts from the runtime model. The six display
    # surfaces under the head are selected with a stepped face bit mask.
    model = np.fromfile("art/runtime/assets/owl.bin", "u1", count=38990 * 32).reshape(-1, 32)
    pos = model[:, :12].copy().view("<f4")
    selected = (pos[:, 1] < -.025) & (model[:, 20] < 30)
    bind = np.column_stack((pos[selected], np.ones(selected.sum())))
    joints = model[selected, 20:24]
    weights = model[selected, 24:28] / 255.
    out = bytearray()
    for side in (-1, 1):
        for act in CLIPS:
            quat, delta, meta = sequence(act, side)
            for m, info in zip(deform(quat, delta), meta):
                y = np.einsum("ijk,ik,ij->i", m[joints, 1], bind, weights)
                m[:, 1, 3] += -.5 - np.min(y) + info[0]
                data = np.rint(m[:30] * 16384.)
                assert np.isfinite(data).all() and np.abs(data).max() < 32768
                out.extend(np.asarray([info[0] * 16384., info[1]], "<i2").tobytes())
                out.extend(np.asarray(data, "<i2").tobytes())
    dest = Path("art/runtime/assets")
    dest.mkdir(exist_ok=True, parents=True)
    (dest / "acting.bin").write_bytes(out)
    print("Baked", len(out), "bytes,", len(CLIPS), "two-sided performances")


if __name__ == "__main__":
    bake()
