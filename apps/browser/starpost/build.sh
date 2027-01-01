#!/bin/sh
set -eu
mkdir -p work/post dist
python_bin="${RIG_PYTHON:-/Applications/Blender.app/Contents/Resources/5.3/python/bin/python3.13}"
if [ "${1:-}" != "--pack-only" ]; then
    if [ ! -f work/rig/map.raw ] || [ ! -f work/rig/render.dylib ]; then
        sh tools/bake.sh --runtime
    fi
    PYTHONPATH=tools/rig "$python_bin" apps/browser/starpost/bake.py
fi
python3 apps/browser/starpost/package.py
