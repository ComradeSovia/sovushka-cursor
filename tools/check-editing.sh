#!/bin/bash
# Compile the production bridge and Metal implementation into a separate, local fixture.
set -euo pipefail
mkdir -p work/typing reports dist
cargo build --locked --offline --release --lib -p sovushka
# Resolve the workspace's ThinLTO objects with rustc before Apple clang links
# the fixture. The two toolchains can ship different versions of LLVM.
rustc --edition 2021 --crate-name sovushka_editing_fixture --crate-type staticlib apps/macos/src/main.rs \
    --extern "sovushka=${CARGO_TARGET_DIR:-target}/release/libsovushka.rlib" \
    -C lto=thin -C codegen-units=1 -O -Adead_code -o work/typing/rust.a
clang -fobjc-arc -Wall -Werror -O2 tools/editing.m work/typing/rust.a -framework Cocoa -framework QuartzCore \
    -framework ImageIO -framework CoreGraphics -framework Metal -framework Carbon -framework ApplicationServices \
    -o work/typing/check
if [[ "${1:-}" = "--build" ]]; then exit 0; fi
if [[ "${1:-}" = "--drops" || "${1:-}" = "--forms" ]]; then
    OWL_CHECK=1 work/typing/check --drops
    if [[ "$1" = "--drops" ]]; then exit 0; fi
    sh tools/reel.sh --encoder
    stage="$(mktemp -d "$PWD/work/typing/forms.XXXXXXXX")"
    OWL_CHECK=1 work/typing/check --forms | work/rig/movie "$stage/Sovushka-liquid.mp4" 1600 25 420 900
    work/rig/movie --verify "$stage/Sovushka-liquid.mp4" 1600 25 420 900
    mv "$stage/Sovushka-liquid.mp4" dist/
elif [[ "${1:-}" = "--play" ]]; then
    sh tools/reel.sh --encoder
    stage="$(mktemp -d "$PWD/work/typing/play.XXXXXXXX")"
    OWL_CHECK=1 work/typing/check --play | work/rig/movie "$stage/Sovushka-play.mp4" 1600 25 525 900
    work/rig/movie --verify "$stage/Sovushka-play.mp4" 1600 25 525 900
    mv "$stage/Sovushka-play.mp4" dist/
elif [[ "${1:-}" = "--movie" ]]; then
    sh tools/reel.sh --encoder
    stage="$(mktemp -d "$PWD/work/typing/movie.XXXXXXXX")"
    OWL_CHECK=1 work/typing/check --movie | work/rig/movie "$stage/Sovushka-typing.mp4" 1600 25 400 900
    mv "$stage/Sovushka-typing.mp4" dist/
elif [[ "${1:-}" = "--return" ]]; then
    sh tools/reel.sh --encoder
    stage="$(mktemp -d "$PWD/work/typing/return.XXXXXXXX")"
    OWL_CHECK=1 work/typing/check --return | work/rig/movie "$stage/Sovushka-return.mp4" 1600 25 425 900
    work/rig/movie --verify "$stage/Sovushka-return.mp4" 1600 25 425 900
    mv "$stage/Sovushka-return.mp4" dist/
else
    OWL_CHECK=1 work/typing/check
fi
