"""Validate and summarize the native release CSV runs in Markdown for comparison."""

import argparse
import csv
import math
from pathlib import Path


def rows(base, backends=("metal", "atlas")):
    for backend in backends:
        for mode in (1, 2, 3, 4, 6, 7, 8, 5):
            path = base / backend / f"run-{mode}.csv"
            if mode >= 5 and not path.exists():
                continue
            with path.open(newline="") as src:
                (record,) = csv.DictReader(src)
            assert all(math.isfinite(float(x)) for x in record.values()), path
            assert (
                int(record["mode"]) == mode and 59.9 <= float(record["seconds"]) < 65
            ), path
            assert int(record["samples"]) <= int(record["inputs"]), path
            if mode in (1, 6):
                assert all(int(record[n]) == 0 for n in ("inputs", "samples")), path
            if mode in (2, 3, 4, 7, 8):
                assert int(record["samples"]) > 0, path
            if mode == 8:
                for key in ("slides", "warps", "kicks", "taps"):
                    assert 29 <= int(record[key]) <= 31, (path, key, record[key])
            for key in ["", "submit_"]:
                p = [float(record[f"{key}p{q}_ms"]) for q in (50, 95, 99)]
                assert p == sorted(p) and p[0] >= 0, path
            if "max_submit_ms" in record:
                assert float(record["max_submit_ms"]) >= float(
                    record["submit_p99_ms"]
                ), path
                observed = float(record["acquire_at_max_submit_ms"])
                assert 0 <= observed <= float(record["max_acquire_ms"]), path
                assert float(record["max_acquire_ms"]) <= float(
                    record["max_submit_ms"]
                ), path
                if backend == "atlas":
                    assert float(record["max_acquire_ms"]) == 0, path
            yield backend.capitalize(), mode, record


def table(records, fields, no_samples=False):
    print("| Backend | Mode | " + " | ".join(fields) + " |")
    print("|" + " --- |" * (2 + len(fields)))
    for backend, mode, r in records:
        values = [r[k] if not no_samples or int(r["samples"]) else "—" for k in fields]
        print(f"| {backend} | {mode} | " + " | ".join(values) + " |")
    print()


def live_row(path):
    with path.open(newline="") as src:
        (record,) = csv.DictReader(src)
    assert all(math.isfinite(float(x)) for x in record.values()), path
    assert 59.9 <= float(record["seconds"]) < 65, path
    assert record["quiet_window"] in ("0", "1")
    assert float(record["cpu_percent"]) >= 0
    peak = float(record["lifetime_peak_footprint_MiB"])
    for edge in ("start", "end"):
        assert 0 < float(record[f"footprint_{edge}_MiB"]) <= peak, path
        assert int(record[f"cursor_visible_{edge}"]) in (-1, 0, 1)
    for name in ("interrupt_wakeups", "package_idle_wakeups"):
        assert int(record[name]) >= 0
    table([("Desktop", "Observed", record)], list(record))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", nargs="?", type=Path, default=Path("reports"))
    parser.add_argument("--backend", choices=("metal", "atlas", "live"))
    args = parser.parse_args()
    observation = args.base / "live.csv"
    if args.backend == "live":
        live_row(observation)
        raise SystemExit(0)
    if not args.backend and observation.is_file():
        live_row(observation)
    backends = (args.backend,) if args.backend else ("metal", "atlas")
    data = list(rows(args.base, backends))
    table(
        data,
        [
            "seconds",
            "hz",
            "scale",
            "inputs",
            "cold_ms",
            "cpu_percent",
            "private_resident_MiB",
            "footprint_MiB",
        ],
    )
    table(
        data,
        [
            "positions",
            "hotspot_positions",
            "frames",
            "timer_callbacks",
            "interrupt_wakeups",
            "samples",
        ],
    )
    table(
        data,
        [
            "p50_ms",
            "p95_ms",
            "p99_ms",
            "submit_p50_ms",
            "submit_p95_ms",
            "submit_p99_ms",
        ],
        no_samples=True,
    )
    diagnostics = [r for r in data if "max_submit_ms" in r[2] and r[1] in (7, 8)]
    if diagnostics:
        table(
            diagnostics, ["max_submit_ms", "max_acquire_ms", "acquire_at_max_submit_ms"]
        )
        table(
            [r for r in diagnostics if r[1] == 8], ["slides", "warps", "kicks", "taps"]
        )
