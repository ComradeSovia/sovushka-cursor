"""Deterministic steering measurements using the shipping Rust controller.

Each case is a virtual display clock, with no GUI, real input or wall-time
latency. Rows contain logical points, seconds, and raw projected boot/wing data.
"""

import json
from pathlib import Path
import math
import subprocess

ROOT = Path("reports")
START = (230, 430)
GOAL = (830, 430)
SIZE = 96
NAMES = [v[0] for v in json.loads(Path("art/rigged/rig.json").read_text())["tracks"]]


def trace(rows):
    args = ["cargo", "run", "--offline", "--quiet", "--release", "--example", "trace"]
    raw = "".join(" ".join(map(str, row)) + "\n" for row in rows)
    run = subprocess.run(args, input=raw, check=True, capture_output=True, text=True)
    parsed = [json.loads(line) for line in run.stdout.splitlines()]
    assert len(parsed) == len(rows)
    return parsed


SIN = 1 / math.sqrt(3)
COS = math.sqrt(2 / 3)


def boots(frame, h=SIZE):
    return [frame[0] + h * 0.75, frame[1] + h * (0.75 + COS * .5)]


def floor_dist(a, b):
    return math.hypot(a[0]-b[0],(a[1]-b[1])/SIN)


def contact(f, kind, size):
    side = f[9]
    x,y,z = (-.71*side,.28,-.64) if kind==1 else (-.355*side,.83,-.4)
    k = f[30] / size / math.hypot(x,y,z)
    return (f[11][0]+k*x, f[11][1]+k*(SIN*z-COS*y))


def single(hz, kind=0, size=SIZE, close=False):
    goal=(START[0]+1.4*size, START[1]) if close else GOAL
    events = [[0, 105, *START, size, 1440, 900]]
    for i in range(hz * 3 + 1):
        code = kind if not i else 2 if kind == 1 and i == 1 else -1
        events.append([4 + i / hz, code, *goal, size, 1440, 900])
    first, *frames = trace(events)
    initial = boots(first, size)
    assert math.dist(initial, boots(frames[0], size)) < 1e-6
    assert all(f[19:23] == [*goal, *goal] for f in frames)
    expected = ("Slide" if close else "Blink") if kind else "Run"
    assert NAMES[frames[0][4]] == expected
    assert all(NAMES[f[4]] not in ("Hop","Glide") for f in frames)
    assert frames[0][15] == 1 and frames[-1][15] == 0
    radius=first[30]
    floor=(goal[0], goal[1]+COS*radius)
    dock=(floor[0]-.208*size-.69*radius, floor[1]-SIN*(.123*size+.70*radius))
    dist = [floor_dist(boots(f, size), dock) for f in frames]

    def at(predicate):
        return round(next(i / hz for i, f in enumerate(frames) if predicate(i, f)), 6)

    result = {
        "sim_hz": hz,
        "start_action": expected,
        "destination": goal,
        "height_pt": size,
        "hotspot_max_error_pt": max(math.dist(f[19:21], goal) for f in frames),
        "body_jump_on_input_pt": math.dist(initial, boots(frames[0], size)),
        "initial_gap_pt": round(dist[0], 3),
        "gap_at_250ms_pt": round(dist[round(hz * 0.25)], 3),
        "gap_at_500ms_pt": round(dist[round(hz * 0.5)], 3),
        "turn_and_90pct_travel_s": at(lambda i, f: dist[i] - dist[-1] < 0.1 * (dist[0] - dist[-1])),
        "settled_s": at(lambda i, f: not f[15] and i > 1),
        "final_gap_pt": round(dist[-1], 3),
        "peak_speed_pt_per_s": round(
            max(floor_dist(boots(a, size), boots(b, size)) * hz for a, b in zip(frames, frames[1:])),
            3,
        ),
    }
    assert dist[-1] < size * 0.0091, (dist[-1], size)
    if expected=="Blink":
        assert all(min(abs(d-dist[0]),d)<1e-5 for d in dist)
        result["jump_s"] = at(lambda i,f: dist[i] < .001)
        result["peak_echo_alpha"]=max(f[31][3] for f in frames)
        del result["peak_speed_pt_per_s"]
    elif expected=="Slide":
        assert all(a>=b-.001 for a,b in zip(dist,dist[1:]))
        result["slide_braked_s"]=at(lambda i,f:dist[i]<.01)
    if kind:
        action = "Kick" if kind == 1 else "Tap"
        limb = next(f[9] for f in frames if NAMES[f[4]] == action)
        tip = (23 if kind == 1 else 12) + int(limb < 0)
        result["action"] = action
        result["side"] = "L" if limb > 0 else "R"
        result["first_strike_s"] = at(lambda i, f: NAMES[f[4]] == action)
        errors = [
            math.dist(contact(f,kind,size), f[tip]) * size if NAMES[f[4]] == action and f[9] == limb else math.inf
            for f in frames
        ]
        result["first_projected_contact_s"] = at(lambda i, f: errors[i] < 0.01)
        result["closest_error_pt"] = min(errors)
    return result


