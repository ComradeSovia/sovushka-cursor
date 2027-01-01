"""Rig the Tripo mesh without repainting or reprojecting its source UVs."""

import numpy as np

from source import Original
from skeleton import bind, compact, INDEX, COUNT, LASHES, smooth
from split import seam, borders, patch


def surface_depth(o, xy, normals=False):
    """Project the expression mesh onto the original face in the reference plane."""
    ut = 0.36 / 940
    pos = np.column_stack(((xy[:, 0] - 470) * ut, 0.167 - (xy[:, 1] - 235) * ut))
    depth = np.full(len(pos), -100.0)
    ns = np.zeros((len(pos), 3))
    tri = o.positions[o.tri]
    lo = tri.min(axis=1)
    hi = tri.max(axis=1)
    selected = (
        (lo[:, 0] < pos[:, 0].max())
        & (lo[:, 1] < pos[:, 1].max())
        & (hi[:, 0] > pos[:, 0].min())
        & (hi[:, 1] > pos[:, 1].min())
        & (hi[:, 2] > 0.094)
    )
    for idx in np.nonzero(selected)[0]:
        v = tri[idx]
        a, b, c = v
        p = b - a
        q = c - a
        det = p[0] * q[1] - p[1] * q[0]
        if abs(det) < 1e-10:
            continue
        x, y = (pos - a[:2]).T
        u = (x * q[1] - y * q[0]) / det
        t = (p[0] * y - p[1] * x) / det
        valid = (u >= 0) & (t >= 0) & (u + t <= 1)
        z = a[2] + p[2] * u + q[2] * t
        if normals:
            mask = valid & (z > depth)
            weights = np.stack([1.0 - u[mask] - t[mask], u[mask], t[mask]], axis=1)
            ns[mask] = weights @ o.normals[o.tri[idx]]
        depth[valid] = np.maximum(depth[valid], z[valid])
    if depth.min() < 0:
        raise ValueError("Expression extends past the face")
    if normals:
        return np.column_stack((pos, depth)), ns
    return np.column_stack((pos, depth))


def grid(rows, cols):
    f = np.arange((rows - 1) * cols).reshape(rows - 1, cols)[:, :-1].ravel()
    return np.vstack(
        [np.stack([f, f + cols, f + 1], axis=1), np.stack([f + 1, f + cols, f + cols + 1], axis=1)]
    )


def lash_influence(o):
    # The original lash tips stand proud of the skin. Use one weight per
    # position across UV seams, preserving all of the incoming triangles.
    x, y, z = o.positions.T
    px = 470 + x * (940 / 0.36)
    py = 235 + (0.167 - y) * (940 / 0.36)
    coverage = np.zeros(len(o.vertices))
    rgb = skin_color(o.uv)
    for sx, mid in [(-1, 292), (1, 680)]:
        u = (px - mid) * sx / 100
        brow = 98.0 + 32.0 * u * u
        m = (
            smooth(-1.16, -0.72, u)
            * smooth(1.54, 1.3, u)
            * smooth(78.0, 100.0, py)
            * smooth(265.0, 186.0, py)
        )
        m *= smooth(0.09, 0.101, z) * smooth(0.183, 0.16, z)
        dark = smooth(218.0, 145.0, rgb[:, 0])
        arc = smooth(44.0, 2.0, np.abs(py - brow - 26)) * smooth(1.0, 0.72, abs(u))
        m *= np.maximum(dark, 0.64 * arc)
        m *= np.maximum(smooth(195, 147, py), smooth(0.64, 1.08, u))
        np.maximum.at(coverage, o.lookup, m)
    return coverage[o.lookup]


