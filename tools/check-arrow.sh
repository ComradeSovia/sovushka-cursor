#!/bin/bash
# Manual only. The live app must not already be replacing the arrow. The
# visible part is a small, click-through ball; no click or motion is posted.
set -euo pipefail
mkdir -p work/typing
if [[ "${1:-}" != --test-restoration && "${1:-}" != --status && "${1:-}" != --build && "${1:-}" != --test-surfaces ]]; then
    echo "Usage: bash tools/check-arrow.sh --build | --status | --test-restoration | --test-surfaces"
    exit 64
fi
clang -O2 -Wall -Werror -fobjc-arc tools/arrow-check.m -framework AppKit -framework CoreGraphics -o work/arrow-check
if [[ "$1" == --status ]]; then exec work/arrow-check --status; fi
if [[ "$1" == --test-restoration ]]; then exec work/arrow-check --test-restoration; fi
bash tools/check-editing.sh --build
clang -fobjc-arc -Wall -Werror -O2 tools/arrow-surface.m work/typing/rust.a -framework Cocoa -framework QuartzCore \
    -framework ImageIO -framework CoreGraphics -framework Metal -framework Carbon -framework ApplicationServices \
    -o work/typing/arrow-surface
if [[ "$1" == --build ]]; then exit 0; fi
unset OWL_ATLAS OWL_SMOKE OWL_BENCH OWL_CHECK OWL_CHASE
work/typing/arrow-surface --follow
work/typing/arrow-surface --orders
OWL_ATLAS=1 work/typing/arrow-surface --follow
OWL_ATLAS=1 work/typing/arrow-surface --orders
