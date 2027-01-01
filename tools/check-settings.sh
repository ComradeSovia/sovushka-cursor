#!/bin/bash
set -euo pipefail
bash tools/check-editing.sh --build
clang -fobjc-arc -Wall -Werror -O2 tools/settings-check.m work/typing/rust.a -framework Cocoa \
    -framework QuartzCore -framework ImageIO -framework CoreGraphics -framework Metal -framework Carbon \
    -framework ApplicationServices -o work/typing/settings-check
unset OWL_ATLAS OWL_BENCH OWL_CHASE
OWL_CHECK=1 work/typing/settings-check -AppleLanguages '(zh-Hans,en)'
OWL_CHECK=1 OWL_ATLAS=1 work/typing/settings-check -AppleLanguages '(en)'
