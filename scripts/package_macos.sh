#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-v0.1.0}"
SHORT_VERSION="${VERSION#v}"
APP_NAME="Game Boy Emulator"
APP_DIR="dist/${APP_NAME}.app"
DMG_STAGE="dist/dmg-stage"

mkdir -p dist

echo "Checking installed macOS targets..."
INSTALLED_TARGETS="$(rustup target list --installed)"
if echo "$INSTALLED_TARGETS" | grep -q "aarch64-apple-darwin" && echo "$INSTALLED_TARGETS" | grep -q "x86_64-apple-darwin"; then
    echo "Building universal macOS binary (arm64 + x86_64)..."
    cargo build --release -p gb-desktop --target aarch64-apple-darwin
    cargo build --release -p gb-desktop --target x86_64-apple-darwin
    ARCH_LABEL="universal"
else
    echo "Building native macOS binary ($(uname -m))..."
    cargo build --release -p gb-desktop
    ARCH_LABEL="$(uname -m)"
fi

echo "Generating DMG-01 app icon..."
cargo run --example gen_icon -p gb-core -- dist/icon_1024.png

ICONSET="dist/AppIcon.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
for sz in 16 32 128 256 512; do
    /usr/bin/sips -z "$sz" "$sz" dist/icon_1024.png --out "${ICONSET}/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    /usr/bin/sips -z "$sz2" "$sz2" dist/icon_1024.png --out "${ICONSET}/icon_${sz}x${sz}@2x.png" >/dev/null
done

rm -rf "$APP_DIR"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"
/usr/bin/iconutil -c icns "$ICONSET" -o "${APP_DIR}/Contents/Resources/AppIcon.icns"

if [ "$ARCH_LABEL" = "universal" ]; then
    /usr/bin/lipo -create \
        target/aarch64-apple-darwin/release/gb-desktop \
        target/x86_64-apple-darwin/release/gb-desktop \
        -output "${APP_DIR}/Contents/MacOS/gb-desktop"
else
    cp target/release/gb-desktop "${APP_DIR}/Contents/MacOS/gb-desktop"
fi
chmod +x "${APP_DIR}/Contents/MacOS/gb-desktop"

cat > "${APP_DIR}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleIdentifier</key>
    <string>com.justinlibert.gameboy-emulator</string>
    <key>CFBundleExecutable</key>
    <string>gb-desktop</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleVersion</key>
    <string>${SHORT_VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${SHORT_VERSION}</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

echo "Ad-hoc signing ${APP_DIR}..."
/usr/bin/codesign --force --deep --sign - "$APP_DIR"

ZIP_PATH="dist/GameBoyEmulator-${VERSION}-macos-${ARCH_LABEL}.zip"
rm -f "$ZIP_PATH"
/usr/bin/ditto -c -k --sequesterRsrc --keepParent "$APP_DIR" "$ZIP_PATH"

DMG_PATH="dist/GameBoyEmulator-${VERSION}-macos-${ARCH_LABEL}.dmg"
rm -rf "$DMG_STAGE" "$DMG_PATH"
mkdir -p "$DMG_STAGE"
cp -R "$APP_DIR" "$DMG_STAGE/"
ln -s /Applications "${DMG_STAGE}/Applications"
/usr/bin/hdiutil create \
    -volname "$APP_NAME" \
    -srcfolder "$DMG_STAGE" \
    -ov -format UDZO \
    "$DMG_PATH" >/dev/null
rm -rf "$DMG_STAGE" "$ICONSET" dist/icon_1024.png

echo "macOS packages created:"
echo "  App : $APP_DIR"
echo "  ZIP : $ZIP_PATH"
echo "  DMG : $DMG_PATH"