def drape(o, bounds):
    """Clip the original triangles against narrow vertical spans, avoiding floating lids."""
    # The guide is a 940px projection of a 0.36 unit face crop.
    out = []
    triangles = []
    s = 0.36 / 940
    v = o.positions.copy()
    delta = np.zeros_like(v)
    for i, (_, _, shift) in enumerate(LASHES):
        affect = (v[:, 0] > 0) == bool(i)
        delta[affect] = shift * o.lash[affect, None]
    v[:, 0] = 470 + v[:, 0] / s
    v[:, 1] = 235 + (0.167 - v[:, 1]) / s
    transformed = v[o.tri]
    lo = transformed.min(axis=1)
    hi = transformed.max(axis=1)
    sel = (
        (lo[:, 0] < bounds[-1, 0])
        & (hi[:, 0] > bounds[0, 0])
        & (lo[:, 1] < bounds[:, 2].max())
        & (hi[:, 1] > bounds[:, 1].min())
        & (hi[:, 2] > 0.094)
    )

    def clip(pts, axis, offset, dir):
        ans = []
        a = pts[-1]
        da = dir * (a[1] - axis * a[0] - offset) if axis is not None else dir * (a[0] - offset)
        for b in pts:
            db = dir * (b[1] - axis * b[0] - offset) if axis is not None else dir * (b[0] - offset)
            if (db > 0) != (da > 0):
                ans.append(a + (b - a) * da / (da - db))
            if db > 0:
                ans.append(b)
            da = db
            a = b
        return ans

    for fi in np.nonzero(sel)[0]:
        corners = transformed[fi]
        if o.normals[o.tri[fi], 2].mean() < -0.51:
            continue
        if corners[:, 2].mean() > 0.184:
            continue
        vertices = np.column_stack(
            [corners, o.normals[o.tri[fi]], o.uv[o.tri[fi]], delta[o.tri[fi]]]
        )
        for (x0, a, b), (x1, c, d) in zip(bounds, bounds[1:]):
            if x1 < lo[fi, 0] or x0 > hi[fi, 0]:
                continue
            u = (c - a) / (x1 - x0)
            l = (d - b) / (x1 - x0)
            pts = vertices
            for axis, offset, dir in (
                (None, x0, 1),
                (None, x1, -1),
                (u, a - x0 * u, 1),
                (l, b - x0 * l, -1),
            ):
                pts = clip(pts, axis, offset, dir)
                if len(pts) < 3:
                    break
            if len(pts) < 3:
                continue
            first = len(out)
            out.extend(pts)
            for i in range(1, len(pts) - 1):
                triangles.append([first, first + i, first + i + 1])
    points = np.array(out)
    x, y = points[:, :2].T
    pos = np.stack([(x - 470) * s, 0.167 - (y - 235) * s, points[:, 2] + 0.00009 - 0.038], axis=1)
    n = points[:, 3:6].copy()
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 0.00001)
    pos += n * 0.00018 + points[:, 8:11]
    return pos, n, np.array(triangles), points[:, :2], points[:, 6:8]


def skin_color(uv):
    """Sample the original albedo to feather the edges of the new eyelids."""
    img = np.memmap("work/rig/map.raw", dtype="u1", mode="r", shape=(2048, 2048, 4))
    x, y = np.clip(uv * 2048 - 0.5, 0, 2046.9).T
    i, j = x.astype(int), y.astype(int)
    a, b = (x - i)[:, None], (y - j)[:, None]
    return (img[j, i, :3] * (1 - a) + img[j, i + 1, :3] * a) * (1 - b) + (
        img[j + 1, i, :3] * (1 - a) + img[j + 1, i + 1, :3] * a
    ) * b


