#!/bin/sh
set -eu
mkdir -p work/post
browser="${BROWSER_BIN:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
python3 - <<'PY'
from pathlib import Path
src=Path("dist/Sovushka-StarPost.html").read_text()
addon=Path("apps/browser/starpost/check.js").read_text()
css="* {transition:none!important;animation-play-state:paused!important} .ready #cover {display:none}"
Path("work/post/probe.html").write_text(src.replace("<script>","<style>"+css+"</style><script>"+addon+"</script><script>",1))
PY
if [ "${1:-}" = "--stage" ]; then exit 0; fi
capture(){
  title="$1"
  size="$2"
  query="$3"
  action="$4"
  "$browser" --headless --disable-background-networking --disable-sync --no-first-run \
    --force-device-scale-factor=1 --user-data-dir="$PWD/work/post/browser" --window-size="$size" \
    --virtual-time-budget=6500 "$action" "file://$PWD/work/post/probe.html?$query" \
    >"work/post/$title.html" 2>"work/post/$title.log"
  if [ "$action" = "--dump-dom" ]; then
    head -c 640 "work/post/$title.html" | grep -o 'data-\(check\|failure\)="[^"]*"' || true
    grep -q 'data-check="pass"' "work/post/$title.html"
    if grep -q 'data-failure=' "work/post/$title.html"; then exit 1;fi
  fi
}
for mode in gpu atlas; do
  capture "$mode" 1240,805 "$mode" --dump-dom
done
capture compact 550,900 gpu --dump-dom
for pose in spin:63 pet:25 send:81 send:121; do
  capture "$pose" 1280,828 "pose=${pose%:*}&ticks=${pose#*:}" "--screenshot=$PWD/work/post/${pose%:*}-${pose#*:}.png"
done
capture cover 1480,922 "pose=rest&ticks=8" "--screenshot=$PWD/reports/starpost.png"
test "$(wc -c <reports/starpost.png)" -gt 100000
cp -p work/post/spin-63.png reports/dizzy.png
cp -p work/post/pet-25.png reports/nuzzle.png
cp -p work/post/send-81.png reports/letter.png
printf '%s\n' 'PASS: gestures, immediate scroll, pause, mail, cards, atlas and WebGL.'
