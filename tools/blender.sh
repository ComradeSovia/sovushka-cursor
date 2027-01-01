#!/bin/sh
set -eu
mkdir -p work/rig/blender-home
blender="${BLENDER_BIN:-/Applications/Blender.app/Contents/MacOS/Blender}"
HOME="$PWD/work/rig/blender-home" "$blender" -b --factory-startup --python-exit-code 1 \
    --python tools/rig/blender.py -- "$@"
HOME="$PWD/work/rig/blender-home" "$blender" -b --factory-startup --disable-autoexec \
    dist/Sovushka.blend --python-exit-code 1 --python tools/rig/check_blend.py
