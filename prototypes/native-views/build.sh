#!/bin/sh
set -eu
cd "$(dirname "$0")"
xcrun --sdk iphonesimulator clang -dynamiclib -fobjc-arc -Wall -Wno-deprecated-declarations -target arm64-apple-ios17.4-simulator \
  -framework UIKit -framework QuartzCore -framework CoreGraphics -framework Foundation -framework Metal probe.m -o probe.dylib
codesign -f -s - probe.dylib
