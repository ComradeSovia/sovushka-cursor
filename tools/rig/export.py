"""Export a self-contained glTF 2.0 skin and the matching indexed runtime buffers."""

import base64
import hashlib
import json
from pathlib import Path
import struct
import numpy as np
from actions import ACTIONS, FPS, sequence, ease
from skeleton import BONES, REST, LOCAL, INDEX, PARENTS, COUNT, SCALE, LASHES, deform
from source import MODEL
from sparks import build_effects

WEB = Path("art/runtime")
ASSETS = WEB / "assets"
DIST = Path("dist")
ART = Path("art/rigged")


def srgb_to_linear(c):
    s = c / 255.0
    return np.where(s <= 0.04045, s / 12.92, ((s + 0.055) / 1.055) ** 2.4)


class GLB:
    def __init__(self):
        self.raw = bytearray()
        self.doc = {
            "asset": {
                "version": "2.0",
                "generator": "Sovushka rig tools",
                "copyright": (
                    "Sovushka (c) 2026 Comrade Sovia | CC BY 4.0 | "
                    "https://creativecommons.org/licenses/by/4.0/ | "
                    "https://github.com/ComradeSovia/sovushka-cursor/tree/main/art"
                ),
            },
            "scene": 0,
            "scenes": [{"nodes": [0, COUNT]}],
            "nodes": [],
            "meshes": [],
            "skins": [],
            "animations": [],
            "bufferViews": [],
            "accessors": [],
        }

    def view(self, data, target=None):
        self.raw.extend(bytes(-len(self.raw) % 4))
        v = {"buffer": 0, "byteOffset": len(self.raw), "byteLength": len(data)}
        if target:
            v["target"] = target
        self.raw.extend(data)
        self.doc["bufferViews"].append(v)
        return len(self.doc["bufferViews"]) - 1

    def accessor(self, a, kind=None, target=None, normalized=False, limits=False):
        a = np.ascontiguousarray(a)
        ct = {np.dtype("u1"): 5121, np.dtype("<u2"): 5123, np.dtype("<f4"): 5126}[a.dtype]
        if not kind:
            kind = "SCALAR" if a.ndim == 1 else "VEC" + str(a.shape[1])
        desc = {
            "bufferView": self.view(a.tobytes(), target),
            "count": len(a),
            "componentType": ct,
            "type": kind,
        }
        if normalized:
            desc["normalized"] = True
        if limits:
            values = a.reshape(len(a), -1)
            desc.update(min=values.min(0).tolist(), max=values.max(0).tolist())
        self.doc["accessors"].append(desc)
        return len(self.doc["accessors"]) - 1

    def save(self, path):
        self.raw.extend(bytes(-len(self.raw) % 4))
        self.doc["buffers"] = [{"byteLength": len(self.raw)}]
        payload = json.dumps(self.doc, separators=(",", ":"), allow_nan=False).encode()
        payload += b" " * (-len(payload) % 4)
        head = struct.pack(
            "<4sIIII", b"glTF", 2, 28 + len(payload) + len(self.raw), len(payload), 0x4E4F534A
        )
        path.write_bytes(head + payload + struct.pack("<II", len(self.raw), 0x004E4942) + self.raw)


