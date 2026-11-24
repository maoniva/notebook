#!/bin/sh
# Builds an Apple app's program in release on Linux, into this checkout's own target folder: `ios` builds
# notebook-ios for an iPhone, at target/aarch64-apple-ios/release/notebook-ios, and `macos` builds notebook-desktop for
# a Mac with Apple silicon, at target/aarch64-apple-darwin/release/notebook-desktop. It links with the rust-lld that
# comes with Rust against the SDK that tools/setup-apple-linux.sh copied from the Mac, compiles the bundled SQLite
# with clang, and records the SDK's version in the binary with -platform_version, as Apple's linker does on the Mac:
# iOS and AppKit decide from that version which of their older behaviours the app gets. The lowest system version is
# the one a build on the Mac records: 17.0 for iOS, which tools/bundle-ios.sh builds with, and Rust's own default for
# macOS, since the Mac's build sets none. A second argument names another program of the workspace to build for the
# platform in place of the app, such as notebook-script-driver for macOS, at the same place under its own name.
# NOTEBOOK_BUILD_FEATURES names cargo features to build the iPhone app with, such as `measuring`. Run
# it through livetree, as `livetree task --heavy -- <this> <platform> [program]`.
#
# Usage: tools/build-apple-linux.sh ios|macos [program]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"

[ $# -eq 1 ] || [ $# -eq 2 ] || { echo "usage: $0 ios|macos [program]" >&2; exit 2; }
choose_apple_platform "$1" "usage: $0 ios|macos [program]"
if [ "$apple_platform" = ios ]; then
    program=${2:-notebook-ios}
else
    program=${2:-notebook-desktop}
fi
[ -d "$sdk_link" ] || { echo "No $sdk_prefix SDK at $sdk_link: run tools/setup-apple-linux.sh $1" >&2; exit 1; }
for command in clang llvm-ar; do
    command -v "$command" >/dev/null || { echo "$command is missing: run tools/setup-linux.sh" >&2; exit 1; }
done

cd "$repository_root"
sdk=$(cd "$sdk_link" && pwd -P)
sdk_version=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["Version"])' "$sdk/SDKSettings.json")
host_target=$(rustc -vV | sed -n 's/^host: //p')
linker=$(rustc --print sysroot)/lib/rustlib/$host_target/bin/rust-lld

if [ "$apple_platform" = ios ]; then
    minimum_ios=17.0
    IPHONEOS_DEPLOYMENT_TARGET=$minimum_ios SDKROOT=$sdk \
        CC_aarch64_apple_ios=clang AR_aarch64_apple_ios=llvm-ar \
        CARGO_TARGET_AARCH64_APPLE_IOS_LINKER=$linker \
        CARGO_TARGET_AARCH64_APPLE_IOS_RUSTFLAGS="-C linker-flavor=ld64.lld -C link-arg=-platform_version \
-C link-arg=ios -C link-arg=$minimum_ios -C link-arg=$sdk_version" \
        cargo build --locked --release -p "$program" --bin "$program" --target aarch64-apple-ios \
        ${NOTEBOOK_BUILD_FEATURES:+--features "$NOTEBOOK_BUILD_FEATURES"}
else
    minimum_macos=$(env -u MACOSX_DEPLOYMENT_TARGET rustc --print deployment-target --target aarch64-apple-darwin \
        | sed -n 's/^MACOSX_DEPLOYMENT_TARGET=//p')
    [ -n "$minimum_macos" ] || { echo "rustc named no default macOS deployment target" >&2; exit 1; }
    env -u MACOSX_DEPLOYMENT_TARGET SDKROOT="$sdk" \
        CC_aarch64_apple_darwin=clang AR_aarch64_apple_darwin=llvm-ar \
        CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER="$linker" \
        CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-C linker-flavor=ld64.lld -C link-arg=-platform_version \
-C link-arg=macos -C link-arg=$minimum_macos -C link-arg=$sdk_version" \
        cargo build --locked --release -p "$program" --bin "$program" --target aarch64-apple-darwin
fi