def redirect(hz=120):
    rows = [[0, 105, 230, 430, SIZE, 1440, 900]]
    change = int(hz * 0.50)
    for i in range(hz * 3):
        event = 0 if i in (0, change) else -1
        x, y = (1140, 470) if i < change else (108, 360)
        rows.append([2 + i / hz, event, x, y, SIZE, 1440, 900])
    frames = trace(rows)[1:]
    reaim = frames[change:]
    assert reaim[0][19:21] == [108, 360]
    x = boots(reaim[0])[0]
    assert reaim[0][14][0] > 0
    flip = next(i for i, row in enumerate(reaim) if row[14][0] < -0.05)
    assert 0 < flip < hz * 0.45
    assert math.dist(boots(frames[-1]), [108, 360]) < 0.31 * SIZE
    return {
        "sim_hz": hz,
        "braking_distance_x_pt": round(max(boots(r)[0] for r in reaim) - x, 3),
        "velocity_reversed_s": round(flip / hz, 6),
        "largest_frame_step_pt": round(
            max(math.dist(boots(a), boots(b)) for a, b in zip(frames, frames[1:])), 3
        ),
    }


def distance_response(lengths, hz=120):
    rows = []
    count = int(hz * 1.8)
    for dx in lengths:
        rows.append([0, 105, *START, SIZE, 4600, 900])
        for i in range(count):
            rows.append([1 + i / hz, 0 if i == 0 else -1, START[0] + dx, START[1], SIZE, 4600, 900])
    frames = trace(rows)
    data = []
    for i, dx in enumerate(lengths):
        start = i * (count + 1) + 1
        group = frames[start : start + count]
        peak = max(floor_dist(boots(a), boots(b)) * hz for a, b in zip(group, group[1:]))
        assert 0 < peak <= SIZE*3.24+.001
        assert not data or peak >= data[-1]["peak_speed_pt_per_s"] - 0.001
        data.append({"target_offset_pt": dx, "peak_speed_pt_per_s": round(peak, 3)})
    return data


def turns(hz=120):
    # First impulse, a stream of same-sign deltas, then a reversal at full speed.
    rows = [[0, 105, 650, 435, SIZE, 1440, 900]]
    for i in range(5 * hz):
        event = 4 if i < 2 * hz else 7 if i < 3 * hz else -1
        rows.append([1 + i / hz, event, 650, 435, SIZE, 1440, 900])
    frames = trace(rows)[1:]
    clips = []
    for f in frames:
        c = NAMES[f[4]]
        if not clips or c != clips[-1]:
            clips.append(c)
    assert clips[:3] == ["Curl", "Roll", "Rise"] and "Curl" not in clips[1:]
    rolling = [f for f in frames if NAMES[f[4]] == "Roll"]
    assert all(f[9] == 1 and f[19:21] == [650, 435] for f in rolling)
    assert all(f[8][2] > 0.999 for f in rolling)
    first_rise = next(i for i, f in enumerate(frames) if NAMES[f[4]] == "Rise")
    assert 3 * hz <= first_rise < 4 * hz
    return {
        "input_hz": hz,
        "deltas": 3 * hz,
        "phase_order": clips,
        "lying_samples": len(rolling),
        "recovery_started_after_last_delta_s": round((first_rise - 3 * hz + 1) / hz, 6),
        "hotspot_max_error_pt": max(math.dist(f[19:21], [650, 435]) for f in frames),
        "largest_frame_step_pt": round(
            max(math.dist(boots(a), boots(b)) for a, b in zip(frames, frames[1:])), 4
        ),
    }