def gltf(c, clips):
    glb = GLB()
    d = glb.doc
    for i, (name, parent, _) in enumerate(BONES):
        node = {"name": name, "translation": LOCAL[i].tolist()}
        if SCALE[i] != 1.0:
            node["scale"] = [float(SCALE[i])] * 3
        children = np.nonzero(PARENTS == i)[0].tolist()
        if children:
            node["children"] = children
        d["nodes"].append(node)
    d["nodes"].append({"name": "Sovushka", "mesh": 0, "skin": 0})
    ibm = np.tile(np.eye(4, dtype="<f4"), (COUNT, 1, 1))
    ibm[:, 3, :3] = -REST  # column-major
    d["skins"] = [
        {
            "name": "Sovushka",
            "joints": list(range(COUNT)),
            "skeleton": 0,
            "inverseBindMatrices": glb.accessor(ibm, "MAT4"),
        }
    ]
    d["images"] = [
        dict(name=("Base color", "Occlusion Roughness Metallic", "Normal")[i],
             mimeType=im["mimeType"], bufferView=glb.view(c.original.image(i)))
        for i, im in enumerate(c.original.json["images"])
    ]
    d["textures"] = c.original.json["textures"]
    d["materials"] = [
        dict(c.original.json["materials"][0], name="Owl post | original PBR"),
        {
            "name": "Sleeve lining and expressions",
            "doubleSided": True,
            "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.84},
        },
    ]
    primitives = []
    for part in range(2):
        vs = slice(0, c.original_vertices) if part == 0 else slice(c.original_vertices, None)
        faces = (
            c.tri[: c.original_triangles]
            if part == 0
            else c.tri[c.original_triangles :] - c.original_vertices
        )
        attrs = {
            "POSITION": glb.accessor(c.v[vs].astype("<f4"), target=34962, limits=True),
            "NORMAL": glb.accessor(c.n[vs].astype("<f4"), target=34962),
            "JOINTS_0": glb.accessor(c.joints[vs], target=34962),
            "WEIGHTS_0": glb.accessor(c.influence[vs], target=34962, normalized=True),
        }
        if part == 0:
            tangents = c.original.tangents[np.concatenate(c.source_groups)]
            attrs["TANGENT"] = glb.accessor(tangents.astype("<f4"), target=34962)
            attrs["TEXCOORD_0"] = glb.accessor(c.uv[vs].astype("<f4"), target=34962)
        else:
            attrs["COLOR_0"] = glb.accessor(
                srgb_to_linear(c.color[vs, :3]).astype("<f4"), target=34962
            )
        primitives.append(
            {
                "attributes": attrs,
                "material": part,
                "indices": glb.accessor(faces.ravel().astype("<u2"), target=34963),
            }
        )
    d["meshes"] = [{"name": "Sovushka", "primitives": primitives}]
    for action, side, rot, dt, extras in clips:
        if side == 1 and action.name not in (
            "Tilt",
            "Tap",
            "Hold",
            "Roll",
            "Stumble",
            "Kick",
            "Curl",
            "Rise",
            "Sleep",
            "Wake",
            "Glance",
            "Tug",
            "Slide",
        ):
            continue
        name = action.name
        if side > 0:
            name += (
                "Right"
                if name in ("Roll", "Stumble", "Curl", "Rise", "Sleep", "Wake", "Glance", "Slide")
                else "LeftBoot"
                if name == "Kick"
                else "LeftWing"
            )
        anim = {"name": name, "channels": [], "samplers": [], "extras": {"loop": action.loop}}
        times = glb.accessor((np.arange(len(dt)) / FPS).astype("<f4"), limits=True)
        for i, bone in enumerate(BONES):
            streams = [("translation", dt[:, i]), ("rotation", rot[:, i])]
            if SCALE[i] != 1.0:
                streams.append(("scale", np.full((len(dt), 3), SCALE[i])))
            for path, array in streams:
                rest = {"translation": 0.0, "rotation": np.array([0, 0, 0, 1.0]), "scale": 1.0}[
                    path
                ]
                if np.max(np.abs(array - rest)) < 1e-8:
                    continue
                data = (array + LOCAL[i]) if path == "translation" else array
                out = glb.accessor(data.astype("<f4"))
                interp = "STEP" if i >= INDEX["Lash.R"] else "LINEAR"
                anim["channels"].append(
                    {"sampler": len(anim["samplers"]), "target": {"node": i, "path": path}}
                )
                anim["samplers"].append({"input": times, "output": out, "interpolation": interp})
        d["animations"].append(anim)
    glb.save(DIST / "Sovushka.glb")
    (WEB.parent / "Sovushka.glb").write_bytes((DIST / "Sovushka.glb").read_bytes())
    print(
        "GLB:",
        len(d["skins"][0]["joints"]),
        "joints,",
        len(d["animations"]),
        "actions,",
        len(c.tri),
        "triangles",
    )


