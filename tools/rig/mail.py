"""A folded ivory airmail envelope with red piping and a star wax seal.
Each triangle uses the same 32-byte vertex layout as the courier.
"""

import math
from pathlib import Path
import struct
import numpy as np


def envelope():
    data = bytearray()
    kind = 36

    def triangle(a, b, c, color):
        v = np.array([a, b, c])
        n = np.cross(v[1] - v[0], v[2] - v[0])
        n = np.rint(n / np.linalg.norm(n) * 127).astype(int)
        for point in (a, b, c):
            data.extend(struct.pack("<3f4b2H12B", *point, *n, 0, 0, 0,
                                    kind, 0, 0, 0, 255, 0, 0, 0, *color, 255))

    def face(points, color):
        for i in range(1, len(points)-1):
            triangle(points[0], points[i], points[i+1], color)

    def rect(w, h, z):
        return [(-w,-h,z),(w,-h,z),(w,h,z),(-w,h,z)]

    base = rect(.124,.081,-.008)
    face(base[::-1], (194,138,84))
    rim = rect(.124,.081,.002)
    face(rim, (158,68,35))
    for k in range(4):
        face([base[k-1], base[k], rim[k], rim[k-1]], (255,190,103))
    paper = rect(.116,.073,.003)
    face(paper, (249,211,162))
    face([paper[0],paper[1],(0,.020,.008)], (255,242,209))
    face([paper[2],paper[3],(0,-.029,.010)], (158,63,38))
    face([(-.114,.073,.012),(0,-.018,.015),(.114,.073,.012)], (255,250,231))
    for sign in (-1,1):
        for i in range(4):
            x=sign*.113
            y=-.069+i*.035
            face([(x-.005,y,.013),(x+.005,y+.007,.013),(x+.005,y+.027,.013),(x-.005,y+.020,.013)],
                 (215,46,42) if i%2==0 else (66,132,174))
    for radius,z,color in [(.032,.016,(146,27,24)),(.0275,.018,(232,55,43))]:
        face([(radius * math.cos(k*math.pi/8),-.008+radius*math.sin(k*math.pi/8),z) for k in range(16)], color)
    star=[]
    for i in range(10):
        r=.022 if i%2==0 else .010
        star.append((-math.sin(i*math.pi/5)*r,math.cos(i*math.pi/5)*r-.007,.021))
    for i in range(10):
        triangle(star[i-1],star[i],(0,-.007,.026),(255,226,112))
    # The body mesh has a sewn-in satchel. This rounded, squashed version
    # transfers to the floor without dragging the coat's shared vertices.
    kind = 37
    def cushion(w, h, z, y=0.):
        return [(w * np.sign(math.cos(t))*abs(math.cos(t))**.35,
                 y+h*np.sign(math.sin(t))*abs(math.sin(t))**.44,z)
                for t in (k * math.pi/10 for k in range(20))]
    rings = [cushion(.104,.045,-.081),cushion(.126,.059,-.05),
             cushion(.131,.058,.045),cushion(.115,.05,.077)]
    for (a,b),c in zip(zip(rings,rings[1:]),[(97,51,32),(143,78,43),(176,107,64)]):
        for i in range(len(a)):
            face([a[i-1],a[i],b[i],b[i-1]],c)
    face(rings[0][::-1],(82,52,36))
    face(rings[-1],(93,52,35))
    face(cushion(.110,.039,.079,.010),(192,122,72))
    face(cushion(.101,.032,.081,.013),(155,83,49))
    for i in range(10):
        pt=lambda u:(u[0]*1.51,u[1]*1.51,.086)
        triangle(pt(star[i-1]),pt(star[i]),(0,-.01,.102),(255,195,66) if i%2 else (255,234,159))
    return bytes(data)


if __name__ == "__main__":
    path = Path("art/runtime/assets/letter.bin")
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_bytes(envelope())
    print(path, path.stat().st_size//96, "triangles")
