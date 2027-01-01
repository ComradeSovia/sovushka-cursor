#!/bin/bash
# Render the actual hidden Win32 panel through Wine, then encode its PNGs
# with the existing Apple-hosted offline encoder. No desktop capture.
set -euo pipefail
cd "$(dirname "$0")/../../.."
work="$PWD/work/windows-settings"
triple=x86_64-pc-windows-gnullvm
mkdir -p "$work" dist
if [[ "${1:-}" == "--encode" ]]; then
    frames="${2:?Pass the directory of rendered frames}"
else
    : "${WINE_BIN:?Set WINE_BIN to the Wine bin directory}"
    : "${WINEPREFIX:?Set WINEPREFIX to an isolated prefix outside the project}"
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/windows}"
    export WINEDLLOVERRIDES='winemenubuilder.exe,mscoree,mshtml,winegstreamer=d'
    export WINEDEBUG=-all MVK_CONFIG_LOG_LEVEL=0
    cargo test --manifest-path apps/windows/Cargo.toml --release --locked --no-run \
        --target "$triple" --bin sovushka-windows --message-format json > "$work/build.json"
    executable=$(python3 - "$work/build.json" <<'PY'
import json
import sys
with open(sys.argv[1]) as src:
    for row in map(json.loads, src):
        if row.get("executable") and row["profile"]["test"]:
            print(row["executable"])
            break
    else:
        raise SystemExit("Missing Windows test executable")
PY
)
    frames="$work/frames"
    mkdir -p "$frames"
    (cd "$work" && SOVUSHKA_WALKTHROUGH=frames "$WINE_BIN/wine" "$executable" \
        hidden_native_controls_scale_and_round_trip --test-threads=1)
fi

sh tools/reel.sh --encoder
python3 - "$frames" <<'PY' | OWL_PNG_STREAM=1 work/rig/movie "$work/preview-$$.mp4" 1380 25 500 1160
from pathlib import Path
import struct
import sys
for i in range(500):
    data = (Path(sys.argv[1]) / f"frame-{i:03}.png").read_bytes()
    sys.stdout.buffer.write(struct.pack("<I", len(data)))
    sys.stdout.buffer.write(data)
PY
mv "$work/preview-$$.mp4" dist/Sovushka-Windows-settings.mp4