def ground_contacts(c, frames, tracks, half):
    """Compile the lower envelope of vertex heights for rolling transitions.

    Skin matrices interpolate linearly. Each vertex thus sweeps a line between
    its two endpoint heights. Split at intersections, retaining only lines that
    can actually touch the floor. No per-vertex work is needed at runtime.
    """
    lines = {}
    for start in (0, half):
        for name, offset, length, _ in tracks:
            if name not in ("Curl", "Roll", "Rise", "Sleep", "Wake", "Walk", "Run", "Slide", "Blink", "Land", "Rest", "Tap", "Kick", "Tug", "Hold"):
                continue
            first = start + offset
            heights = []
            for row in frames[first : first + length + 1]:
                v, _ = c.skin(row[4:].reshape(-1, 3, 4))
                heights.append(v[:, 1] + 0.5 - row[0])  # Preserve authored lift during Wake.
            for i, (a, b) in enumerate(zip(heights, heights[1:])):
                left, right = int(np.argmin(a)), int(np.argmin(b))
                chosen = {left, right}
                stack = [(left, right)]
                while stack:
                    u, v = stack.pop()
                    denominator = (b[u] - a[u]) - (b[v] - a[v])
                    if denominator <= 1e-10:
                        continue
                    t = (a[v] - a[u]) / denominator
                    if not 0 < t < 1:
                        continue
                    y = a + t * (b - a)
                    w = int(np.argmin(y))
                    if w not in chosen and y[w] < y[u] - 1e-9:
                        chosen.add(w)
                        stack.extend([(u, w), (w, v)])
                lines[first + i] = [(a[k], b[k]) for k in sorted(chosen)]
    # Two consecutive little-endian offsets bound each frame's pair list.
    offsets = [0]
    pairs = []
    for frame in range(len(frames)):
        pairs.extend(lines.get(frame, ()))
        offsets.append(len(pairs))
    assert len(pairs) < 65536
    return np.asarray(offsets, "<u2").tobytes() + np.asarray(pairs, "<f4").tobytes()


def departure(c, frames, ranges):
    """Eight small cyan echoes. This is a fixed budget, independent of monitor scale."""
    from render import Camera, png

    renderer = Camera(c)
    edge = 160
    sheet = np.empty((edge * 2, edge * 4, 4), dtype="u1")
    for direction in range(8):
        side = 1 if 0 < direction <= 4 else -1
        pose = frames[ranges[("Run", side)] + 5, 4:].reshape(-1, 3, 4)
        src = renderer.image(pose, edge, direction * np.pi / 4, np.arcsin(1 / np.sqrt(3)), 3, 0)
        light = (src[:, :, :3] @ np.array([0.3, 0.6, 0.1])) / 255
        src[:, :, 0] = 38 + light * 129
        src[:, :, 1] = 149 + light * 100
        src[:, :, 2] = 201 + light * 54
        y, x = divmod(direction, 4)
        sheet[y*edge:(y+1)*edge,x*edge:(x+1)*edge] = src
    png(ASSETS / "echo.png", sheet)
    # The low-memory path uses the same analytic material, baked once. Convert
    # premultiplied samples back to straight RGBA before writing a PNG.
    raw = np.empty((216,216,4),dtype="u1")
    spin = np.array([0,0,0,1],dtype="f4")
    renderer.sphere(raw.ctypes.data,216,40.,spin.ctypes.data,0.,0.,None,0,0.,0.,180.)
    a = raw[:,:,3:].astype("f8")
    raw[:,:,:3] = np.clip(np.rint(raw[:,:,:3] * (255.0 / np.maximum(a,1))),0,255)
    png(ASSETS / "ball.png", raw)


