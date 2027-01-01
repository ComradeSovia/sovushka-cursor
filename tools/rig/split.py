"""Find the sewn seams from the original mesh, then close the undersides of both sleeves."""

from collections import deque, defaultdict
import numpy as np


class Cut:
    def __init__(self, n):
        self.adj = [[] for _ in range(n + 2)]
        self.source = n
        self.sink = n + 1

    def link(self, a, b, w, both=False):
        i = len(self.adj[a])
        self.adj[a].append([b, len(self.adj[b]), w])
        self.adj[b].append([a, i, w if both else 0.0])

    def solve(self):
        def push(a, f):
            if a == self.sink:
                return f
            while it[a] < len(adj[a]):
                edge = adj[a][it[a]]
                b, j, w = edge
                if w > 1e-8 and depth[b] == depth[a] + 1:
                    sent = push(b, min(w, f))
                    if sent > 0:
                        edge[2] -= sent
                        adj[b][j][2] += sent
                        return sent
                it[a] += 1
            return 0.0

        adj = self.adj
        while True:
            depth = [-1] * len(adj)
            depth[self.source] = 0
            q = deque([self.source])
            while q:
                a = q.popleft()
                for b, j, w in adj[a]:
                    if w > 1e-8 and depth[b] == -1:
                        depth[b] = depth[a] + 1
                        q.append(b)
            if depth[self.sink] < 0:
                return np.array(depth[: self.source]) >= 0
            it = [0] * len(adj)
            while push(self.source, 1e9) > 0:
                pass


def seam(o, sign):
    v = o.vertices
    faces = o.faces
    corners = v[faces]
    ctr = corners.mean(1)
    n = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    n /= np.linalg.norm(n, axis=1)[:, None]

    def distance(p):
        x, y, z = p.T
        # The left satchel and diagonal strap sit proud of the tunic.
        seam_x = np.interp(
            y,
            [-0.30, -0.207, -0.181, -0.145, -0.092, -0.041, -0.015, 0.008],
            [0.107, 0.105, 0.112, 0.105, 0.083, 0.07, 0.066, 0.062]
            if sign > 0
            else [0.108, 0.1, 0.108, 0.099, 0.077, 0.061, 0.058, 0.054],
        )
        if sign > 0:
            seam_x += np.clip((z - 0.073) * 1.6, 0, 0.074)
        return np.minimum(sign * x - seam_x, 0.000 - y)

    d = distance(ctr)
    near = np.nonzero(abs(d) < 0.029)[0]
    graph = Cut(len(near))
    shared = defaultdict(list)
    for k, j in enumerate(near):
        a, b, c = map(int, faces[j])
        for pair in ((a, b), (b, c), (c, a)):
            shared[tuple(sorted(pair))].append((k, j))
        if abs(d[j]) > 0.022:
            graph.link(graph.source, k, 1e6) if d[j] > 0 else graph.link(k, graph.sink, 1e6)
        else:
            cost = 0.16 * (abs(d[j]) / 0.013) ** 1.5
            graph.link(graph.source, k, cost) if d[j] > 0 else graph.link(k, graph.sink, cost)
    for (a, b), entries in shared.items():
        if len(entries) != 2:
            continue
        (i, j), (k, l) = entries
        length = np.linalg.norm(v[a] - v[b])
        deviation = abs((d[j] + d[l]) * 0.5)
        concave = np.dot(ctr[l] - ctr[j], n[j]) > 0.0
        angle = np.clip(np.dot(n[j], n[l]), -1.0, 1.0)
        factor = max(0.095, (1 + angle) * 0.46) ** 3 if concave else 1.4
        graph.link(i, k, length * 100 * (factor + 0.025 + 2 * (deviation / 0.016) ** 2), True)
    result = d > 0.0
    result[near] = graph.solve()
    return result


def borders(o, sign, mask):
    # Directed half edges retaining the original winding.
    free = set()
    for a, b, c in o.faces[mask]:
        for i, j in ((a, b), (b, c), (c, a)):
            if (j, i) in free:
                free.remove((j, i))
            else:
                free.add((i, j))
    edge = dict(free)
    assert len(edge) == len(free), "branch in shoulder seam"
    rings = []
    while edge:
        i = min(edge)
        ring = [i]
        while True:
            j = edge.pop(ring[-1])
            if j == i:
                break
            ring.append(j)
        rings.append(ring)
    return sorted(rings, key=len, reverse=True)


def patch(v, ring, sign, body):
    """Fill a cut with a smooth disk whose boundary exactly matches the source."""
    # The sleeve boundary faces opposite the winding on the body.
    boundary = v[ring if body else ring[::-1]]
    n = len(boundary)
    assert n > 8
    # A sequence of concentric rings, progressively reducing in resolution.
    triangles = []
    k = 0
    m = n
    while m > 7:
        h = max(4, m - 8)
        i = j = 0
        while i < m or j < h:
            a = k + (i % m)
            b = k + m + j % h
            if (i + 1) * h <= (j + 1) * m:
                triangles.append([a, k + (i + 1) % m, b])
                i += 1
            else:
                triangles.append([a, k + m + (j + 1) % h, b])
                j += 1
        k += m
        m = h
    for i in range(m):
        triangles.append([k + i, k + (i + 1) % m, k + m])
    total = k + m + 1
    tri = np.array(triangles, dtype="i4")
    edges = np.vstack([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
    adj = np.zeros((total, total))
    adj[edges[:, 0], edges[:, 1]] = adj[edges[:, 1], edges[:, 0]] = 1
    lap = np.diag(adj.sum(1)) - adj
    inside = np.linalg.solve(lap[n:, n:], -lap[n:, :n] @ boundary)
    points = np.concatenate([boundary, inside])
    # Round off the fresh surface slightly, especially beneath the bag.
    bulge = np.linalg.solve(lap[n:, n:], np.ones(len(inside)))
    points[n:, 0] += sign * (0.004 if body else -0.006) * bulge / max(bulge)
    a, b, c = points[tri].transpose(1, 0, 2)
    normals = np.zeros_like(points)
    for j in range(3):
        np.add.at(normals, tri[:, j], np.cross(b - a, c - a))
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-10)
    r = np.clip((-points[:, 1] - 0.069) / 0.11, 0.0, 1.0) if not body else np.zeros(len(points))
    coat = np.array([239, 204, 173]) if not body else np.array([239, 210, 182])
    rgb = coat + (np.array([164, 110, 81]) - coat) * r[:, None]
    if sign == 1 and body:
        leather = np.clip((-points[:, 1] - 0.098) / 0.024, 0, 1)[:, None]
        rgb = rgb * (1 - leather) + leather * np.array([127.0, 79.0, 53.0])
    return points, normals, tri, rgb
