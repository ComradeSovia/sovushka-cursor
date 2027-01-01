#!/bin/sh
set -eu
mkdir -p work/rig dist
python_bin="${RIG_PYTHON:-/Applications/Blender.app/Contents/Resources/5.3/python/bin/python3.13}"
clang++ -O2 -std=c++17 -fobjc-arc -Wno-deprecated-declarations tools/rig/movie.mm \
    -framework AVFoundation -framework Foundation -framework CoreVideo -framework CoreMedia \
    -framework ImageIO -framework CoreGraphics -o work/rig/movie
if [ "${1:-}" = "--encoder" ]; then exit 0; fi
if [ "${1:-}" = "--verify" ]; then
    if [ -f dist/Sovushka-Browser.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-Browser.mp4 1584 25 680 1188
    fi
    if [ -f dist/Sovushka-Personality.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-Personality.mp4 1440 25 1000 900
    fi
    if [ -f dist/Sovushka-Interactions.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-Interactions.mp4 1440 25 840 900
    fi
    work/rig/movie --verify dist/Sovushka-map.mp4 1440 25 750 900
    work/rig/movie --verify dist/Sovushka-compare.mp4 1440 25 350 900
    work/rig/movie --verify dist/Sovushka-acting.mp4 1440 25 800 864
    work/rig/movie --verify dist/Sovushka-roll.mp4 1440 25 480 864
    work/rig/movie --verify dist/Sovushka-chase.mp4 1440 25 750 864
    work/rig/movie --verify dist/Sovushka-slow.mp4 960 25 1742
    work/rig/movie --verify dist/Sovushka-orbit.mp4 960 25 700
    if [ -f dist/Sovushka-return.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-return.mp4 1600 25 425 900
    fi
    if [ -f dist/Sovushka-liquid.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-liquid.mp4 1600 25 420 900
    fi
    if [ -f dist/Sovushka-play.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-play.mp4 1600 25 525 900
    fi
    if [ -f dist/Sovushka-typing.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-typing.mp4 1600 25 400 900
    fi
    if [ -f dist/Sovushka-StarPost.mp4 ]; then
        work/rig/movie --verify dist/Sovushka-StarPost.mp4 1280 25 675 828
    fi
    exit 0
fi
test -f work/rig/map.raw || sh tools/bake.sh --runtime
if [ "${1:-}" = "--compare" ]; then
    clang -O2 -fobjc-arc tools/rig/caption.m -framework CoreText -framework Foundation \
        -framework CoreGraphics -o work/rig/caption
    "$python_bin" tools/rig/compare_reel.py "${2:-}"
elif [ "${1:-}" = "--sheet" ]; then
    "$python_bin" tools/rig/tumble_reel.py --sheet
    "$python_bin" tools/rig/direction_reel.py --sheet
    "$python_bin" tools/rig/map_reel.py --sheet
elif [ "${1:-}" = "--map" ]; then
    "$python_bin" tools/rig/map_reel.py
elif [ "${1:-}" = "--acting" ]; then
    "$python_bin" tools/rig/direction_reel.py
elif [ "${1:-}" = "--roll" ]; then
    "$python_bin" tools/rig/tumble_reel.py
elif [ "${1:-}" = "--chase" ]; then
    "$python_bin" tools/rig/run_reel.py
else
    "$python_bin" tools/rig/reel.py "$@"
fi
