#!/bin/sh
set -eu
mkdir -p work
clang -O2 -Wall -Werror -Wno-unused-function -fobjc-arc tools/arrow-policy.m -framework AppKit \
    -framework CoreGraphics -o work/arrow-policy
work/arrow-policy
clang -O2 -Wall -Werror -Wno-unused-function -fobjc-arc tools/caret-check.m -framework AppKit \
    -framework Carbon -framework ApplicationServices -o work/caret-check
work/caret-check
clang -O2 -Wall -Werror -Wno-unused-function -fobjc-arc tools/cursors.m -framework AppKit \
    -framework Carbon -framework ApplicationServices -o work/cursor-check
work/cursor-check
