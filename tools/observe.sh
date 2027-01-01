#!/bin/bash
# Takes the PID of a running Sovushka instance. Does not launch or control it.
set -euo pipefail
mkdir -p work
[[ $# == 1 ]] || { echo "Usage: bash tools/observe.sh PID" >&2; exit 64; }
clang -O2 -Wall -Werror -fobjc-arc tools/observe.m -framework AppKit -framework CoreGraphics -o work/observe
exec work/observe "$1"