def eye_patch(o, side, style):
    if side == -1:
        bounds = [
            [170, 175, 195],
            [177, 153, 216],
            [188, 140, 231],
            [210, 127, 253],
            [218, 101, 268],
            [231, 111, 284],
            [244, 106, 291],
            [264, 101, 298],
            [285, 99, 303],
            [307, 101, 306],
            [334, 107, 305],
            [353, 117, 302],
            [371, 132, 294],
            [386, 157, 279],
            [395, 191, 248],
            [398, 220, 236],
        ]
        left, right = 195, 379
    else:
        bounds = [
            [581, 205, 252],
            [590, 173, 273],
            [599, 148, 291],
            [609, 129, 296],
            [622, 116, 300],
            [645, 104, 303],
            [666, 98, 303],
            [690, 97, 299],
            [717, 100, 289],
            [739, 103, 276],
            [753, 97, 265],
            [765, 92, 249],
            [772, 114, 239],
            [791, 124, 218],
            [793, 159, 201],
            [823, 170, 184],
        ]
        left, right = 595, 788
    # Carry the paint out to the skin, but let the real eyebrow and blush show.
    edge = np.array(bounds, dtype=float)
    edge[:, 0] += (edge[:, 0] - edge[:, 0].mean()) * 0.016
    edge[:, 1] -= 0.5
    edge[:, 2] += 6.0
    v, n, faces, xy, uv = drape(o, edge)
    x0, y0 = xy.T
    u = ((x0 - left) / (right - left) - 0.5) * 2.0
    outward = u * side
    # Match the cheek on the outside and the softer light on the nose side.
    color = np.array([251.0, 216.0, 192.0]) + np.maximum(0, outward)[:, None] * [-12, -31, -41]
    color -= ((y0 - 195) / 120)[:, None] ** 2 * [1.0, 7.0, 6.0]
    color += np.minimum(0, outward)[:, None] * [-3.0, -4.0, -6.0]
    blush = np.exp(-(((y0 - 284) / 43) ** 2)) * np.clip(0.75 + outward * 0.65, 0, 1.1)
    color += blush[:, None] * [1.0, -12.0, -7.0]
    if style == "Squeeze":
        color += blush[:, None] * [0.0, -15.0, -10.0]
    distance = np.minimum.reduce(
        [
            x0 - edge[0, 0],
            edge[-1, 0] - x0,
            y0 - np.interp(x0, edge[:, 0], edge[:, 1]),
            np.interp(x0, edge[:, 0], edge[:, 2]) - y0,
        ]
    )
    base = skin_color(uv)
    # Reject eyelash, iris and sclera texels even where the UV has a seam.
    clean = (
        (base[:, 0] > 174)
        & (base[:, 1] > 115)
        & (base[:, 0] - base[:, 2] > 31)
        & (base[:, 1] - base[:, 2] > 7)
    )
    f = np.clip(1.0 - distance / 22.0, 0, 1) * clean
    f = np.maximum(f, np.clip((v[:, 2] + 0.038 - 0.178) / 0.008, 0, 1))
    color += f[:, None] * (base - color)
    hair = np.clip((outward - 1.21) / 0.15, 0, 1) * np.clip((base[:, 0] - 180) / 52, 0, 1)
    gold = (
        smooth(0.98, 1.14, outward)
        * smooth(145, 197, base[:, 0])
        * smooth(23, 44, base[:, 1] - base[:, 2])
    )
    color += np.maximum(gold, hair)[:, None] * (base - color)
    color += np.clip((outward - 1.07) / 0.20, 0.0, 1.0)[:, None] * [-12, -23, -19]
    n0 = np.column_stack(((v[:, 0] - 0.008) * 3.2, (v[:, 1] - 0.17) * 1.3, np.ones(len(v))))
    n0 /= np.linalg.norm(n0, axis=1, keepdims=True)
    weight = 0.04 + 0.56 * np.clip(1.0 - distance / 12, 0.0, 1.0)
    n = n0 + weight[:, None] * (n - n0)

    # A tapered upper lash with two soft outer strokes. The squint has its
    # apex toward the nose, unlike the curved smile or relaxed sleeping lid.
    def stroke(x, y, half, depth):
        nonlocal v, n, faces, color
        order = np.argsort(x)
        strips = np.column_stack([x, y - half, y + half])[order]
        line, ln, lt, _, _ = drape(o, strips)
        line[:, 2] += depth
        faces = np.vstack([faces, lt + len(v)])
        v = np.vstack([v, line])
        n = np.vstack([n, ln])
        color = np.vstack([color, np.tile([70.0, 36.0, 37.0], (len(line), 1))])

    mid = (left + right) * 0.5
    width = (right - left) * 0.436
    if style == "Squeeze":
        t = np.linspace(0, 1, 24)
        for sign in (-1, 1):
            stroke(
                mid + side * width * (0.72 - 1.29 * t),
                211 + sign * (50 * (1 - t) + 2),
                4 + 10 * t**0.48,
                0.00036,
            )
    else:

        def curve(t):
            return 218 + (-35.0 if style == "Wink" else 27.0) * (1 - t * t) - side * 10 * t

        t = np.linspace(-1.0, 1.0, 38)
        stroke(mid + width * t, curve(t), 1 + 10 * np.sqrt(np.maximum(0, 1 - t * t)), 0.00036)
        for start, rise in [(0.70, 16), (0.84, 12)]:
            k = np.linspace(0, 1, 6)
            offset = start + k * 0.118
            stroke(
                mid + side * width * offset, curve(start * side) - k * rise, 5.1 - 4.7 * k, 0.00046
            )
    # The clipped strips share edges. Welding once keeps the runtime index
    # buffer within sixteen bits and avoids visible line breaks at the joins.
    keys = np.round(np.hstack([v, n, color]), 8)
    _, keep, remap = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    faces = remap.ravel()[faces]
    # Coplanar repeats occasionally arise at the two shared lash tips.
    # Preserve the first winding. Blender's importer drops duplicates.
    _, original = np.unique(np.sort(faces, axis=1), axis=0, return_index=True)
    return v[keep], faces[np.sort(original)], color[keep], n[keep]


