"""Re-open the packed Blend file and compare evaluated mesh points to the runtime skin."""

from pathlib import Path
import json
import bpy
import numpy as np

meta = json.loads(Path("art/rigged/rig.json").read_text())
sc = bpy.context.scene
arm = next(o for o in sc.objects if o.type == "ARMATURE")
mesh = next(o for o in sc.objects if o.type == "MESH" and o.parent == arm)
track = arm.animation_data.nla_tracks[0]
assert sc.camera.data.type == "ORTHO" and sc.camera.name == "Isometric"
axis = np.abs(np.array(sc.camera.matrix_world)[:3, 2])
assert np.allclose(axis, 1 / np.sqrt(3), atol=1e-6)
assert len(track.strips) == 39 and len(sc.timeline_markers) == 39
assert sc.render.fps == 25 and sc.frame_start == 1 and sc.frame_end == sum(1 + round(s.action_frame_end - s.action_frame_start) for s in track.strips)
images = [i for i in bpy.data.images if i.type == "IMAGE"]
assert len(images) == 3 and all(i.packed_file and list(i.size) == [4096, 4096] for i in images)
assert len(mesh.data.vertices) == meta["vertices"]
assert len(arm.data.bones) == len(meta["bones"])
assert len(mesh.data.polygons) == meta["indices"] // 3

raw = Path("art/runtime/assets/owl.bin").read_bytes()
raw = np.frombuffer(raw, "u1", meta["vertices"] * 32).reshape(-1, 32)
pos = raw[:, :12].copy().view("<f4")
joints = raw[:, 20:24]
weights = raw[:, 24:28]


def influences(jw):
    return tuple(sorted((int(j), int(w)) for j, w in jw if w))


def key(v, jw):
    return tuple(round(float(c) * 1e6) for c in v), jw


points = {}
for i, (v, j, w) in enumerate(zip(pos, joints, weights)):
    points.setdefault(key(v, influences(zip(j, w))), []).append(i)
names = {b["name"]: i for i, b in enumerate(meta["bones"])}
groups = [names[g.name] for g in mesh.vertex_groups]
pairs = []
unmatched = []
for i, v in enumerate(mesh.data.vertices):
    original = np.array([v.co.x, v.co.z, -v.co.y])
    jw = [(groups[g.group], round(255 * g.weight)) for g in v.groups]
    available = points.get(key(original, influences(jw)))
    if available and np.max(np.abs(pos[available[-1]] - original)) < 2e-7:
        pairs.append((i, available.pop()))
    else:
        unmatched.append((i, original, influences(jw)))
# Blender may round positions by one float ulp when changing coordinate systems.
# Require identical influences and match each remaining vertex only once.
for i, original, jw in unmatched:
    candidates = np.flatnonzero(np.max(np.abs(pos - original), axis=1) < 2e-7)
    for j in sorted(candidates, key=lambda k: float(np.linalg.norm(pos[k] - original))):
        available = points.get(key(pos[j], jw))
        if available and j in available:
            pairs.append((i, j))
            available.remove(j)
            break
    else:
        raise ValueError((i, original, jw))
assert len(pairs) == len(pos), (len(pairs), len(pos))
assert not any(points.values())
output, source = np.array(pairs).T
v4 = np.column_stack([pos, np.ones(len(pos))])
samples = np.fromfile("art/runtime/assets/motion.bin", "<f4").reshape(-1, meta["stride"])
clips = {n: (k, length) for n, k, length, loop in meta["tracks"]}
worst = 0.0
count = 0
for strip in track.strips:
    name = strip.action.name
    first, n = clips[name.removesuffix("LeftWing").removesuffix("LeftBoot").removesuffix("Right")]
    if name.endswith(("LeftWing", "LeftBoot", "Right")):
        first += meta["half"]
    for k in sorted({0, n // 4, n // 2, n}):
        sc.frame_set(round(strip.frame_start) + k)
        current = mesh.evaluated_get(bpy.context.evaluated_depsgraph_get())
        actual = np.empty_like(pos)
        current.data.vertices.foreach_get("co", actual.ravel())
        actual = actual[output][:, [0, 2, 1]] * [1, 1, -1]
        mats = samples[first + k, 4:].reshape(-1, 3, 4)
        skin = np.sum(mats[joints] * (weights / 255.0)[:, :, None, None], axis=1)
        expected = np.einsum("ijk,ik->ij", skin, v4)[source]
        worst = max(worst, float(np.max(np.abs(expected - actual))))
        count += 1
print("Packed Blend validation:", len(pairs), "vertices;", count, "poses; largest error", worst)
assert worst < 0.00002
report = {
    "blender": bpy.app.version_string,
    "packed_images": len(images),
    "actions": len(track.strips),
    "checked_vertices_per_pose": len(pairs),
    "checked_poses": count,
    "max_absolute_error": worst,
}
Path("reports/blender.json").write_text(json.dumps(report, indent=2) + "\n")
