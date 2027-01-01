"""Print comparable timing tables without conflating native and Wine counters."""
import argparse
import csv
from pathlib import Path
from statistics import median

from metrics import rows as mac_rows

SCENES = ("sleep", "move", "click", "drag")
ACTS = ("Proud", "Whew", "Stalk", "Grumble", "Hello", "Letter", "Nap")
CHAPTERS = (120, 150, 110, 115, 125, 194, 186)


def read(path):
    with path.open(newline="") as src:
        return list(csv.DictReader(src))


def quantiles(row, prefix):
    if not int(row["samples"]):
        return "—"
    data = [float(row[f"{prefix}p{q}_ms"]) for q in (50, 95, 99)]
    assert 0 <= data[0] <= data[1] <= data[2]
    return " / ".join(f"{n:.3f}" for n in data)


def table(header, records):
    print("| " + " | ".join(header) + " |")
    print("|" + " --- |" * len(header))
    for row in records:
        assert len(row) == len(header)
        print("| " + " | ".join(str(item) for item in row) + " |")
    print()


def poses(path):
    records = read(path)
    assert len(records) == sum(CHAPTERS)
    summary = []
    for i, (name, count) in enumerate(zip(ACTS, CHAPTERS), start=1):
        segment = [r for r in records if int(r["chapter"]) == i]
        assert [int(r["frame"]) for r in segment] == list(range(count))
        areas = [float(r["mask_iou"]) for r in segment]
        gaps = [float(r["centroid_gap_px"]) for r in segment]
        assert min(areas) >= 0.95 and max(gaps) <= 3.0
        summary.append([name, count, f"{median(areas):.2%}", f"{min(areas):.2%}", f"{max(gaps):.3f}"])
    table(["Scene", "Frames", "Median IoU", "Minimum IoU", "Max center gap (px)"], summary)


def gestures(path):
    records = read(path)
    assert len(records) == 840
    data = []
    for chapter, (frames, presses, moves) in enumerate(
        [(179, 3, 0), (260, 1, 96), (232, 0, 2), (169, 0, 1)], start=1
    ):
        segment = [r for r in records if int(r["chapter"]) == chapter]
        assert [int(r["frame"]) for r in segment] == list(range(frames))
        events = [int(r["kind"]) for r in segment]
        assert [e for e in events if e in (1, 2)] == [1, 2] * presses
        assert events.count(0) == moves
        assert events[0] == 5 and events.count(5) == 1
        trigger = max(i for i, k in enumerate(events) if k >= 0)
        acting = [i for i, r in enumerate(segment) if int(r["act"]) != 0]
        assert acting and acting[0] > trigger
        assert acting == list(range(acting[0], acting[-1] + 1))
        assert all(int(segment[i]["act"]) == chapter for i in acting)
        assert all(180 <= int(segment[i]["cell"]) < 324 for i in acting)
        masks = {int(segment[i]["face"]) for i in acting}
        assert len(masks) >= 3
        minimum = min(float(r["mask_iou"]) for r in segment)
        gap = max(float(r["centroid_gap_px"]) for r in segment)
        assert minimum >= 0.95 and gap <= 3.0
        elapsed = int(segment[acting[0]]["time_ms"]) - int(segment[trigger]["time_ms"])
        data.append([ACTS[chapter - 1], frames, presses, moves, elapsed, len(acting), len(masks),
                     f"{minimum:.2%}", f"{gap:.3f}"])
    table(
        ["Reaction", "Frames", "Presses", "Moves", "After last input (ms)", "Acting frames", "Face masks",
         "Minimum IoU", "Max center gap (px)"],
        data,
    )


def mac(base):
    data = [(backend, i, r) for backend, i, r in mac_rows(base) if 1 <= i <= 4]
    assert len(data) == 8
    for _, mode, row in data:
        if mode == 1:
            for field in ("positions", "hotspot_positions", "frames", "timer_callbacks", "samples"):
                assert int(row[field]) == 0
    table(
        ["Path", "Scene", "Seconds", "Hz in", "Inputs", "Start ms", "CPU %", "Private MiB", "Footprint MiB"],
        ([b, SCENES[i - 1], r["seconds"], (0, 120, 20, 120)[i - 1],
          r["inputs"], r["cold_ms"], r["cpu_percent"], r["private_resident_MiB"], r["footprint_MiB"]]
         for b, i, r in data),
    )
    table(
        ["Path", "Scene", "Body moves", "Pin moves", "Repaints", "Timer calls", "Interrupt wakes", "Samples"],
        ([b, SCENES[i - 1], r["positions"], r["hotspot_positions"], r["frames"],
          r["timer_callbacks"], r["interrupt_wakeups"], r["samples"]] for b, i, r in data),
    )
    table(
        ["Path", "Scene", "Receipt to submit (ms)", "Submit work (ms)"],
        ([b, SCENES[i - 1], quantiles(r, ""), quantiles(r, "submit_")] for b, i, r in data),
    )


