"""Audit bind landmarks, original topology, poses and the two click contacts."""

from pathlib import Path
import json
import subprocess
import numpy as np
from character import Character
from skeleton import INDEX, REST, quat_xyz, deform


def support_audit(model, rows, meta, sleep=False, travel=False):
    clips = ("Sleep", "Wake") if sleep else ("Curl","Roll","Rise")
    joins = (("Sleep", "Wake"),) if sleep else (("Curl","Roll"), ("Roll","Roll"), ("Roll","Rise"))
    if travel:
        clips = ("Walk", "Run", "Slide", "Blink", "Tap", "Kick", "Land", "Rest", "Tug", "Hold")
        joins = (("Run","Run"), ("Walk","Walk"))
    raw = Path("art/runtime/assets/support.bin").read_bytes()
    header = 2 * (len(rows) + 1)
    offsets = np.frombuffer(raw[:header], "<u2").astype(int)
    pairs = np.frombuffer(raw[header:], "<f4").reshape(-1, 2).astype(float)
    assert offsets[0] == 0 and offsets[-1] == len(pairs) and np.all(np.diff(offsets) >= 0)
    key_count = sample_count = 0
    before = after = seam = key_error = 0.0
    for side in (0, meta["half"]):
        sections = {}
        for name, offset, length, _ in meta["tracks"]:
            if name not in clips:
                continue
            start = offset + side
            samples = sections[name] = rows[start : start + length + 1]
            y = []
            for row in samples:
                coords, _ = model.skin(row[4:].reshape(-1, 3, 4))
                h = coords[:, 1] + 0.5 - row[0]
                key_count += 1
                key_error = max(key_error, abs(float(h.min())))
                y.append(h)
            for i, (l, r) in enumerate(zip(y, y[1:])):
                chosen = pairs[offsets[start + i] : offsets[start + i + 1]]
                assert 0 < len(chosen) <= 16
                # Every visible vertex is weighted by the same four fixed
                # coefficients. Interpolating height is equivalent to skinning
                # the interpolated matrices, without using the exporter.
                for k in range(1, 33):
                    f = k / 33
                    actual = float(np.min(l * (1 - f) + r * f))
                    shift = max(0.0, float(np.min(chosen[:, 0] * (1 - f) + chosen[:, 1] * f)))
                    before = max(before, abs(actual))
                    after = max(after, abs(actual - shift))
                    sample_count += 1
        for a, b in joins:
            seam = max(seam, float(np.max(np.abs(sections[a][-1] - sections[b][0]))))
    assert seam < 0.000001 and key_error < 0.000001 and after < 0.000001
    expected=sum(n for name,_,n,_ in meta["tracks"] if name in clips)
    assert (key_count,sample_count)==(2*(expected+len(clips)),64*expected)
    return {
        "keyframes": key_count,
        "max_key_height_error": key_error,
        "max_join_error": seam,
        "subframes": sample_count,
        "support_bytes": len(raw),
        "max_subframe_gap_before": before,
        "max_subframe_gap_after": after,
        "max_gap_px_at_320": 320 * after,
    }


def footfalls(model, rows, meta):
    """Measure ground support and motion of the *same* boot vertex over a step.

    The contact point rolls heel-to-toe. Choosing a new minimum at the end of
    the interval would confuse the rolling arc with actual foot sliding.
    """
    result = {}
    for action, start, count, _ in meta["tracks"]:
        if action not in ("Walk", "Run"):
            continue
        stride = 0.648 if action == "Run" else 0.376
        drift, lift, clearance = [], [], []
        for offset in (0, meta["half"]):
            frames = rows[start + offset : start + offset + count + 1]
            coords = np.array([model.skin(row[4:].reshape(-1, 3, 4))[0] for row in frames])
            contacts = []
            for joint in (14, 24):
                boot = coords[:, (model.joints[:, 0] == joint) & (model.influence[:, 0] == 255)]
                n = np.arange(len(boot))
                tip = np.argmin(boot[:, :, 1], axis=1)
                low = boot[n, tip, 1] + 0.5
                contacts.append(low)
                lift.append(float(max(low)))
                for i in range(count):
                    if max(low[i], low[i + 1]) > 1e-5:
                        continue
                    d = boot[i + 1, tip[i]] - boot[i, tip[i]]
                    d[2] += stride / count
                    drift.append(float(np.hypot(d[0], d[2])))
            clearance.extend(np.abs(np.minimum(*contacts)).tolist())
        assert len(drift) >= 40 and max(drift) < 0.0035
        assert min(lift) > 0.03 and max(clearance) < 1e-6
        result[action] = {
            "stride_heights": stride,
            "planted_intervals": len(drift),
            "peak_sole_clearance_heights": max(clearance),
            "swing_lift_heights": min(lift),
            "most_slip_per_interval_at_96_pt": 96 * max(drift),
            "mean_slip_per_interval_at_96_pt": 96 * sum(drift) / len(drift),
        }
    return result


