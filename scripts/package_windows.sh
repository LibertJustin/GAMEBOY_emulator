#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-v0.1.0}"
PKG_NAME="GameBoyEmulator-${VERSION}-windows-x86_64"
STAGE_DIR="dist/windows-stage/${PKG_NAME}"
ZIP_PATH="dist/${PKG_NAME}.zip"

if [ -d "/opt/homebrew/bin" ]; then
    export PATH="/opt/homebrew/bin:$PATH"
fi

mkdir -p dist

OS_NAME="$(uname -s)"
if [[ "$OS_NAME" == MINGW* || "$OS_NAME" == MSYS* || "$OS_NAME" == CYGWIN* ]]; then
    echo "Building native Windows binary..."
    cargo build --release -p gb-desktop
    BIN_PATH="target/release/gb-desktop.exe"
else
    echo "Cross-compiling Windows x86_64 binary..."
    if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
        echo "Error: x86_64-w64-mingw32-gcc not found. Install mingw-w64 (e.g. brew install mingw-w64) to cross-compile for Windows." >&2
        exit 1
    fi
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="x86_64-w64-mingw32-gcc"
    cargo build --release -p gb-desktop --target x86_64-pc-windows-gnu
    BIN_PATH="target/x86_64-pc-windows-gnu/release/gb-desktop.exe"
fi

rm -rf "dist/windows-stage" "$ZIP_PATH"
mkdir -p "$STAGE_DIR"
cp "$BIN_PATH" "${STAGE_DIR}/GameBoyEmulator.exe"
cp README.md "${STAGE_DIR}/README.md"

if command -v zip >/dev/null 2>&1; then
    (cd dist/windows-stage && zip -rq "../../${ZIP_PATH}" "$PKG_NAME")
else
    /usr/bin/ditto -c -k --sequesterRsrc --keepParent "$STAGE_DIR" "$ZIP_PATH"
fi

rm -rf "dist/windows-stage"

echo "Windows package created:"
echo "  ZIP : $ZIP_PATH"
