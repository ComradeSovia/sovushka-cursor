#!/bin/sh
set -eu
dist=${SOVUSHKA_DIST:-dist}
target=${CARGO_TARGET_DIR:-target}
mkdir -p work "$dist"
export MACOSX_DEPLOYMENT_TARGET=12.0
cargo build --locked --release -p sovushka-macos \
    --target aarch64-apple-darwin --target x86_64-apple-darwin
stage=$(mktemp -d "$PWD/work/package.XXXXXXXX")
app="$stage/Sovushka.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"
exe="$app/MacOS/sovushka"
lipo -create "$target/aarch64-apple-darwin/release/sovushka" \
    "$target/x86_64-apple-darwin/release/sovushka" -output "$exe"
for arch in arm64 x86_64; do lipo "$exe" -verify_arch "$arch"; done
# Motion, support and particle tables are linked into the Rust executable.
for asset in 32 48 64 96 128 192 256 320 acting ball echo effects perch; do
    cp "art/runtime/assets/$asset.png" "$app/Resources/"
done
cp art/runtime/assets/plumage.jpg art/runtime/assets/small.jpg art/runtime/assets/owl.bin art/runtime/assets/owl.metal "$app/Resources/"
cp LICENSE "$app/Resources/"
cp packages/update/licenses/updates.txt "$app/Resources/UPDATE-LICENSES.txt"
cp art/LICENSE.md "$app/Resources/MODEL-LICENSE.md"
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
<key>CFBundleVersion</key><string>30</string>
<key>CFBundleShortVersionString</key><string>0.11.1</string>
<key>LSUIElement</key><true/>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -insert LSMinimumSystemVersion -string "$MACOSX_DEPLOYMENT_TARGET" "$app/Info.plist"
plutil -lint "$app/Info.plist"
codesign --force --sign - "$stage/Sovushka.app"
codesign --verify --deep --strict --all-architectures "$stage/Sovushka.app"

# A standard macOS Installer package. No scripts, background jobs or
# login item changes. Always install this copy at /Applications/Sovushka.app.
mkdir -p "$stage/payload"
ditto --norsrc "$stage/Sovushka.app" "$stage/payload/Sovushka.app"
pkgbuild --analyze --root "$stage/payload" "$stage/components.plist"
plutil -replace 0.BundleIsRelocatable -bool NO "$stage/components.plist"
plutil -replace 0.BundleOverwriteAction -string upgrade "$stage/components.plist"
pkgbuild --root "$stage/payload" --component-plist "$stage/components.plist" \
    --identifier local.sovia.sovushka.installer --version 0.11.1.30 \
    --install-location /Applications --ownership recommended "$stage/raw.pkg"
python3 -B tools/macos/distribution.py "$stage"
pkgutil --expand-full "$stage/Sovushka-macOS.pkg" "$stage/checked"
codesign --verify --deep --strict --all-architectures "$stage/checked/Payload/Sovushka.app"
cmp "$exe" "$stage/checked/Payload/Sovushka.app/Contents/MacOS/sovushka"
mv "$stage/Sovushka-macOS.pkg" "$dist/"
if [ -d "$dist/Sovushka.app" ]; then mv "$dist/Sovushka.app" "$stage/previous.app"; fi
mv "$stage/Sovushka.app" "$dist/"
mv "$stage/Sovushka-macOS.zip" "$dist/"
