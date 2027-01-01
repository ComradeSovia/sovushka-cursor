#!/bin/sh
set -eu
mkdir -p work/rig dist art/runtime/assets reports
python_bin="${RIG_PYTHON:-/Applications/Blender.app/Contents/Resources/5.3/python/bin/python3.13}"
clang++ -O3 -std=c++17 tools/rig/images.cpp -framework CoreGraphics -framework ImageIO -framework CoreFoundation -o work/rig/images
clang++ -O3 -std=c++17 -dynamiclib tools/rig/render.cpp -o work/rig/render.dylib
"$python_bin" tools/rig/build.py "$@"
if [ "${1:-}" != "--runtime" ] && [ "${1:-}" != "--extract-albedo" ]; then
    OWL_BAKE_ACTING=1 cargo run --release --locked --offline --manifest-path apps/windows/Cargo.toml \
        --example portraits -- art/runtime/assets/acting.png --atlas
fi
