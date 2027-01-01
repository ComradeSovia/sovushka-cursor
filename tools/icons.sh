#!/bin/sh
set -eu
mkdir -p work art/runtime/icons
stage=$(mktemp -d "$PWD/work/icons.XXXXXXXX")
mkdir -p "$stage/Sovushka.iconset"
for n in 16 32 128 256 512; do
  sips -z "$n" "$n" art/rigged/portrait.png --out "$stage/Sovushka.iconset/icon_${n}x${n}.png" >/dev/null
  sips -z "$((n*2))" "$((n*2))" art/rigged/portrait.png --out "$stage/Sovushka.iconset/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$stage/Sovushka.iconset" -o art/runtime/icons/Sovushka.icns
