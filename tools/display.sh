#!/bin/sh
set -eu
directory="${OWL_REPORT_DIR:-reports}"
mkdir -p work "$directory"
clang -O2 -Wall -Werror -fobjc-arc tools/display.m -framework AppKit -framework CoreGraphics -o work/display
work/display > work/display.json
mv work/display.json "$directory/display.json"
cat "$directory/display.json"
