#!/bin/sh
# Builds and shares the GPUI measuring app (measuring-gpui/), a throwaway app that draws note text with GPUI, Zed's
# interface framework, and times each frame, to set beside the measuring build's vello and Skia numbers
# (docs/research/gpui-on-the-iphone.md). It is no part of Notebook's workspace and is never merged.
#
# `setup` checks zed-industries/zed out at the revision in measuring-gpui/zed-revision, into measuring-gpui/zed,
# which git ignores, and applies measuring-gpui/gpui-frame-timings.patch to it. `build` builds the app in release
# for `linux`, or on Linux for `macos`, `ios` or `ios-simulator` with the rust-lld that comes with Rust against the
# SDKs that tools/setup-apple-linux.sh copied from the Mac (the simulator's SDK is copied the same way, by hand, to
# sdks/iPhoneSimulator.sdk). `share` builds it for an iPhone, told the listener of tools/iphone-measuring.sh, and
# shares it as com.maoniva.notebook.measuring.gpui through `tools/share-iphone.sh --measuring-gpui`, on a Serve
# port of its own; `share --stop` and `share --status` take that share down and say what it is.
#
# Usage: tools/gpui-measuring.sh setup | build linux|macos|ios|ios-simulator | share [--stop | --status]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
folder=$repository_root/measuring-gpui
usage="usage: $0 setup | build linux|macos|ios|ios-simulator | share [--stop | --status]"
sdks=${NOTEBOOK_APPLE_FOLDER:-${XDG_DATA_HOME:-$HOME/.local/share}/notebook-rust-apple}/sdks

build() {
    [ -d "$folder/zed/crates/gpui" ] || { echo "No GPUI checkout: run $0 setup" >&2; exit 1; }
    cd "$folder/app"
    case "$1" in
        linux) exec cargo build --locked --release ;;
        macos) target=aarch64-apple-darwin; sdk=MacOSX.sdk; platform=macos; minimum=12.0
            export MACOSX_DEPLOYMENT_TARGET=$minimum ;;
        ios) target=aarch64-apple-ios; sdk=iPhoneOS.sdk; platform=ios; minimum=17.0
            export IPHONEOS_DEPLOYMENT_TARGET=$minimum ;;
        ios-simulator) target=aarch64-apple-ios-sim; sdk=iPhoneSimulator.sdk; platform=ios-simulator; minimum=17.0
            export IPHONEOS_DEPLOYMENT_TARGET=$minimum ;;
        *) echo "$usage" >&2; exit 2 ;;
    esac
    [ -d "$sdks/$sdk" ] || { echo "No SDK at $sdks/$sdk" >&2; exit 1; }
    SDKROOT=$(cd "$sdks/$sdk" && pwd -P)
    export SDKROOT
    sdk_version=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["Version"])' \
        "$SDKROOT/SDKSettings.json")
    host_target=$(rustc -vV | sed -n 's/^host: //p')
    linker=$(rustc --print sysroot)/lib/rustlib/$host_target/bin/rust-lld
    upper=$(printf %s "$target" | tr 'a-z-' 'A-Z_')
    lower=$(printf %s "$target" | tr '-' '_')
    export "CC_$lower=clang" "AR_$lower=llvm-ar" "CARGO_TARGET_${upper}_LINKER=$linker"
    export "CARGO_TARGET_${upper}_RUSTFLAGS=-C linker-flavor=ld64.lld -C link-arg=-platform_version \
-C link-arg=$platform -C link-arg=$minimum -C link-arg=$sdk_version"
    exec cargo build --locked --release --target "$target"
}

case "${1:-}" in
    setup)
        revision=$(cat "$folder/zed-revision")
        if [ ! -d "$folder/zed/.git" ]; then
            git init --quiet "$folder/zed"
            git -C "$folder/zed" remote add origin https://github.com/zed-industries/zed.git
        fi
        git -C "$folder/zed" fetch --quiet --depth 1 origin "$revision"
        git -C "$folder/zed" checkout --quiet --force FETCH_HEAD
        git -C "$folder/zed" clean --quiet -fd crates
        git -C "$folder/zed" apply "$folder/gpui-frame-timings.patch"
        echo "GPUI is at $revision with gpui-frame-timings.patch applied, in $folder/zed"
        ;;
    build)
        [ $# -eq 2 ] || { echo "$usage" >&2; exit 2; }
        if [ -z "${LIVETREE_TASK_ID:-}${NOTEBOOK_GPUI_MEASURING_IN_TASK:-}" ]; then
            NOTEBOOK_GPUI_MEASURING_IN_TASK=1 exec livetree task --heavy -- "$0" build "$2"
        fi
        build "$2"
        ;;
    share)
        case "${2:-}" in
            --stop | --status) exec "$repository_root/tools/share-iphone.sh" --measuring-gpui - "$2" ;;
            '') ;;
            *) echo "$usage" >&2; exit 2 ;;
        esac
        listener=$("$repository_root/tools/iphone-measuring.sh" address)
        cd "$repository_root"
        NOTEBOOK_MEASURING_LISTENER=$listener \
            NOTEBOOK_MEASURING_BUILD="branch $(git symbolic-ref --quiet --short HEAD), commit $(git rev-parse --short HEAD), GPUI $(cut -c1-9 "$folder/zed-revision")" \
            "$0" build ios
        exec tools/share-iphone.sh --measuring-gpui "$listener" \
            --binary "$folder/app/target/aarch64-apple-ios/release/notebook-measuring-gpui"
        ;;
    *)
        echo "$usage" >&2
        exit 2
        ;;
esac