def runtime(c, clips):
    dtype = np.dtype(
        [
            ("pos", "<f4", 3),
            ("n", "i1", 4),
            ("uv", "<u2", 2),
            ("j", "u1", 4),
            ("w", "u1", 4),
            ("color", "u1", 4),
        ]
    )
    data = np.zeros(len(c.v), dtype=dtype)
    assert dtype.itemsize == 32
    data["pos"] = c.v
    data["n"][:, :3] = np.rint(c.n * 127)
    data["uv"] = np.rint(c.uv * 65535)
    data["j"] = c.joints
    data["w"] = c.influence
    data["color"] = c.color
    # All expression surfaces come after the base mesh. Skip those triangles
    # completely while the original eyes and mouth are visible.
    expressions = c.joints[c.tri[:, 0], 0] >= INDEX["Lids"]
    body_indices = int(np.argmax(expressions)) * 3
    assert body_indices > 0 and expressions[body_indices // 3 :].all()
    tri = c.tri.ravel().astype("<u2")
    raw = data.tobytes() + tri.tobytes()
    (ASSETS / "owl.bin").write_bytes(raw)
    tracks = []
    frames = []
    ranges = {}
    current = 0
    for a, side, rot, dt, extras in clips:
        if side == -1:
            tracks.append([a.name, current, a.frames, a.loop])
        mat = deform(rot, dt)
        samples = np.concatenate([extras, mat.reshape(len(dt), -1)], axis=1)
        frames.append(samples)
        ranges[(a.name, side)] = current
        current += len(dt)
    values = np.concatenate(frames).astype("<f4")
    assert current % 2 == 0 and np.isfinite(values).all()
    motion = values.tobytes()
    (ASSETS / "motion.bin").write_bytes(motion)
    support = ground_contacts(c, values, tracks, current // 2)
    (ASSETS / "support.bin").write_bytes(support)
    meta = {
        "version": 3,
        "vertices": len(data),
        "bodyIndices": body_indices,
        "indices": len(tri),
        "bones": COUNT,
        "head": INDEX["Head"],
        "gaze": [INDEX["Gaze.R"], INDEX["Gaze.L"]],
        "lid": INDEX["Lids"],
        "lashes": [[INDEX[name], mask, shift.tolist()] for name, mask, shift in LASHES],
        "stride": values.shape[1],
        "fps": FPS,
        "half": current // 2,
        "tracks": tracks,
    }
    (ART / "rig.json").write_text(
        json.dumps(
            {
                **meta,
                "source": str(MODEL),
                "sha256": hashlib.sha256(MODEL.read_bytes()).hexdigest(),
                "bones": [
                    {
                        "name": name,
                        "parent": parent,
                        "pivot": pivot,
                        "scale": float(SCALE[INDEX[name]]),
                    }
                    for name, parent, pivot in BONES
                ],
            },
            indent=2,
        )
        + "\n"
    )
    rs = "// The motion table uses row-major 3x4 skin matrices.\n"
    rs += f"pub const JOINTS: usize = {COUNT};\npub const HALF: usize = {current // 2};\npub const FPS: f64 = {FPS}.0;\n"
    rs += f"pub const HEAD: usize = {meta['head']};\npub const GAZE: [usize; 2] = {meta['gaze']};\n"
    rs += "pub const LASHES: [(usize, u32, [f32; 3]); 2] = [\n"
    for i, mask, shift in meta["lashes"]:
        rs += f"    ({i}, {mask}, {shift}),\n"
    rs += "];\n"
    rs += "#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]\n#[repr(usize)]\npub enum Clip {\n    #[default]\n"
    rs += "".join("    " + t[0] + ",\n" for t in tracks) + "}\n"
    rs += f"pub const TRACKS: [(usize, usize, bool); {len(tracks)}] = [\n"
    rs += (
        "".join(
            f"    ({index}, {length}, {str(loop).lower()}),\n" for _, index, length, loop in tracks
        )
        + "];\n"
    )
    Path("packages/core/src/tracks.rs").write_text(rs)
    vars = {
        "JOINT_COUNT": COUNT,
        "HEAD_ID": INDEX["Head"],
        "LID_ID": INDEX["Lids"],
        "VERTICES": len(data),
        "INDICES": len(tri),
        "BODY_INDICES": body_indices,
    }
    Path("apps/macos/src/rig_config.h").write_text(
        "// Joint and index layout of the shared character mesh.\n"
        + "".join(f"#define OWL_{k} {v}\n" for k, v in vars.items())
    )
    msl = Path("tools/render.metal").read_text()
    surface = Path("apps/browser/renderer/surface.glsl").read_text()
    msl = msl.replace("@SURFACE@",surface.replace("vec2","float2").replace("vec3","float3").replace("vec4","float4"))
    for k, v in vars.items():
        msl = msl.replace("@" + k + "@", str(v))
    (ASSETS / "owl.metal").write_text(msl)

    def enc(blob):
        return base64.b64encode(blob).decode()

    tile_sheet, particle_frames = build_effects(clips)
    departure(c, values, ranges)
    (WEB / "model.json").write_text(json.dumps(meta, indent=2) + "\n")
    (WEB / "icons").mkdir(exist_ok=True)
    (WEB / "icons/cursor.png").write_bytes(Path("work/rig/cursor.png").read_bytes())
    db = {
        **meta,
        "echo": enc((ASSETS / "echo.png").read_bytes()),
        "ball": enc((ASSETS / "ball.png").read_bytes()),
        "mesh": enc(raw),
        "motion": enc(motion),
        "support": enc(support),
        "albedo": enc((ASSETS / "plumage.jpg").read_bytes()),
        "effects": enc(tile_sheet),
        "marble": enc(Path("work/rig/marble.png").read_bytes()),
        "cursor": enc((WEB / "icons/cursor.png").read_bytes()),
        "fx": enc(particle_frames),
        "surface": surface,
    }
    (WEB / "mesh.js").write_text(
        "// Generated by tools/rig/export.py\nglobalThis.OwlData="
        + json.dumps(db, separators=(",", ":"))
        + ";\n"
    )
    print("Runtime:", len(data), "vertices,", current, "frames,", len(raw) + len(motion), "bytes")
    return values, ranges


def build(c):
    for folder in (DIST, ART, ASSETS):
        folder.mkdir(parents=True, exist_ok=True)
    clips = [(a, s, *sequence(a, s)) for s in (-1, 1) for a in ACTIONS]
    # Sleeping and rolling can rest on the bonnet, boot or sleeve. The support
    # height therefore comes from the weighted mesh, never from a boot proxy.
    for a, side, rot, delta, extra in clips:
        if a.name in ("Curl", "Roll", "Rise", "Sleep", "Wake", "Walk", "Run", "Slide", "Blink", "Land", "Rest", "Tap", "Kick", "Tug", "Hold"):
            for k, mat in enumerate(deform(rot, delta)):
                v, _ = c.skin(mat)
                delta[k, 0, 1] += -0.5 - np.min(v[:, 1]) + extra[k, 0]
                if a.name not in ("Sleep", "Wake", "Roll", "Rise", "Curl"):
                    continue
                if a.name in ("Sleep", "Wake"):
                    f = k / a.frames
                    extra[k, 2] = ease(.35, .89, f) if a.name == "Sleep" else 1 - ease(.095, .765, f)
                    continue
                extra[k, 2] = (
                    1.0
                    if a.name == "Roll"
                    else (k / a.frames if a.name == "Curl" else 1 - k / a.frames)
                )
    gltf(c, clips)
    return runtime(c, clips)
