#!/bin/sh
# Builds an Apple app's program in release on Linux, into this checkout's own target folder: `ios` builds
# notebook-ios for an iPhone, at target/aarch64-apple-ios/release/notebook-ios, and `macos` builds notebook-desktop for
# a Mac with Apple silicon, at target/aarch64-apple-darwin/release/notebook-desktop. It links with the rust-lld that
# comes with Rust against the SDK that tools/setup-apple-linux.sh copied from the Mac, compiles the bundled SQLite
# with clang, and records the SDK's version in the binary with -platform_version, as Apple's linker does on the Mac:
# iOS and AppKit decide from that version which of their older behaviours the app gets. The lowest system version is
# the one a build on the Mac records: 17.0 for iOS, which tools/bundle-ios.sh builds with, and Rust's own default for
# macOS, since the Mac's build sets none. For iOS it names Foundation to the linker, which Skia's Metal code calls
# and rust-skia names only for macOS. A second argument names another program of the workspace to build for the
# platform in place of the app, such as notebook-script-driver for macOS, at the same place under its own name; one of
# a package's several programs is named with its package, as notebook-test-support/measure-slice-writing. Run it
# through livetree, as `livetree task --heavy -- <this> <platform> [program]`; outside a livetree job it refuses.
# With --test-program it builds the test program of the package named in place of a program, and runs nothing, so
# that a crate is shown to link for the platform; what follows the package goes to cargo, such as --features metal.
# With --debug it builds a developer build in place of the release, under target/<target>/debug, which reads
# NOTEBOOK_SYNC_SERVER at launch and so syncs through the test key stores. With --with-sync-server it builds in the
# sync server's address from config/sync-server (tools/built-in-sync-server.sh), so the program syncs through the
# app's own key stores; without it the build has no address built in, whatever the environment holds.
# NOTEBOOK_BUILD_FEATURES names cargo features to build the program with, such as `measuring` for the measuring build
# of notebook-ios (docs/installing.md, "The measuring build").
#
# Usage: tools/build-apple-linux.sh [--debug] [--with-sync-server] ios|macos [program]
#        tools/build-apple-linux.sh [--debug] --test-program ios|macos <package> [cargo arguments]
set -eu

[ -n "${LIVETREE_JOB_TOKEN:-}" ] || { echo "run it through livetree: livetree task --heavy -- $0 $*" >&2; exit 1; }

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"
. "$repository_root/tools/built-in-sync-server.sh"

usage="usage: $0 [--debug] [--with-sync-server] ios|macos [program]
       $0 [--debug] --test-program ios|macos <package> [cargo arguments]"
profile=--release
if [ "${1:-}" = "--debug" ]; then
    profile=
    shift
fi
with_sync_server=
if [ "${1:-}" = "--with-sync-server" ]; then
    with_sync_server=$1
    shift
fi
if [ "${1:-}" = "--test-program" ]; then
    shift
    [ $# -ge 2 ] || { echo "$usage" >&2; exit 2; }
    choose_apple_platform "$1" "$usage"
    package=$2
    shift 2
    set -- test --no-run --locked $profile -p "$package" "$@"
else
    [ $# -eq 1 ] || [ $# -eq 2 ] || { echo "$usage" >&2; exit 2; }
    choose_apple_platform "$1" "$usage"
    if [ "$apple_platform" = ios ]; then
        program=${2:-notebook-ios}
    else
        program=${2:-notebook-desktop}
    fi
    case "$program" in
        */*) package=${program%%/*}; program=${program#*/} ;;
        *) package=$program ;;
    esac
    set -- build --locked $profile -p "$package" --bin "$program" \
        ${NOTEBOOK_BUILD_FEATURES:+--features "$NOTEBOOK_BUILD_FEATURES"}
fi
[ -d "$sdk_link" ] || { echo "No $sdk_prefix SDK at $sdk_link: run tools/setup-apple-linux.sh $apple_platform" >&2; exit 1; }
for command in clang llvm-ar; do
    command -v "$command" >/dev/null || { echo "$command is missing: run tools/setup-linux.sh" >&2; exit 1; }
done

if [ -n "$with_sync_server" ]; then
    use_built_in_sync_server "$with_sync_server"
else
    use_no_built_in_sync_server
fi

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
-C link-arg=ios -C link-arg=$minimum_ios -C link-arg=$sdk_version -C link-arg=-framework -C link-arg=Foundation" \
        cargo "$@" --target aarch64-apple-ios
else
    minimum_macos=$(env -u MACOSX_DEPLOYMENT_TARGET rustc --print deployment-target --target aarch64-apple-darwin \
        | sed -n 's/^MACOSX_DEPLOYMENT_TARGET=//p')
    [ -n "$minimum_macos" ] || { echo "rustc named no default macOS deployment target" >&2; exit 1; }
    env -u MACOSX_DEPLOYMENT_TARGET SDKROOT="$sdk" \
        CC_aarch64_apple_darwin=clang AR_aarch64_apple_darwin=llvm-ar \
        CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER="$linker" \
        CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-C linker-flavor=ld64.lld -C link-arg=-platform_version \
-C link-arg=macos -C link-arg=$minimum_macos -C link-arg=$sdk_version" \
        cargo "$@" --target aarch64-apple-darwin
fi
