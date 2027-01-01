#!/bin/sh
set -eu
mkdir -p work
executable="${OWL_EXECUTABLE:-./target/release/sovushka}"
if ! mkdir work/bench.lock 2>/dev/null; then
 echo "A benchmark is already running. Check work/bench.lock." >&2
 exit 1
fi
trap 'rmdir work/bench.lock' EXIT
if [ "$#" = 0 ]; then set -- 1 2 3 4; fi
backend=metal
if [ -n "${OWL_ATLAS:-}" ]; then backend=atlas; fi
root="${OWL_REPORT_DIR:-reports}"
mkdir -p "$root/$backend"
for mode do
 case "$mode" in 1|2|3|4|5|6|7|8) ;; *) exit 2 ;; esac
 output="$root/$backend/run-$mode.csv"
 OWL_BENCH=$mode "$executable" > "$output.part"
 test -s "$output.part"
 mv "$output.part" "$output"
 cat "$output"
done
