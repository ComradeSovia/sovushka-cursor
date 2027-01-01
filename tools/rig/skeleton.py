"""Rest pivots and inverse binds in the front-facing Y-up coordinate system."""

import numpy as np

# Joint name, parent, pivot. Left and right use the wearer's anatomy.
BONES = [
    ("Root", None, (0.0, -0.50, 0.064)),
    ("Hips", "Root", (0.003, -0.176, 0.068)),
    ("Spine", "Hips", (0.003, -0.105, 0.061)),
    ("Neck", "Spine", (0.004, 0.025, 0.060)),
    ("Head", "Neck", (0.005, 0.054, 0.058)),
    ("Satchel", "Spine", (0.057, -0.102, 0.125)),
    ("Kerchief", "Spine", (0.004, 0.016, -0.009)),
    ("Ribbon", "Head", (0.197, 0.291, 0.037)),
]
for side, s in [("R", -1), ("L", 1)]:
    tag = "." + side
    BONES.extend(
        [
            ("Wing" + tag, "Spine", (0.005 + s * 0.071, -0.014, 0.055 - s * 0.016)),
            ("Elbow" + tag, "Wing" + tag, (0.004 + s * 0.153, -0.150, 0.045 - s * 0.026)),
            ("Primaries" + tag, "Elbow" + tag, (0.004 + s * 0.211, -0.257, 0.015 - s * 0.036)),
            ("Thigh" + tag, "Hips", (0.003 + s * 0.043, -0.195, 0.078)),
            ("Knee" + tag, "Thigh" + tag, (0.003 + s * 0.046, -0.279, 0.074)),
            ("Shin" + tag, "Thigh" + tag, (0.003 + s * 0.046, -0.279, 0.074)),
            ("Boot" + tag, "Shin" + tag, (0.003 + s * 0.046, -0.388, 0.062)),
            ("Scarf" + tag, "Spine", (0.007 + s * 0.012, 0.014, 0.134 - s * 0.004)),
            ("Tuft" + tag, "Head", (0.176 * s, 0.352, -0.034)),
            ("Gaze" + tag, "Head", (0.005 + s * 0.062, 0.172, 0.158 - s * 0.011)),
        ]
    )
BONES.extend(
    [
        ("Lash.R", "Head", (-0.057, 0.19, 0.16)),
        ("Lash.L", "Head", (0.067, 0.19, 0.147)),
        ("Lids", "Head", (0.006, 0.175, 0.157)),
        ("Wink.R", "Head", (-0.057, 0.175, 0.160)),
        ("Mouth", "Head", (0.006, 0.110, 0.165)),
        ("Wink.L", "Head", (0.067, 0.175, 0.147)),
        ("Gasp", "Head", (0.006, 0.110, 0.165)),
        ("Squeeze", "Head", (0.006, 0.175, 0.157)),
    ]
)
INDEX = {b[0]: i for i, b in enumerate(BONES)}
EXPRESSIONS = [
    (b[0], 0.068 if b[0] in ("Mouth", "Gasp") else 0.038) for b in BONES[INDEX["Lids"] :]
]
# The raised open-eye lashes tuck into the face when either lid closes.
LASHES = [
    ("Lash.R", 1 | 2 | 32, np.array([0.003, -0.0008, -0.003])),
    ("Lash.L", 1 | 8 | 32, np.array([-0.003, -0.0008, -0.003])),
]


def snap_expression(m, mask):
    """Apply stepped face keys in head space after the rest of the pose blends."""
    head = m[INDEX["Head"]]
    for name, bits, shift in LASHES:
        j = INDEX[name]
        m[j] = head
        if mask & bits:
            m[j, :, 3] += head[:, :3] @ shift
    for bit, (name, z) in enumerate(EXPRESSIONS):
        j = INDEX[name]
        m[j] = head
        if mask & (1 << bit):
            m[j, :, 3] += head[:, 2] * z


