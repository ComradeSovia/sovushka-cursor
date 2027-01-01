#!/bin/bash
# macOS build host. Point WINE_BIN at the Wine bin directory.
set -euo pipefail
cd "$(dirname "$0")/../../.."
: "${WINE_BIN:?Set WINE_BIN to the Wine bin directory}"
: "${WINEPREFIX:?Set WINEPREFIX to an isolated prefix outside the project}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/windows}"
export WINEDLLOVERRIDES='winemenubuilder.exe,mscoree,mshtml,winegstreamer=d'
export WINEDEBUG=-all MVK_CONFIG_LOG_LEVEL=0
triple=x86_64-pc-windows-gnullvm
work="$PWD/work/windows-replay"
mkdir -p "$work/plates" dist
cargo build --manifest-path apps/windows/Cargo.toml --release --locked --target "$triple" --examples
/usr/bin/clang -O2 -fobjc-arc apps/windows/qa/scene.m -framework CoreGraphics -framework CoreText \
    -framework Foundation -framework ImageIO -o "$work/scene"
"$work/scene" "$work/plates" art/runtime/icons/128.png
sh tools/reel.sh --encoder
examples="$CARGO_TARGET_DIR/$triple/release/examples"
(
    cd "$work"
    "$WINE_BIN/wine" "$examples/proof.exe" preview.png
)
(
    cd "$work"
    "$WINE_BIN/wine" "$examples/replay.exe" plates
) | work/rig/movie "$work/replay-$$.mp4" 1440 25 1125 900
mv "$work/replay-$$.mp4" dist/Sovushka-Windows-x64-replay.mp4
cp "$work/preview.png" dist/Sovushka-Windows-x64-preview.png
