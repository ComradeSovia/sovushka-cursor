#!/bin/sh
set -eu
sh tools/macos/package.sh
if [ "${1:-}" != "--native" ]; then
    python3 -B tools/browser/build.py
fi
