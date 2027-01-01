"""Half-speed proof of headings, rest, the marble and sleep. No desktop input."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import numpy as np
from run_reel import draw, Camera, Character, Effects, FPS, WIDTH, HEIGHT, paper, png

SIZE, STEP, COUNT = 264, .020, 800
ORDERS = {
    0: (5, 556, 697),
    26: (0, 640, 348),
    193: (0, 1085, 668),
    289: (0, 414, 589),
    729: (5, 414, 589),
}


def trace():
    events = []
    for i in range(COUNT):
        kind = -1
        if i in ORDERS:
            kind, x, y = ORDERS[i]
        # Cut only the quiet interval between the last ball rebound and sleep.
        t = i * STEP if i < 595 else 25.52 + (i - 595) * STEP
        events.append((t, kind, x, y, SIZE, WIDTH, HEIGHT))
    text = "".join(" ".join(map(str, row)) + "\n" for row in events)
    answers = subprocess.run(
        ["cargo", "run", "--quiet", "--offline", "--example", "trace"],
        input=text, capture_output=True, text=True, check=True,
    )
    rows = [json.loads(line) for line in answers.stdout.splitlines()]
    names = [entry[0] for entry in json.loads(Path("art/rigged/rig.json").read_text())["tracks"]]
    groups = []
    for i, (row,event) in enumerate(zip(rows,events)):
        clip = names[row[4]]
        assert row[19:23] == [*event[2:4], *event[2:4]]
        if not groups or groups[-1][1] != clip:
            groups.append((i, clip))
    print("Acting frames", groups, flush=True)
    assert len(rows)==len(events)==COUNT
    assert {"Run", "Land", "Glance", "Tug", "Sleep", "Wake"} <= {g[1] for g in groups}
    assert all(0<=row[0]<=WIDTH-1.5*SIZE and 0<=row[1]<=HEIGHT-1.5*SIZE for row in rows)
    return rows, events


def sheet(rows, cam, fx):
    unit, w, h = 264, 424, 408
    frames = [
        [45, 70, 127, 178],
        [510, 526, 539, 562],
        [618, 657, 674, 708],
    ]
    blocks=[]
    for group in frames:
        strip=[]
        for i in group:
            s=rows[i].copy()
            x,y=w*.5,h*.5
            s[0]=x-unit*.75
            s[1]=y-unit*.75
            bx=x+unit*s[11][0]
            by=y+unit*s[11][1]
            image=draw(cam,paper(w,h+40),fx,s,(0,-1,bx,by,unit,w,h+40))
            strip.append(image[10:h, 13:-13])
        blocks.append(np.hstack(strip))
    png("reports/acting.png", np.vstack(blocks))


def main():
    rows,events=trace()
    cam=Camera(Character())
    fx=Effects()
    sheet(rows,cam,fx)
    if "--sheet" in sys.argv:
        return
    bg=paper()
    with tempfile.TemporaryDirectory(dir="work/rig") as temp:
        path=Path(temp)/"acting.mp4"
        args=["work/rig/movie",str(path),str(WIDTH),str(FPS),str(COUNT),str(HEIGHT)]
        with subprocess.Popen(args,stdin=subprocess.PIPE) as writer:
            bgra=np.full((HEIGHT,WIDTH,4),255,dtype="u1")
            for row,event in zip(rows,events):
                image=draw(cam,bg,fx,row,event)
                bgra[:,:,:3]=image[:,:,::-1]
                writer.stdin.write(bgra.tobytes())
            writer.stdin.close()
            if writer.wait():
                raise RuntimeError("Movie verification failed")
        path.replace("dist/Sovushka-acting.mp4")


if __name__ == "__main__":
    main()
