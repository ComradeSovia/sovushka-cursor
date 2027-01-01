#!/bin/bash
# Render the two desktop backends at half speed, with no system input.
set -euo pipefail
mkdir -p work/typing reports/0.9.0 dist
bash tools/check-editing.sh --build
clang -fobjc-arc -Wall -Werror -O2 tools/duet.m work/typing/rust.a -framework Cocoa \
    -framework QuartzCore -framework ImageIO -framework CoreGraphics -framework Metal -framework Carbon \
    -framework ApplicationServices -o work/typing/duet
export CARGO_TARGET_DIR="${DUET_TARGET_DIR:-$PWD/target/windows}"
if [[ -n "${WINE_BIN:-}" && -n "${WINEPREFIX:-}" ]]; then
    export WINEDLLOVERRIDES='winemenubuilder.exe,mscoree,mshtml,winegstreamer=d'
    export WINEDEBUG=-all MVK_CONFIG_LOG_LEVEL=0
    triple=x86_64-pc-windows-gnullvm
    cargo build --manifest-path apps/windows/Cargo.toml --release --locked --target "$triple" --example duet
    producer=("$WINE_BIN/wine" "$CARGO_TARGET_DIR/$triple/release/examples/duet.exe")
else
    cargo build --manifest-path apps/windows/Cargo.toml --release --locked --example duet
    producer=("$CARGO_TARGET_DIR/release/examples/duet")
fi
if [[ "${1:-}" = "--sizes" ]]; then
    "${producer[@]}" --sizes | work/typing/duet --sizes
elif [[ "${1:-}" = "--verify" ]]; then
    "${producer[@]}" | work/typing/duet --verify > work/typing/pose-comparison.csv
    mv work/typing/pose-comparison.csv reports/0.9.0/pose-comparison.csv
elif [[ "${1:-}" = "--proofs" ]]; then
    "${producer[@]}" --proofs | work/typing/duet --proofs
else
    sh tools/reel.sh --encoder
    temp="$(mktemp -d "$PWD/work/duet.XXXXXXXX")"
    mode=--reel
    frames=1000
    name=Personality
    if [[ "${1:-}" = "--gestures" ]]; then
        mode=--gestures
        name=Interactions
        frames=840
    fi
    "${producer[@]}" "$mode" | work/typing/duet "$mode" | \
        work/rig/movie "$temp/duet.mp4" 1440 25 "$frames" 900
    work/rig/movie --verify "$temp/duet.mp4" 1440 25 "$frames" 900
    if [[ "$name" = "Interactions" ]]; then
        mv work/typing/gesture-comparison.csv reports/0.9.0/gesture-comparison.csv
    fi
    mv "$temp/duet.mp4" "dist/Sovushka-$name.mp4"
    rmdir "$temp"
fi
