#!/usr/bin/env bash
set -euo pipefail

MAC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$MAC_DIR/../.." && pwd)"
BUILD_DIR="$ROOT_DIR/build_mac"
DIST_DIR="$ROOT_DIR/dist_mac"
mkdir -p "$BUILD_DIR" "$DIST_DIR"

MIN_MACOS="12.0"
APP_VERSION="${APP_VERSION:-1.0.0}"
APP_BUILD="${APP_BUILD:-100}"
COMMON_FLAGS=(
  -std=c++20
  -O3
  -flto=thin
  -ffast-math
  -fobjc-arc
  -fvisibility=hidden
  -Wall
  -Wextra
  -Wno-unused-parameter
  -mmacosx-version-min="$MIN_MACOS"
  -DCATCURSOR_VERSION_STR=\"${APP_VERSION}\"
  -DNDEBUG
  -I"$ROOT_DIR/cpp"
  -I"$MAC_DIR"
)
FRAMEWORKS=(
  -framework Cocoa
  -framework CoreGraphics
  -framework QuartzCore
  -framework Carbon
  -framework ApplicationServices
)

ICONSET="$BUILD_DIR/AppIcon.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
BASE_PNG="$BUILD_DIR/icon_base.png"
sips -s format png "$ROOT_DIR/assets/AppIcon.ico" --out "$BASE_PNG" >/dev/null
for sz in 16 32 128 256; do
  sips -z "$sz" "$sz" "$BASE_PNG" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null
  sz2=$((sz * 2))
  sips -z "$sz2" "$sz2" "$BASE_PNG" --out "$ICONSET/icon_${sz}x${sz}@2x.png" >/dev/null
done
sips -z 512 512 "$BASE_PNG" --out "$ICONSET/icon_512x512.png" >/dev/null
iconutil -c icns "$ICONSET" -o "$BUILD_DIR/AppIcon.icns"

clang++ "${COMMON_FLAGS[@]}" -arch x86_64 "$MAC_DIR/main_mac.mm" "${FRAMEWORKS[@]}" -o "$BUILD_DIR/CatCursor_x86_64"
strip -x "$BUILD_DIR/CatCursor_x86_64"
clang++ "${COMMON_FLAGS[@]}" -arch arm64 "$MAC_DIR/main_mac.mm" "${FRAMEWORKS[@]}" -o "$BUILD_DIR/CatCursor_arm64"
strip -x "$BUILD_DIR/CatCursor_arm64"
lipo -create "$BUILD_DIR/CatCursor_x86_64" "$BUILD_DIR/CatCursor_arm64" -output "$BUILD_DIR/CatCursor_universal"

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT
STAGED_APP="$STAGE_DIR/CatCursor.app"
FINAL_ZIP="$DIST_DIR/CatCursor-macOS-Universal.zip"

mkdir -p "$STAGED_APP/Contents/MacOS" "$STAGED_APP/Contents/Resources"
cp "$BUILD_DIR/CatCursor_universal" "$STAGED_APP/Contents/MacOS/CatCursor"
chmod +x "$STAGED_APP/Contents/MacOS/CatCursor"
cp "$BUILD_DIR/AppIcon.icns" "$STAGED_APP/Contents/Resources/AppIcon.icns"

cat > "$STAGED_APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key><string>CatCursor</string>
    <key>CFBundleExecutable</key><string>CatCursor</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundleIdentifier</key><string>io.github.kyyoa.catcursor</string>
    <key>CFBundleName</key><string>CatCursor</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${APP_VERSION}</string>
    <key>CFBundleVersion</key><string>${APP_BUILD}</string>
    <key>LSMinimumSystemVersion</key><string>${MIN_MACOS}</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
EOF

xattr -cr "$STAGED_APP"
codesign --force --deep --sign - "$STAGED_APP"
codesign --verify --deep --strict "$STAGED_APP"
rm -rf "$FINAL_ZIP" "$DIST_DIR/CatCursor.app"
ditto -c -k --norsrc --keepParent "$STAGED_APP" "$FINAL_ZIP"
ditto --norsrc "$STAGED_APP" "$DIST_DIR/CatCursor.app"
echo "Built macOS Universal2 -> $FINAL_ZIP"
