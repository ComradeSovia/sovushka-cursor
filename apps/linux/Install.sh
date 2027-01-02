#!/usr/bin/env bash
# Install only for the current desktop user. The system partition stays intact.
set -euo pipefail
cd -- "$(dirname -- "$0")"
data=${XDG_DATA_HOME:-"$HOME/.local/share"}
config=${XDG_CONFIG_HOME:-"$HOME/.config"}
dir="$data/sovushka-cursor"
launcher="$data/applications/work.sovia.Sovushka.desktop"
login="$config/autostart/work.sovia.Sovushka.desktop"
icon="$data/icons/hicolor/128x128/apps/work.sovia.Sovushka.png"
files=(Sovushka Install.sh README.md SHA256.txt LICENSE MODEL-LICENSE.md Sovushka.png
       licenses/rust.txt licenses/updates.txt licenses/rust-library.html licenses/wlr-layer-shell.txt
       licenses/xdg-shell.txt licenses/wayland.txt)

fail() { printf '%s\n' "$1" >&2; exit 1; }
[[ "$data" == /* && "$config" == /* && "$data" != *$'\n'* && "$data" != *$'\r'* ]] ||
    fail 'Use an absolute, single-line XDG data path.'
[[ ! -L "$dir" && ! -L "$dir/licenses" && ! -L "$dir/.sovushka-local" &&
   ! -L "$launcher" && ! -L "$icon" ]] || fail 'A destination is a symbolic link.'
if [[ -e "$dir" ]]; then
    [[ -f "$dir/.sovushka-local" ]] && grep -Fxq 'Sovushka Cursor' "$dir/.sovushka-local" ||
        fail 'The destination belongs to another installation.'
fi
if [[ -e "$launcher" ]]; then
    grep -Fxq 'X-Sovushka-Local=true' "$launcher" || fail 'A different desktop launcher already exists.'
fi
# Encode a quoted Exec argument, including literal percent field codes.
quoted=$(printf '%s' "$dir/Sovushka" | sed -e 's/[\\"$\x60]/\\&/g' -e 's/\\/\\\\/g' -e 's/%/%%/g')
# GIO checks the first word for existence before it expands %% to %.
# Use an absolute command as that first word on paths with a percent sign.
command="\"$quoted\""
if [[ "$dir" == *%* ]]; then command="/usr/bin/env $command"; fi
if [[ "${1:-}" == --remove ]]; then
    [[ -f "$dir/.sovushka-local" ]] || fail 'No local installation was found.'
    if [[ -f "$login" && ! -L "$login" ]] && grep -Fxq 'X-Sovushka-Cursor=true' "$login" &&
        grep -Fxq "Exec=$command --login" "$login"; then
        rm -- "$login"
    fi
    if [[ -f "$icon" ]] && cmp -s "$icon" "$dir/Sovushka.png"; then rm -- "$icon"; fi
    rm -f -- "$launcher"
    for file in "${files[@]}"; do rm -f -- "$dir/$file"; done
    rm -- "$dir/.sovushka-local"
    rmdir -- "$dir/licenses" "$dir" 2>/dev/null || true
    echo 'Removed Sovushka Cursor. Your preferences were kept.'
    exit 0
fi
[[ $# == 0 || ( $# == 1 && "$1" == --update ) ]] || fail 'Usage: bash Install.sh [--remove | --update]'
[[ ! -e /usr/bin/sovushka ]] || fail 'Sovushka is already installed by the system package manager.'
[[ "$PWD" != "$dir" ]] || fail 'Run Install.sh from the extracted download folder.'
[[ ! -e "$icon" || -f "$dir/.sovushka-local" ]] || fail 'The app icon belongs to another installation.'
sha256sum -c SHA256.txt
./Sovushka --self-test
if [[ "${1:-}" == --update ]]; then
    [[ -f "$dir/.sovushka-local" && ! -L "$dir/.sovushka-local" &&
       -x "$dir/Sovushka" && ! -L "$dir/Sovushka" && -d "$dir/licenses" ]] ||
        fail 'No matching per-user installation was found.'
    # Stage beside the running executable for an atomic final rename. Leave
    # the existing launcher, login preference and unrelated files untouched.
    staging=$(mktemp -d "$dir/.update.XXXXXXXX")
    trap 'rm -rf -- "$staging"' EXIT
    install -d "$staging/licenses"
    for file in "${files[@]}"; do
        [[ ! -L "$dir/$file" && ! -d "$dir/$file" ]] || fail 'Unexpected file in the installation.'
        mode=644
        if [[ "$file" == Sovushka || "$file" == Install.sh ]]; then mode=755; fi
        install -m "$mode" "$file" "$staging/$file"
        cmp "$staging/$file" "$file"
    done
    for file in "${files[@]}"; do
        if [[ "$file" != Sovushka ]]; then mv -fT -- "$staging/$file" "$dir/$file"; fi
    done
    mv -fT -- "$staging/Sovushka" "$dir/Sovushka"
    echo 'Updated Sovushka Cursor.'
    exit 0
fi
install -d "$data/applications" "$(dirname "$icon")" "$dir/licenses"
printf '%s\n' 'Sovushka Cursor' > "$dir/.sovushka-local"
for file in "${files[@]}"; do
    mode=644
    if [[ "$file" == Sovushka || "$file" == Install.sh ]]; then mode=755; fi
    install -m "$mode" "$file" "$dir/$file"
done
install -m 644 Sovushka.png "$icon"
cat > "$launcher" <<EOF
[Desktop Entry]
Type=Application
Name=Sovushka Cursor
GenericName=Mouse Pointer Utility
Comment=Customize mouse pointer animations and desktop follow
Icon=work.sovia.Sovushka
Exec=$command --desktop
Terminal=false
StartupWMClass=Sovushka
Categories=Utility;
Keywords=mouse;cursor;pointer;follow;owl;
X-Sovushka-Local=true
EOF
echo 'Installed. Open Sovushka Cursor from the application menu.'