def mouth_patch(o, surprised=False):
    """Fit a cheek-to-chin surface through a ring of untouched skin around the mouth."""
    xs = np.linspace(381, 601, 43)
    ys = np.linspace(329, 469, 33)
    xy = np.stack(np.meshgrid(xs, ys), axis=-1).reshape(-1, 2)
    v, normal = surface_depth(o, xy, True)

    def basis(p):
        x, y = ((p - [491, 399]) / [110, 70]).T
        return np.stack(
            (x * 0 + 1, x, y, x * y, x * x, y * y, x**3, y**3, x * x * y, x * y * y), axis=1
        )

    a = basis(xy)
    x, y = a[:, 1:3].T
    r = np.hypot(x, y)
    outer = (r > 0.86) & ((np.abs(x) > 0.72) | (np.abs(y) > 0.74))
    fit = np.linalg.lstsq(a[outer], v[outer, 2], rcond=None)[0]
    # The outer edge tucks under the skin. A close fit prevents cast-shadow rims.
    edge = (np.abs(x) ** 3 + np.abs(y) ** 3) ** (1 / 3)
    m = np.clip((1.0 - edge) / 0.19, 0.0, 1.0)
    blend = np.clip((1.04 - r) / 0.18, 0.0, 1.0) * m
    v[:, 2] += np.maximum(0, (a @ fit) - v[:, 2]) * blend + 0.00060 * m - 0.00027
    v[:, 2] -= 0.068
    ns = np.stack((0.13 + 0.34 * x, -0.39 - 0.16 * y, np.ones(len(v))), axis=1)
    fade = np.clip((0.94 - edge) / 0.22, 0.0, 1.0)[:, None]
    ns = ns * fade + normal * (1.0 - fade)
    ns /= np.linalg.norm(ns, axis=1, keepdims=True)
    color = np.array([251.0, 213.0, 186.0]) + x[:, None] * [-2.0, -4.0, -4.0]
    color -= y[:, None] ** 2 * [2.0, 3.0, 3.0] + y[:, None] * [2.0, 5.0, 8.0]
    color -= x[:, None] ** 2 * [1.0, 1.0, 1.0]
    u = np.linspace(-1.0, 1.0, 25)
    xx = 488 + 36 * u
    yy = 391 + 8 * (1 - u * u)
    w = 1.5 + 3 * (1 - u * u)
    lip = np.stack([np.tile(xx, 2), np.r_[yy - w, yy + w]], axis=-1)
    line = surface_depth(o, lip)
    line[:, 2] = basis(lip) @ fit + 0.00061 - 0.068
    ln = np.tile([0.0, -0.43, 0.903], (len(line), 1))
    lip_color = np.tile([133.0, 65.0, 57.0], (len(line), 1))
    if surprised:
        # A rounded, inset "oh" with a soft lower lip and tongue highlight.
        radius = np.hypot((x + 0.02) * 4.1, (y + 0.04) * 2.25)
        amount = np.clip((1.06 - radius) / 0.16, 0, 1)[:, None]
        tongue = np.clip((y - 0.02) * 6, 0, 1)[:, None]
        interior = np.array([114.0, 43.0, 51.0]) + tongue * [118.0, 73.0, 61.0]
        interior += np.clip(1.0 - radius, 0, 1)[:, None] * [24.0, 8.0, 6.0]
        color += amount * (interior - color)
        return v, grid(len(ys), len(xs)), color, ns
    return (
        np.vstack([v, line]),
        np.vstack([grid(len(ys), len(xs)), grid(2, 25) + len(v)]),
        np.vstack([color, lip_color]),
        np.vstack([ns, ln]),
    )


