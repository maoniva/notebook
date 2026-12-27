#!/bin/sh
# Builds the probe on the Mac beside this file.
set -eu
cd "$(dirname "$0")"
xcrun --sdk iphonesimulator clang -dynamiclib -fobjc-arc -Wall -target arm64-apple-ios17.4-simulator \
  -framework UIKit -framework QuartzCore -framework CoreGraphics -framework Foundation native_menus.m -o native_menus.dylib
codesign -f -s - native_menus.dylib
