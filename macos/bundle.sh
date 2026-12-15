#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APP_DIR="$ROOT_DIR/target/macos/FocusGrow.app"
CONTENTS_DIR="$APP_DIR/Contents"
MACOS_DIR="$CONTENTS_DIR/MacOS"
RES_DIR="$CONTENTS_DIR/Resources"

echo "Building FocusGrow release binary for macOS..."
if rustup target list --installed | grep -q "aarch64-apple-darwin" && rustup target list --installed | grep -q "x86_64-apple-darwin"; then
    cargo build --release --package focusgrow-app --target aarch64-apple-darwin
    cargo build --release --package focusgrow-app --target x86_64-apple-darwin
    mkdir -p "$MACOS_DIR"
    lipo -create \
        "$ROOT_DIR/target/aarch64-apple-darwin/release/FocusGrow" \
        "$ROOT_DIR/target/x86_64-apple-darwin/release/FocusGrow" \
        -output "$MACOS_DIR/FocusGrow"
else
    cargo build --release --package focusgrow-app
    mkdir -p "$MACOS_DIR"
    cp "$ROOT_DIR/target/release/FocusGrow" "$MACOS_DIR/FocusGrow"
fi

chmod +x "$MACOS_DIR/FocusGrow"
mkdir -p "$RES_DIR/extensions"
cp "$ROOT_DIR/macos/Info.plist" "$CONTENTS_DIR/Info.plist"
cp -R "$ROOT_DIR/extensions/extension-focusgrow" "$RES_DIR/extensions/extension-focusgrow"
cp -R "$ROOT_DIR/extensions/extension-ytmpx" "$RES_DIR/extensions/extension-ytmpx"

ICON_SRC="$ROOT_DIR/ui/icon.png"
if [[ -f "$ICON_SRC" ]] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    ICONSET_DIR="$ROOT_DIR/target/macos/AppIcon.iconset"
    rm -rf "$ICONSET_DIR"
    mkdir -p "$ICONSET_DIR"
    for size in 16 32 128 256 512; do
        sips -z "$size" "$size" "$ICON_SRC" --out "$ICONSET_DIR/icon_${size}x${size}.png" >/dev/null
        double=$((size * 2))
        sips -z "$double" "$double" "$ICON_SRC" --out "$ICONSET_DIR/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$ICONSET_DIR" -o "$RES_DIR/AppIcon.icns"
    rm -rf "$ICONSET_DIR"
fi

if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$APP_DIR"
fi

echo "Bundled successfully: $APP_DIR"
