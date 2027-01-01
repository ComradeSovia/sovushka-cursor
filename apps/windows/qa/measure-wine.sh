#!/bin/bash
# Run only the supplied executable's hidden test path in an existing local Wine prefix.
# A second process samples just its child's host memory, outside the render loop.
set -euo pipefail
: "${WINE_BIN:?Set WINE_BIN to the Wine binary directory}"
: "${WINEPREFIX:?Set WINEPREFIX to an isolated local prefix}"
test -x "$WINE_BIN/wine"
test -d "$WINEPREFIX/drive_c"
exe="${1:?Pass the extracted standard Windows executable}"
folder="${2:?Pass a new report directory}"
if [[ $exe != /* ]]; then exe="$PWD/$exe"; fi
if [[ $folder != /* ]]; then folder="$PWD/$folder"; fi
test -f "$exe"
export WINEDEBUG=-all MVK_CONFIG_LOG_LEVEL=0
export WINEDLLOVERRIDES='winemenubuilder.exe,mscoree,mshtml,winegstreamer=d'
mkdir -p "$folder" work
clang -O2 -Wall -Werror apps/windows/qa/host-metrics.c -o work/host-metrics
case "${3:-}" in
    "") variants=(mesh baked ball) ;;
    --ball-pair) variants=(baked-ball ball-repeat) ;;
    *) echo "Optional third argument must be --ball-pair" >&2; exit 2 ;;
esac
for variant in "${variants[@]}"; do
    echo "Measuring $variant"
    case "$variant" in
        ball|ball-repeat) rendering=mesh; with_ball=ball ;;
        baked-ball) rendering=baked; with_ball=ball ;;
        *) rendering=$variant; with_ball= ;;
    esac
    work/host-metrics "$WINE_BIN/wine" "$exe" "Z:$folder/$variant.csv" 60 \
        "$rendering" "$folder/host-$variant.csv" ${with_ball:+"$with_ball"}
done
python3 apps/windows/qa/verify.py "$folder" "${3:-}"