class Character:
    def __init__(self, original=None):
        o = self.original = original or Original()
        o.lash = lash_influence(o)
        self.parts = []
        self.source_groups = []
        combined = np.zeros(len(o.tri), bool)
        caps = []
        for side in (-1, 1):
            wing = seam(o, side)
            assert not (combined & wing).any()
            combined |= wing
            for loop in borders(o, side, wing):
                for body in (True, False):
                    v, n, t, rgb = patch(o.vertices, loop, side, body)
                    caps.append((v, n, t, rgb, bind(v, 0 if body else side)))
            self.original_part(wing, side)
        self.original_part(~combined, 0)
        self.original_triangles = sum(len(part[-1]) for part in self.parts)
        self.original_vertices = sum(len(part[0]) for part in self.parts)
        for v, n, t, rgb, bw in caps:
            self.add(v, n, t, rgb, bw)
        for s in (-1, 1):
            for style in ("Lids", "Wink", "Squeeze"):
                name = ("Wink.L" if s > 0 else "Wink.R") if style == "Wink" else style
                self.expression(eye_patch(o, s, style), name)
        self.expression(mouth_patch(o), "Mouth")
        self.expression(mouth_patch(o, True), "Gasp")
        groups = list(zip(*self.parts))
        self.v, self.n, self.uv, self.color, self.weights, self.tri = [
            np.concatenate(values) for values in groups
        ]
        self.joints, self.influence = compact(self.weights)
        assert np.isfinite(self.v).all() and len(self.v) < 65535
        assert np.all(self.influence.sum(axis=1) == 255)
        assert self.original_triangles == 44844

    def add(self, v, n, t, rgb, bw, uv=None):
        offset = sum(len(part[0]) for part in self.parts)
        color = np.zeros((len(v), 4), "u1")
        if rgb is not None:
            color[:, :3] = np.clip(rgb, 0, 255)
            color[:, 3] = 255
        if uv is None:
            uv = np.zeros((len(v), 2))
        self.parts.append((v, n, uv, color, bw, t + offset))

    def original_part(self, selection, side):
        o = self.original
        indices, tri = np.unique(o.tri[selection], return_inverse=True)
        self.source_groups.append(indices)
        v = o.positions[indices]
        w = bind(v, side)
        if side == 0:
            t = o.lash[indices]
            w *= 1 - t[:, None]
            w[:, INDEX["Lash.L"]] += t * (v[:, 0] > 0)
            w[:, INDEX["Lash.R"]] += t * (v[:, 0] <= 0)
        self.add(v, o.normals[indices], tri.reshape(-1, 3), None, w, o.uv[indices])

    def expression(self, data, joint):
        v, t, rgb = data[:3]
        n = np.column_stack(((v[:, 0] - 0.008) * 3.2, (v[:, 1] - 0.17) * 1.3, np.ones(len(v))))
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        if len(data) > 3:
            n = data[3]
            n /= np.linalg.norm(n, axis=1, keepdims=True)
        w = np.zeros((len(v), COUNT))
        w[:, INDEX[joint]] = 1
        self.add(v, n, t, rgb, w)

    def skin(self, matrices):
        mix = np.sum(matrices[self.joints] * (self.influence / 255.0)[:, :, None, None], axis=1)
        return np.einsum("nij,nj->ni", mix[:, :, :3], self.v) + mix[:, :, 3], np.einsum(
            "nij,nj->ni", mix[:, :, :3], self.n
        )
