#!/bin/sh
set -eu
mkdir -p work
clang -fobjc-arc -Wall -Werror -O2 tools/gestures.m -framework Cocoa -framework QuartzCore \
    -framework ImageIO -framework CoreGraphics -framework Metal -framework Carbon -framework ApplicationServices -o work/gesture-check
work/gesture-check
