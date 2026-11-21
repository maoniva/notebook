#!/bin/sh
# Builds notebook-ios in release for an iPhone on Linux, into this checkout's own target folder, at
# target/aarch64-apple-ios/release/notebook-ios. It links with the rust-lld that comes with Rust against the iOS SDK
# that tools/setup-apple-linux.sh copied from the Mac, compiles the bundled SQLite with clang, and records the SDK's
# version in the binary with -platform_version, as Apple's linker does on the Mac: iOS decides from that version
# which of its older behaviours the app gets. Run it through livetree, as `livetree task --heavy -- <this>`.
#
# Usage: tools/build-apple-linux.sh ios
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"

[ "${1:-}" = ios ] && [ $# -eq 1 ] || { echo "usage: $0 ios" >&2; exit 2; }
[ -d "$ios_sdk_link" ] || { echo "No iOS SDK at $ios_sdk_link: run tools/setup-apple-linux.sh ios" >&2; exit 1; }
for command in clang llvm-ar; do
    command -v "$command" >/dev/null || { echo "$command is missing: run tools/setup-linux.sh" >&2; exit 1; }
done

cd "$repository_root"
sdk=$(cd "$ios_sdk_link" && pwd -P)
sdk_version=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["Version"])' "$sdk/SDKSettings.json")
host_target=$(rustc -vV | sed -n 's/^host: //p')
linker=$(rustc --print sysroot)/lib/rustlib/$host_target/bin/rust-lld
minimum_ios=17.0

IPHONEOS_DEPLOYMENT_TARGET=$minimum_ios SDKROOT=$sdk \
    CC_aarch64_apple_ios=clang AR_aarch64_apple_ios=llvm-ar \
    CARGO_TARGET_AARCH64_APPLE_IOS_LINKER=$linker \
    CARGO_TARGET_AARCH64_APPLE_IOS_RUSTFLAGS="-C linker-flavor=ld64.lld -C link-arg=-platform_version \
-C link-arg=ios -C link-arg=$minimum_ios -C link-arg=$sdk_version" \
    cargo build --locked --release -p notebook-ios --bin notebook-ios --target aarch64-apple-ios