def check():
    c = Character()
    meta = json.loads(Path("art/rigged/rig.json").read_text())
    ids = np.concatenate(c.source_groups)
    # Splitting sleeve boundaries may duplicate vertices but never erases a source face.
    original_tri = ids[c.tri[: c.original_triangles]]

    def sorted_triangles(t):
        return t[np.lexsort(t.T[::-1])]

    assert np.array_equal(sorted_triangles(original_tri), sorted_triangles(c.original.tri))
    assert np.array_equal(c.v[: len(ids)], c.original.positions[ids])
    assert np.array_equal(c.uv[: len(ids)], c.original.uv[ids])
    assert np.all(c.influence.sum(axis=1) == 255)
    assert np.all(c.joints[c.influence == 0] == 0)
    assert np.isfinite(c.n).all()
    assert len(np.unique(np.sort(c.tri, axis=1), axis=0)) == len(c.tri)
    assert len(np.unique(c.tri)) == len(c.v)

    neutral = deform(quat_xyz(REST * 0), REST * 0)
    position, _ = c.skin(neutral)
    x, y, z = c.v[: len(ids)].T
    # Search windows are in the unscaled Tripo rest space, in metres.
    crown = np.abs(x - 0.005) < 0.06
    chin = (np.abs(x - 0.008) < 0.022) & (z > 0.125) & (y > 0.05) & (y < 0.098)
    coat = (np.abs(x - 0.008) < 0.038) & (z > 0.117) & (y > -0.231) & (y < -0.15)

    def landmark(mask, top=False):
        candidates = np.nonzero(mask)[0]
        return int(candidates[(np.argmax if top else np.argmin)(y[mask])])

    points = [landmark(crown, True), landmark(chin), landmark(coat), int(np.argmin(y))]
    a, b, d, e = position[points, 1]
    h = a - b
    proportions = [(b - d) / h, (d - e) / h, (a - e) / h]
    assert np.allclose(proportions, [0.65, 0.65, 2.30], atol=0.05)
    assert min(position[c.joints[:, 0] == INDEX["Boot.L"], 0]) > max(
        position[c.joints[:, 0] == INDEX["Boot.R"], 0]
    )
    rows = np.fromfile("art/runtime/assets/motion.bin", "<f4").reshape(-1, meta["stride"])
    assert len(rows) == 2 * meta["half"]
    # Exercise the actual Rust runtime, then project its *skinned* tip vertices
    # independently. Cover both placements, both click types and six scale factors.
    contacts = {}
    cases = []
    commands = []
    for size in (32, 48, 64, 96, 160, 320):
        for x, placement in [(540, -1), (1440 - size * 0.83, 1)]:
            suffix = "R" if placement < 0 else "L"
            for kind, vertex in [
                (1, 27125 if placement < 0 else 27124),
                (3, 521 if placement < 0 else 5395),
            ]:
                t = 3.0 * len(cases)
                cases.append((size, placement, suffix, vertex, kind))
                for when, event in [
                    (0, 105),
                    (0.42, kind),
                    (0.56 if kind == 1 else 0.51, -1),
                    (0.62, 2),
                ]:
                    commands.append(f"{t + when} {event} {x} 520 {size} 1440 900")
    proc = subprocess.run(
        ["cargo", "run", "--quiet", "--offline", "--example", "trace"],
        input="\n".join(commands) + "\n",
        check=True,
        capture_output=True,
        text=True,
    )
    responses = [json.loads(line) for line in proc.stdout.splitlines()]
    assert len(responses) == len(commands)
    for (size, side, suffix, vertex, kind), row in zip(cases, responses[2::4]):
        assert row[5] == side and row[9] == (1 if suffix == "L" else -1)
        assert tuple(c.influence[vertex]) == (255, 0, 0, 0)
        assert c.joints[vertex, 0] == INDEX[("Boot." if kind == 1 else "Primaries.") + suffix]
        v, _ = c.skin(np.asarray(row[8][4:]).reshape(-1, 3, 4))
        x, y, z = v[vertex] - [0, 0, 0.064]
        cy, sy, cp, sp = row[7]
        xx = x * cy + z * sy
        zz = z * cy - x * sy
        yy = y * cp - zz * sp
        tip = np.array([xx, -yy])
        assert np.allclose(tip, row[(23 if kind == 1 else 12) + int(suffix == "R")], atol=2e-6)
        assert np.allclose([cp,sp],[np.sqrt(2/3),np.sqrt(1/3)])
        radius = row[30] / size
        goal = np.array([row[11][0],radius-.5,(row[11][1]+(radius-.5)*cp)/sp])
        normal = np.array([-.71*side,.28,-.64] if kind==1 else [-.355*side,.83,-.4])
        target = goal + normal * radius / np.linalg.norm(normal)
        error = float(np.linalg.norm(np.array([xx, y, zz]) - target)) * size
        assert error < .001, (suffix, side, size, tip, target, error)
        q=(v-[0,0,.064])@np.array([[cy,0,-sy],[0,1,0],[sy,0,cy]])
        inside=(radius-np.linalg.norm(q-goal,axis=1).min())*size
        assert inside<.25
        name = "kick" if kind == 1 else "tap"
        contacts[f"{name}_{suffix}_{size}"] = {
            "mesh_vertex": vertex,
            "contact_ms": 140 if kind == 1 else 90,
            "projection": tip.tolist(),
            "cursor": row[11],
            "marble_centre_xyz": goal.tolist(),
            "intended_contact_xyz": target.tolist(),
            "error_pt": error,
            "deepest_mesh_overlap_pt": float(max(0,inside)),
        }
    # A perspective-independent bound for any user-controlled heading or pitch.
    # Restrict the calculation to body vertices, as expressions are inside the head.
    max_radius = 0.0
    unique = np.unique(c.tri[: meta["bodyIndices"] // 3])
    pos = np.column_stack([c.v[unique], np.ones(len(unique))])
    joints, weights = c.joints[unique], c.influence[unique] / 255.0
    for sample in rows:
        mats = sample[4:].reshape(-1, 3, 4)
        vertices = np.zeros((len(pos), 3))
        for k in range(4):
            keep = weights[:, k] > 0
            vertices[keep] += weights[keep, k, None] * np.einsum(
                "ijk,ik->ij", mats[joints[keep, k]], pos[keep]
            )
        max_radius = max(max_radius, float(np.linalg.norm(vertices - [0, 0, 0.064], axis=1).max()))
    assert max_radius < 0.75
    audit = {
        "source_triangles": len(c.original.tri),
        "source_topology_and_uv_preserved": True,
        "runtime_vertices": len(c.v),
        "runtime_triangles": len(c.tri),
        "samples": len(rows),
        "landmarks": ["hood dome", "chin", "tunic hem", "boot sole"],
        "source_vertex_indices": ids[points].tolist(),
        "neutral_height_coordinates": position[points, 1].tolist(),
        "torso_H": proportions[0],
        "legs_H": proportions[1],
        "total_H": proportions[2],
        "max_body_radius": max_radius,
        "stationary_contacts": contacts,
        "walking_support": support_audit(c, rows, meta, travel=True),
        "footfalls": footfalls(c, rows, meta),
        "rolling_support": support_audit(c, rows, meta),
        "sleep_support": support_audit(c, rows, meta, sleep=True),
    }
    Path("reports").mkdir(exist_ok=True)
    Path("reports/geometry.json").write_text(json.dumps(audit, indent=2) + "\n")
    print(
        "PASS: source topology and UVs, proportions, boot separation, contacts, roll seams, subframe support and pose bounds."
    )


if __name__ == "__main__":
    check()
