"""Validate a collected synthetic Windows fixture and summarize host memory."""
import csv
from pathlib import Path
import sys

SCENES = ("sleep", "move", "click", "drag")
COUNT = (0, 60_000, 1_440, 60_000)
EDGES = (0, 0, 1_440, 2)


def read(path):
    with path.open(newline="") as src:
        return list(csv.DictReader(src))


def verify(folder, pair=False):
    host_summary = []
    base = ["mesh", "baked"]
    extra = ["baked-ball", "ball-repeat"]
    modes = [] if pair and not (folder / "mesh.csv").is_file() else base
    if (folder / "ball.csv").is_file():
        modes.append("ball")
    modes.extend(m for m in extra if pair or (folder / f"{m}.csv").is_file())
    for mode in modes:
        records = read(folder / f"{mode}.csv")
        assert tuple(r["scene"] for r in records) == SCENES
        assert {r["height"] for r in records} == {"48"}
        assert {r["ball"] for r in records} == {str("ball" in mode).lower()}
        assert {r["mode"] for r in records} == {"baked" if mode.startswith("baked") else "mesh"}
        for row, count, edges in zip(records, COUNT, EDGES):
            assert float(row["wall_s"]) >= 59.9
            assert int(row["sent"]) == int(row["received"]) == count
            assert int(row["edges"]) == edges
            if count:
                assert 0 < int(row["samples"]) <= int(row["frames"])
                for key in ["input", "work", "post"]:
                    p = [float(row[f"{key}_p{q}_ms"]) for q in [50, 95, 99]]
                    assert 0 <= p[0] <= p[1] <= p[2]
            else:
                for key in ["samples", "frames", "layer_paints", "uploads",
                            "position_only", "animation_timer_returns"]:
                    assert int(row[key]) == 0, key
        print(f"{mode} passed 4 x 60 s with {sum(COUNT)} ordered synthetic samples")
        path = folder / f"host-{mode}.csv"
        if not path.exists():
            continue
        samples = read(path)
        # Work backwards from process termination. Trim one second from
        # both ends of each scene to keep approximate host boundaries clear.
        end = float(samples[-1]["elapsed_s"])
        for row in reversed(records):
            start = end - float(row["wall_s"])
            selected = [s for s in samples if start + 1 <= float(s["elapsed_s"]) <= end - 1]
            assert len(selected) > 160
            peak = max(float(s["physical_footprint_mib"]) for s in selected)
            rss = max(float(s["resident_mib"]) for s in selected)
            host_summary.append([mode, row["scene"], len(selected), peak, rss])
            end = start
    if host_summary:
        with (folder / "host-memory.csv").open("w", newline="") as dst:
            writer = csv.writer(dst)
            writer.writerow(["mode","scene","samples","host_footprint_peak_mib","host_rss_peak_mib"])
            writer.writerows(sorted(host_summary, key=lambda x: (x[0], SCENES.index(x[1]))))


if __name__ == "__main__":
    verify(Path(sys.argv[1]), "--ball-pair" in sys.argv[2:])