PARENTS = np.array([INDEX[p] if p else -1 for _, p, _ in BONES])
REST = np.array([r for _, _, r in BONES], dtype=float)
LOCAL = REST.copy()
LOCAL[1:] -= REST[PARENTS[1:]]
COUNT = len(BONES)
# Fit the requested 2.30-head standing silhouette without editing the Tripo
# vertices. Both scales are uniform, so the face and costume keep their shape.
SCALE = np.ones(COUNT)
SCALE[INDEX["Root"]] = 0.933
SCALE[INDEX["Head"]] = 1.16


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def bind(points, group):
    x, y, z = points.T
    weights = np.zeros((len(points), COUNT))

    def mix(name, amount):
        t = np.clip(np.broadcast_to(amount, (len(points),)), 0.0, 1.0)
        weights[:] *= 1.0 - t[:, None]
        weights[:, INDEX[name]] += t

    mix("Hips", 1)
    mix("Spine", smooth(-0.175, -0.06, y))
    if group:
        side = ".L" if group == 1 else ".R"
        far = np.abs(x - 0.004)
        t = (-y - 0.012) * 0.889 + (far - 0.070) * 0.46
        # The top of each sleeve remains stitched to the collar.
        mix("Wing" + side, smooth(-0.012, 0.052, t) * smooth(0.006, -0.039, y))
        mix("Elbow" + side, smooth(0.091, 0.211, t))
        mix("Primaries" + side, smooth(0.222, 0.327, t))
        return weights

    leg_area = (
        smooth(-0.184, -0.231, y)
        * smooth(0.100, 0.081, np.abs(x - 0.003))
        * smooth(0.008, 0.04, z)
        * smooth(0.15, 0.107, z + np.minimum(y + 0.30, 0))
        * smooth(0.001, 0.016, np.abs(x - 0.003))
    )
    for sign, side in [(-1, ".R"), (1, ".L")]:
        leg = np.maximum(leg_area, smooth(-0.219, -0.246, y)) * ((x - 0.003) * sign > 0.0)
        mix("Thigh" + side, leg)
        mix("Knee" + side, smooth(-0.233, -0.28, y) * leg)
        mix("Shin" + side, smooth(-0.28, -0.324, y) * leg)
        mix("Boot" + side, smooth(-0.342, -0.381, y) * leg)
    # Never let the bag inherit a leg or wing transform.
    bag = (
        smooth(0.018, 0.049, x)
        * smooth(-0.085, -0.123, y)
        * smooth(-0.225, -0.189, y)
        * smooth(0.087, 0.121, z)
    )
    mix("Satchel", bag)
    mix("Kerchief", smooth(0.012, -0.01, z) * smooth(0.014, -0.02, y) * smooth(-0.052, -0.026, y))
    for s, side in [(-1, ".R"), (1, ".L")]:
        scarf = (
            smooth(0.011, -0.038, y)
            * smooth(-0.094, -0.067, y)
            * smooth(0.122, 0.144, z + s * 0.014)
        )
        mix("Scarf" + side, scarf * smooth(0.0, 0.015, s * (x - 0.008)))
    mix("Neck", smooth(0.014, 0.055, y))
    mix(
        "Head",
        np.maximum(
            smooth(0.036, 0.073, y), smooth(0.062, 0.103, np.abs(x)) * smooth(0.032, 0.052, y)
        ),
    )
    mix(
        "Ribbon",
        smooth(0.194, 0.241, x)
        * smooth(0.296, 0.22, y)
        * smooth(0.164, 0.201, y)
        * smooth(0.041, 0.002, z),
    )
    for s, side in [(-1, ".R"), (1, ".L")]:
        ear = smooth(0.30, 0.427, y) * smooth(0.116, 0.191, x * s) * smooth(0.074, -0.028, z)
        mix("Tuft" + side, ear)
        iris = np.hypot((x - 0.005 - s * 0.062) / 0.047, (y - 0.172) / 0.044)
        mix(
            "Gaze" + side,
            smooth(1.05, 0.34, iris) * smooth(0.108, 0.131, z) * smooth(0.182, 0.174, z),
        )
    return weights


def compact(weights):
    j = np.argsort(-weights, axis=1, kind="stable")[:, :4]
    w = np.take_along_axis(weights, j, axis=1)
    w /= np.maximum(1e-10, w.sum(1, keepdims=True))
    b = np.rint(w * 255).astype("i4")
    b[:, 0] += 255 - b.sum(1)
    assert b.min() >= 0 and b.max() <= 255
    j[b == 0] = 0  # Zero unused joint slots as required by glTF consumers.
    return j.astype("u1"), b.astype("u1")


def quat_xyz(angles):
    half = np.deg2rad(angles) * 0.5
    x, y, z = np.moveaxis(np.sin(half), -1, 0)
    a, b, c = np.moveaxis(np.cos(half), -1, 0)
    return np.stack(
        (
            x * b * c - a * y * z,
            a * y * c + x * b * z,
            a * b * z - x * y * c,
            a * b * c + x * y * z,
        ),
        axis=-1,
    )


def rotation(q):
    x, y, z, w = np.moveaxis(q, -1, 0)
    return np.stack(
        (
            1 - 2 * y * y - 2 * z * z,
            2 * x * y - 2 * w * z,
            2 * x * z + 2 * w * y,
            2 * x * y + 2 * w * z,
            1 - 2 * x * x - 2 * z * z,
            2 * y * z - 2 * w * x,
            2 * x * z - 2 * w * y,
            2 * y * z + 2 * w * x,
            1 - 2 * x * x - 2 * y * y,
        ),
        axis=-1,
    ).reshape(q.shape[:-1] + (3, 3))


def deform(rotations, offsets):
    # All runtime samples and the GLB have identical inverse binds.
    mat = rotation(rotations) * SCALE[:, None, None]
    origins = LOCAL + offsets
    for i in range(1, COUNT):
        parent = PARENTS[i]
        origins[..., i, :] = origins[..., parent, :] + np.einsum(
            "...ij,...j->...i", mat[..., parent, :, :], origins[..., i, :]
        )
        mat[..., i, :, :] = mat[..., parent, :, :] @ mat[..., i, :, :]
    delta = origins - np.einsum("...kij,kj->...ki", mat, REST)
    return np.concatenate([mat, delta[..., None]], axis=-1)