def windows(base):
    data = []
    modes = ["mesh", "baked", "ball"]
    modes.extend(m for m in ("baked-ball", "ball-repeat") if (base / f"{m}.csv").exists())
    for mode in modes:
        records = read(base / f"{mode}.csv")
        assert tuple(r["scene"] for r in records) == SCENES
        for r in records:
            assert r["received"] == r["sent"]
            assert float(r["wall_s"]) >= 59.9
            assert r["height"] == "48"
            data.append((mode, r["scene"], r))
    memory = base / "host-memory.csv"
    peak = {}
    if memory.is_file():
        peak = {(r["mode"], r["scene"]): f'{float(r["host_footprint_peak_mib"]):.1f}' for r in read(memory)}
    table(
        ["Path", "Scene", "Seconds", "Hz in", "Inputs", "Edges", "Merged", "Start ms",
         "Thread %", "Process %", "Private MiB", "Host MiB"],
        ([b, s, r["wall_s"], r["input_hz"], r["received"], r["edges"], r["coalesced"],
          r["init_to_first_submit_ms"], r["main_thread_cpu_pct"], r["process_cpu_pct"],
          r["sampled_peak_private_mib"] or "—", peak.get((b, s), "—")] for b, s, r in data),
    )
    table(
        ["Path", "Scene", "Frames", "Paints", "Uploads", "Moves only", "Wait returns", "Timers", "Samples"],
        ([b, s, r["frames"], r["layer_paints"], r["uploads"], r["position_only"],
          r["wait_returns"], r["animation_timer_returns"], r["samples"]] for b, s, r in data),
    )
    table(
        ["Path", "Scene", "Receipt to submit (ms)", "Submit work (ms)", "Post to submit (ms)"],
        ([b, s, quantiles(r, "input_"), quantiles(r, "work_"), quantiles(r, "post_")]
         for b, s, r in data),
    )


def click_history(base):
    history = [
        ("initial-windows", "Initial"),
        ("before-release-reuse", "Shared transforms"),
        ("windows", "Reused frame on release"),
    ]
    if not all((base / name / "ball.csv").is_file() for name, _ in history):
        return
    print("## Windows x64 · click comparisons under Wine\n")
    print("These are separate 60-second runs. The last row of each group is the shipped version. "
          "Different desktop load can affect each run.\n")
    data = []
    for mode in ("mesh", "baked", "ball"):
        for folder, title in history:
            row = read(base / folder / f"{mode}.csv")[2]
            assert row["scene"] == "click"
            assert row["sent"] == row["received"] == row["edges"] == "1440"
            data.append([
                mode, title, row["edges"], row["samples"], row["layer_paints"], row["uploads"],
                row["process_cpu_pct"], quantiles(row, "input_"), quantiles(row, "work_"),
            ])
    table(
        ["Path", "Build", "Edges", "Samples", "Paints", "Uploads", "CPU %",
         "Receipt to submit (ms)", "Submit work (ms)"], data,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", nargs="?", type=Path, default=Path("reports/0.9.0"))
    parser.add_argument("--only", choices=("mac", "windows", "poses", "gestures"))
    args = parser.parse_args()
    if args.only in (None, "mac"):
        print("## macOS · synthetic input on Apple silicon\n")
        mac(args.base)
    if args.only in (None, "windows"):
        print("## Windows x64 · synthetic input under Wine\n")
        windows(args.base / "windows")
        click_history(args.base)
    if args.only in (None, "poses"):
        print("## Independent renderer comparison\n")
        poses(args.base / "pose-comparison.csv")
    if args.only == "gestures" or (args.only is None and (args.base / "gesture-comparison.csv").is_file()):
        print("## Desktop input replay\n")
        gestures(args.base / "gesture-comparison.csv")


if __name__ == "__main__":
    main()
