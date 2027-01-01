#!/bin/sh
set -eu
mkdir -p work reports
browser="${BROWSER_BIN:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
capture() {
  "$browser" --headless --disable-background-networking --disable-sync --no-first-run \
    --user-data-dir="$PWD/work/proof-browser" --window-size="$2" --force-device-scale-factor=1 \
    --virtual-time-budget=3000 --screenshot="$PWD/reports/$1.png" \
    "file://$PWD/apps/browser/studio/proof.html?sheet=$1" >"work/$1-browser.log" 2>&1
  test "$(wc -c < "reports/$1.png")" -gt 70000
}
capture actions 1376,2550
capture expressions 1376,862
capture angles 1376,814
capture sizes 1220,834
