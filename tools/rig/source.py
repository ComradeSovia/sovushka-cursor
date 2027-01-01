"""Import the exact indexed Tripo GLB, keeping its UV seams and source materials."""

import json
import os
import struct
from pathlib import Path
import numpy as np

# The optional authoring mesh lives outside the public file list.
MODEL = Path(os.environ.get("SOVUSHKA_BASE_MODEL", "art/input/model.glb"))


class Original:
    def __init__(self):
        raw = MODEL.read_bytes()
        magic, version, total, length, chunk = struct.unpack_from("<4sIIII", raw)
        assert magic == b"glTF" and version == 2 and total == len(raw) and chunk == 0x4E4F534A
        self.json = json.loads(raw[20 : 20 + length])
        self.blob = memoryview(raw)[28 + length :]
        prim = self.json["meshes"][0]["primitives"][0]
        self.tri = self.read(prim["indices"], "<u4").reshape(-1, 3).astype(np.int32)
        attrs = prim["attributes"]
        self.positions = self.orient(self.read(attrs["POSITION"], "<f4").reshape(-1, 3))
        self.normals = self.orient(self.read(attrs["NORMAL"], "<f4").reshape(-1, 3))
        # This basis change is a proper rotation, so tangent handedness is unchanged.
        assert self.json["accessors"][attrs["TANGENT"]]["componentType"] == 5120
        tangent = self.read(attrs["TANGENT"], "i1").reshape(-1, 4).astype(float) / 127.0
        # Re-orthogonalize after decoding the eight-bit signed-normalized tangent.
        tx = self.orient(tangent[:, :3])
        tx -= self.normals * np.sum(self.normals * tx, axis=1, keepdims=True)
        tx /= np.linalg.norm(tx, axis=1, keepdims=True)
        self.tangents = np.column_stack((tx, tangent[:, 3]))
        self.uv = self.read(attrs["TEXCOORD_0"], "<f4").reshape(-1, 2)
        assert self.tri.shape == (44844, 3) and self.positions.shape == (27347, 3)
        self.vertices, self.lookup = np.unique(self.positions, axis=0, return_inverse=True)
        self.faces = self.lookup[self.tri]
        edges = np.concatenate(
            [self.faces[:, [0, 1]], self.faces[:, [1, 2]], self.faces[:, [2, 0]]]
        )
        self.edges = np.unique(np.sort(edges, axis=1), axis=0)

    @staticmethod
    def orient(v):
        # x to screen right in front view, y up, z to the camera.
        return np.stack([-v[:, 2], v[:, 1], v[:, 0]], axis=1).astype(np.float64)

    def view(self, k):
        v = self.json["bufferViews"][k]
        start = v.get("byteOffset", 0)
        return self.blob[start : start + v["byteLength"]]

    def read(self, k, dtype):
        a = self.json["accessors"][k]
        return np.frombuffer(self.view(a["bufferView"]), dtype=dtype, offset=a.get("byteOffset", 0))

    def image(self, i):
        return self.view(self.json["images"][i]["bufferView"])
