#!/bin/sh
# Run from the workspace root on Linux. All products stay in target/ and dist/.
set -eu
target=x86_64-unknown-linux-gnu
dir=${CARGO_TARGET_DIR:-target}/$target/release
obj=$dir/sovushka-native
src=apps/linux/src
cc=${CC:-cc}
cxx=${CXX:-c++}
pkg=${PKG_CONFIG:-pkg-config}
scan=${WAYLAND_SCANNER:-wayland-scanner}
set_mode=${1:-}
modules="Qt6Widgets Qt6DBus Qt6Network wayland-client x11 xi xext xrender"
cflags=$("$pkg" --cflags $modules)
libs=$("$pkg" --libs $modules)
stable=$("$pkg" --variable=pkgdatadir wayland-protocols)/stable
xdg=$stable/xdg-shell/xdg-shell.xml
viewporter=$stable/viewporter/viewporter.xml
layer=apps/linux/protocols/wlr-layer-shell-unstable-v1.xml
mkdir -p "$obj"
cargo build --locked --release --target $target -p sovushka-linux
"$scan" private-code "$xdg" "$obj/xdg.c"
"$scan" private-code "$viewporter" "$obj/viewporter.c"
"$scan" client-header "$viewporter" "$obj/viewporter.h"
"$scan" private-code "$layer" "$obj/layer.c"
"$scan" client-header "$layer" "$obj/layer-client.h"
# Older scanners use a C++ keyword for one of the C parameter names.
sed 's/namespace/layer_name/g' "$obj/layer-client.h" >"$obj/layer.h"
# wayland-protocols 1.39. The source protocol references the foreign
# toplevel type. Link its descriptor, without binding a window list.
cursor_protocols="ext-foreign-toplevel-list ext-image-capture-source ext-image-copy-capture"
for file in $cursor_protocols; do
    xml="apps/linux/protocols/$file-v1.xml"
    "$scan" private-code "$xml" "$obj/$file.c"
    "$scan" client-header "$xml" "$obj/$file.h"
done
protocols="layer xdg viewporter $cursor_protocols"
for file in $protocols; do
    "$cc" -O2 -fPIC $cflags -c "$obj/$file.c" -o "$obj/$file.o"
done
compile() {
    "$cxx" -std=c++17 -O2 -Wall -Wextra -fstack-protector-strong -fPIC \
        -ffile-prefix-map="$PWD"=. -DQT_NO_DEBUG -I"$src" -I"$obj" $cflags -c "$1" -o "$2"
}
link() {
    out=$1
    shift
    for file in $protocols; do
        set -- "$@" "$obj/$file.o"
    done
    "$cxx" -pie -Wl,-z,relro,-z,now,-z,noexecstack,--gc-sections -s "$@" \
        "$dir/libsovushka_linux.a" $libs -ldl -lpthread -lm -o "$out"
}
compile "$src/field.cpp" "$obj/field.o"
set -- "$obj/field.o"
if [ "$set_mode" = "--test" ]; then
    compile apps/linux/tests/mouse.cpp "$obj/test-mouse.o"
    link "$obj/test-mouse" "$obj/test-mouse.o" "$@"
    "$obj/test-mouse"
fi
for file in main settings services update x11 wayland kwin gnome hyprland; do
    compile "$src/$file.cpp" "$obj/$file.o"
    set -- "$@" "$obj/$file.o"
done
if [ "$set_mode" = "--test" ]; then
    for name in ext-image-capture-source ext-image-copy-capture; do
        "$scan" server-header "apps/linux/protocols/$name-v1.xml" "$obj/$name-server.h"
    done
    compile apps/linux/tests/hyprland.cpp "$obj/test-hyprland.o"
    link "$obj/test-hyprland" "$obj/test-hyprland.o" "$obj/hyprland.o" $("$pkg" --libs wayland-server)
    "$obj/test-hyprland"
    compile apps/linux/tests/settings.cpp "$obj/test-settings.o"
    link "$obj/test-settings" "$obj/test-settings.o" "$obj/field.o" \
        "$obj/settings.o" "$obj/services.o" "$obj/update.o" "$obj/x11.o" "$obj/wayland.o" "$obj/kwin.o" "$obj/gnome.o" "$obj/hyprland.o"
    "$obj/test-settings"
fi
link "$dir/Sovushka" "$@"
if [ "$set_mode" = "--test" ]; then "$dir/Sovushka" --self-test; fi
"${PYTHON:-python3}" -B tools/linux/package.py "$dir/Sovushka" "$xdg"
if [ "$set_mode" = "--packages" ]; then
    "${PYTHON:-python3}" -B tools/linux/distribute.py "$dir/Sovushka" "$xdg"
fi
