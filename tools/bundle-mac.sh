#!/bin/sh
# Makes the macOS app bundle "Notebook Rust" (com.avinoam.notebook-rust) from a notebook-desktop binary built for
# macOS, with the icon from assets/icon, marked as able to draw at the screen's full resolution, and signed ad hoc.
#
# Usage: tools/bundle-mac.sh <notebook-desktop binary> <app bundle to make, ending in .app>
set -eu

app_identifier=com.avinoam.notebook-rust
repository_root=$(cd "$(dirname "$0")/.." && pwd)

if [ $# -ne 2 ]; then
    echo "usage: $0 <notebook-desktop binary> <app bundle to make, ending in .app>" >&2
    exit 2
fi
binary=$1
bundle=$2
case "$bundle" in
    *.app) ;;
    *) echo "$bundle does not end in .app" >&2; exit 2 ;;
esac

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$binary" "$bundle/Contents/MacOS/notebook-desktop"
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>$app_identifier</string>
    <key>CFBundleName</key>
    <string>Notebook Rust</string>
    <key>CFBundleDisplayName</key>
    <string>Notebook Rust</string>
    <key>CFBundleExecutable</key>
    <string>notebook-desktop</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleVersion</key>
    <string>0.0.0</string>
    <key>CFBundleShortVersionString</key>
    <string>0.0.0</string>
    <key>CFBundleSupportedPlatforms</key>
    <array>
        <string>MacOSX</string>
    </array>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.productivity</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST

xcrun actool "$repository_root/assets/icon/AppIcon.icon" --compile "$bundle/Contents/Resources" \
    --platform macosx --minimum-deployment-target 13.0 --target-device mac --app-icon AppIcon \
    --output-partial-info-plist "$scratch/icon.plist" >/dev/null
/usr/libexec/PlistBuddy -c "Merge $scratch/icon.plist" "$bundle/Contents/Info.plist" >/dev/null

codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
echo "Made $bundle"
