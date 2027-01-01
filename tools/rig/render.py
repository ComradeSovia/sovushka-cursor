"""Offline diagnostic and fallback rendering directly from the skinned mesh."""

import ctypes as C
from pathlib import Path
import zlib, struct
import numpy as np


def png(name, rgb):
    h, w, c = rgb.shape

    def chunk(t, x):
        return struct.pack(">I", len(x)) + t + x + struct.pack(">I", zlib.crc32(t + x))

    Path(name).write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6 if c == 4 else 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(b"".join(b"\0" + row.tobytes() for row in rgb.astype("u1"))))
        + chunk(b"IEND", b"")
    )


def composite(rgba, color=(233, 243, 250)):
    a = rgba[:, :, 3:] / 255.0
    return np.rint(rgba[:, :, :3] * a + (1 - a) * np.array(color)).astype("u1")


class Camera:
    def __init__(self, body):
        self.body = body
        self.tex = np.fromfile("work/rig/map.raw", dtype="u1").reshape(2048, 2048, 4)
        self.core = C.CDLL(str(Path("work/rig/render.dylib").resolve())).draw
        self.core.argtypes = [C.c_void_p] * 5 + [
            C.c_int,
            C.c_int,
            C.c_void_p,
            C.c_int,
            C.c_void_p,
            C.c_int,
            C.c_int,
            C.c_double,
            C.c_double,
            C.c_int,
            C.c_int,
            C.c_void_p,
        ]
        self.core.restype = None
        self.sphere=C.CDLL(str(Path("work/rig/render.dylib").resolve())).sphere
        self.sphere.argtypes=[C.c_void_p,C.c_int,C.c_float,C.c_void_p,C.c_float,C.c_float,
                              C.c_void_p,C.c_int,C.c_float,C.c_float,C.c_float]
        self.sphere.restype=None
        self.depth=None
        self.tri = np.ascontiguousarray(body.tri, dtype="i4")
        self.uv = np.ascontiguousarray(body.uv, dtype="f8")
        self.color = np.ascontiguousarray(body.color, dtype="u1")

    def image(
        self,
        bones=None,
        res=420,
        yaw=0.0,
        pitch=0.105,
        ss=2,
        shadow=80,
        light=True,
        paint=None,
        orthographic=True,
        lying=False,
    ):
        v, n = self.body.skin(bones) if bones is not None else (self.body.v, self.body.n)
        v = np.ascontiguousarray(v, dtype="f8")
        n = np.ascontiguousarray(n, dtype="f8")
        out = np.empty((res, res, 4), dtype="u1")
        rgba = self.color if paint is None else np.ascontiguousarray(paint, dtype="u1")
        self.depth=np.empty((res,res),dtype="f4")
        self.core(
            v.ctypes.data,
            n.ctypes.data,
            self.uv.ctypes.data,
            rgba.ctypes.data,
            self.tri.ctypes.data,
            len(v),
            len(self.tri),
            self.tex.ctypes.data,
            len(self.tex),
            out.ctypes.data,
            res,
            ss,
            yaw,
            pitch,
            shadow,
            int(light) + 2 * int(orthographic) + 4 * int(lying),
            self.depth.ctypes.data,
        )
        return out

    def ball(self,out,cx,cy,px,py,unit,radius,spin,guide=0,compress=0):
        """Depth-aware, analytic sphere over the current skinned character."""
        n=int(np.ceil(radius*2.7))*2
        q=np.ascontiguousarray(spin,dtype="f4")
        icon=np.empty((n,n,4),dtype="u1")
        self.sphere(icon.ctypes.data,n,radius,q.ctypes.data,guide,compress,
                    self.depth.ctypes.data if self.depth is not None else None,
                    len(self.depth) if self.depth is not None else 0,px-cx,py-cy,unit)
        x,y=round(px-n/2),round(py-n/2)
        x0,y0,x1,y1=max(0,x),max(0,y),min(x+n,out.shape[1]),min(y+n,len(out))
        if x1<=x0 or y1<=y0:
            return
        src=icon[y0-y:y1-y,x0-x:x1-x].astype("u2")
        dest=out[y0:y1,x0:x1,:3]
        dest[:]=np.minimum(255,src[:,:,:3]+(dest*(255-src[:,:,3:])+127)//255)