def single_turn(hz, direction):
    """Sample impulse, floor contact, stillness and recovery on display ticks."""
    where = [650, 435, SIZE, 1440, 900]
    rows = [[0, 105, *where], [0.010, 1, *where], [0.040, 2, *where]]
    rows += [[0.10 + i / hz, direction if i == 0 else -1, *where] for i in range(2 * hz)]
    _, _, kick, *poses = trace(rows)
    assert NAMES[kick[4]] == "Kick" and NAMES[poses[0][4]] == "Curl"
    assert all(p[19:23] == [650, 435, 650, 435] for p in poses)
    labels = [NAMES[p[4]] for p in poses]
    roll = labels.index("Roll")
    pause = next(i for i, p in enumerate(poses) if labels[i] == "Roll" and not p[15])
    rise = labels.index("Rise")
    finish = next(i for i in range(rise, len(poses)) if labels[i] != "Rise")
    assert set(labels[:roll]) == {"Curl"} and set(labels[roll:rise]) == {"Roll"}
    assert all(p[15] for p in poses[:pause])
    still = poses[pause]
    for i, p in enumerate(poses[pause:rise], start=pause):
        assert p[15] == 0 and p[0:2] == still[0:2] and p[8:11] == still[8:11]
        # Forced diagnostic samples keep integrating the damped camera.
        # The real presenter has no intervening pose deadline.
        assert math.dist(p[7], still[7]) < 1e-5
        assert abs(i / hz + p[2] - 1.26) < 1e-5
    stamps = [i / hz for i in (roll, pause, rise, finish)]
    for actual, expected in zip(stamps, (0.12, 0.76, 1.26, 1.66)):
        assert -1e-7 <= actual - expected <= 1 / hz + 1e-7
    return {
        "sim_hz": hz,
        "direction": "positive" if direction == 4 else "negative",
        "preempted": NAMES[kick[4]],
        "first_frame": labels[0],
        "roll_s": round(stamps[0], 6),
        "pause_s": round(stamps[1], 6),
        "still_s": round((rise - pause) / hz, 6),
        "rise_s": round(stamps[2], 6),
        "upright_s": round(stamps[3], 6),
    }


def gesture(speed, hz=120):
    frames = trace(
        [[0, 105, 2800, 460, SIZE, 4600, 910]]
        + [
            [i / hz, 0, 2800 - i * speed / hz, 460, SIZE, 4600, 910]
            for i in range(1, int(hz * 1.25) + 1)
        ]
    )
    actions = [NAMES[row[4]] for row in frames[1:]]
    counts = {key: actions.count(key) for key in NAMES if key in actions}
    return {"pt_per_s": speed, "samples_by_action": counts}


if __name__ == "__main__":
    runs = [single(hz) for hz in [30, 60, 90, 120, 144, 240]]
    times = [r["settled_s"] for r in runs]
    assert max(times) - min(times) < 0.04
    output = {
        "kind": "simulation",
        "units": "projected points for input, ground points to the stopping stance, seconds",
        "from": START,
        "to": GOAL,
        "single_move": runs,
        "redirect": redirect(),
        "distance_response": distance_response([112, 180, 270, 400, 600, 900, 1350, 2100, 3400]),
        "rolling": turns(),
        "single_turn": [single_turn(hz, d) for hz in (30, 60, 90, 120, 144, 240) for d in (4, 7)],
        "orders": [single(120, kind, size, close) for close in (True,False) for size in (48, 96, 160) for kind in (1, 3)],
        "continuous": [gesture(speed) for speed in [18, 42, 80, 150, 240, 480, 1000, 1900]],
    }
    ROOT.mkdir(exist_ok=True)
    (ROOT / "pursuit.json").write_text(json.dumps(output, indent=2) + "\n")
    print(
        "PASS: fixed goal, 6 refresh rates, 6 slides, 6 warps, 360 wheel deltas, 12 single rolls, 9 distances, reversal and 8 tracking speeds."
    )
    print(runs[3])
    print(output["redirect"])
