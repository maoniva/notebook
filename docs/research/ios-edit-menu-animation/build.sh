#!/bin/sh
# Builds the probe for the iOS simulator on the Mac: build.sh <folder for EditMenuProbe.app>
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
app="$1/EditMenuProbe.app"
mkdir -p "$app"
xcrun --sdk iphonesimulator clang -fobjc-arc -target arm64-apple-ios17.0-simulator \
  -framework UIKit -framework QuartzCore -framework CoreGraphics -framework Foundation "$here/editmenu.m" -o "$app/editmenu"
cp "$here/Info.plist" "$app/Info.plist"
codesign -s - "$app"
