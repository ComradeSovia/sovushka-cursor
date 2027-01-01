"""Bake original post-office performances against the approved desktop mesh."""

from base64 import b64encode
from pathlib import Path
import json
from math import sin, pi
import numpy as np
from actions import ease, bell, sequence
from character import Character
from render import Camera, png, composite
from skeleton import deform, snap_expression
from acting import CLIPS

BASE = Path("work/post")
ATLAS = 11
CELL = 234


def lens(name, f):
    pitch = np.arcsin(1 / np.sqrt(3))
    if name == "Dizzy":
        return -0.37 + 0.21 * sin(f * 3 * pi), pitch
    if name == "Nuzzle":
        return -0.46 + 0.13 * sin(4 * pi * f), pitch
    if name == "Comfort":
        return -0.36 + 0.12 * sin(4 * pi * f), pitch
    if name == "Collect":
        return -.47 + .79 * ease(.58, 1, f), pitch
    if name == "Dash":
        return .32 + .51 * (sin(pi * f) ** 2), pitch
    return .32 + .48 * bell(f, .38, .31) - .74 * ease(.54, 1, f), pitch


def bake():
    BASE.mkdir(parents=True,exist_ok=True)
    model = Character()
    cam = Camera(model)
    atlas = np.zeros((ATLAS * CELL, ATLAS * CELL, 4), dtype="u1")
    slices = {}
    frames, checks = [], []
    offset = 0
    for clip in CLIPS:
        rot, delta, extra = sequence(clip)
        # Re-evaluate the entire lower envelope. A seated character can rest
        # on her coat and hands. Sole-only grounding would leave her floating.
        for k, mat in enumerate(deform(rot, delta)):
            v, _ = model.skin(mat)
            delta[k, 0, 1] += -0.5 - np.min(v[:, 1]) + extra[k, 0]
        bones = deform(rot, delta)
        count = round(clip.frames / 3)
        slices[clip.name] = [len(frames), clip.frames, offset, count]
        row = []
        for i, mat in enumerate(bones):
            f = i / clip.frames
            lift, face = extra[i, :2]
            yaw, pitch = lens(clip.name, f)
            frames.append(np.concatenate([[lift, face, yaw, pitch], mat.ravel()]))
        for f in np.linspace(0, 1, count+1):
            i = round(f * clip.frames)
            mat = bones[i].copy()
            snap_expression(mat, int(extra[i, 1]))
            yaw, pitch = lens(clip.name, i / clip.frames)
            shade = round(85 - extra[i, 0] * 310)
            square = cam.image(mat, CELL, yaw, pitch, ss=2, shadow=shade)
            assert all(p.max()==0 for p in (square[0,:,3], square[-1,:,3], square[:,0,3], square[:,-1,3])), (clip.name,i)
            y,x = divmod(offset,ATLAS)
            atlas[y*CELL:(y+1)*CELL,x*CELL:(x+1)*CELL] = square
            offset+=1
        for f in (.08,.23,.35,.465,.595,.72,.84,.945):
            i=round(f*clip.frames)
            mat=bones[i].copy()
            snap_expression(mat,int(extra[i,1]))
            color=(211,225,249) if len(checks)%2 else (239,243,255)
            row.append(composite(cam.image(mat,276,*lens(clip.name,f)),color)[7:-7,22:-22])
        checks.append(np.hstack(row))
    assert offset<=ATLAS**2
    data = np.asarray(frames, "<f4")
    assert data.shape == (338,436) and np.isfinite(data).all()
    png(BASE/"actions.png",np.vstack(checks))
    png(BASE/"fallback.png",atlas)
    details = {
        "columns": ATLAS,
        "tracks": slices,
        "motion": b64encode(data.tobytes()).decode(),
        "atlas": b64encode((BASE/"fallback.png").read_bytes()).decode(),
    }
    (BASE/"story.js").write_text("globalThis.StarData="+json.dumps(details,separators=(",",":"))+";\n")
    print("Story",len(frames),"skeletal poses,",offset,"fallback frames")


if __name__=="__main__":
    bake()
