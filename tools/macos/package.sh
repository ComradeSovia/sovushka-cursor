#!/bin/sh
set -eu
mkdir -p work dist
cargo build --locked --release -p sovushka-macos
stage=$(mktemp -d "$PWD/work/package.XXXXXXXX")
app="$stage/Sovushka.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"
cp "${CARGO_TARGET_DIR:-target}/release/sovushka" "$app/MacOS/"
# Motion, support and particle tables are linked into the Rust executable.
for asset in 32 48 64 96 128 192 256 320 acting ball echo effects perch; do
    cp "art/runtime/assets/$asset.png" "$app/Resources/"
done
cp art/runtime/assets/plumage.jpg art/runtime/assets/small.jpg art/runtime/assets/owl.bin art/runtime/assets/owl.metal "$app/Resources/"
cp LICENSE "$app/Resources/"
cp art/LICENSE.md "$app/Resources/MODEL-LICENSE.md"
cp art/runtime/icons/48.png "$app/Resources/tray.png"
cp art/runtime/icons/Sovushka.icns "$app/Resources/"
cat > "$app/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>sovushka</string>
<key>CFBundleIdentifier</key><string>local.sovia.sovushka</string>
<key>CFBundleName</key><string>Sovushka</string>
<key>CFBundleDisplayName</key><string>Sovushka</string>
<key>NSHumanReadableCopyright</key><string>Copyright (c) 2026 Comrade Sovia</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleLocalizations</key><array><string>en</string></array>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>Sovushka.icns</string>
<key>CFBundleVersion</key><string>25</string>
<key>CFBundleShortVersionString</key><string>0.9.0</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Info.plist"
codesign --force --sign - "$stage/Sovushka.app"
codesign --verify --deep --strict "$stage/Sovushka.app"
ditto -c -k --norsrc --keepParent "$stage/Sovushka.app" "$stage/Sovushka-macOS.zip"
if [ -d dist/Sovushka.app ]; then mv dist/Sovushka.app "$stage/previous.app"; fi
mv "$stage/Sovushka.app" dist/
mv "$stage/Sovushka-macOS.zip" dist/
