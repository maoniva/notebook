#!/bin/sh
# Copies from the Mac what building an Apple app on Linux needs and Linux cannot make: the platform's SDK from Xcode,
# in a folder named by the SDK's version, and the icon as actool compiles it from this checkout's assets/icon for that
# platform, keyed by a hash of that folder. `ios` is for the iPhone app and `macos` for the Mac app. Run it once on
# Linux for each, and again when Xcode's SDK or the icon changes; tools/share-iphone.sh and tools/mac-app-linux.sh say
# when the icon has. What is already copied is kept. It needs `ssh` to the Mac (NOTEBOOK_MAC_HOST, avinoam.local
# unless set) and nothing else there: it builds nothing on the Mac and leaves nothing behind.
#
# Usage: tools/setup-apple-linux.sh ios|macos
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"

[ $# -eq 1 ] || { echo "usage: $0 ios|macos" >&2; exit 2; }
choose_apple_platform "$1" "usage: $0 ios|macos"
[ "$(uname -s)" = Linux ] || { echo "Run this on Linux" >&2; exit 1; }
mkdir -p "$apple_folder/sdks" "$apple_folder/icons"

sdk_version=$(ssh "$mac_host" "xcrun --sdk $xcrun_sdk --show-sdk-version")
case "$sdk_version" in
    '' | *[!0-9.]*) echo "The Mac named no $sdk_prefix SDK version (got '$sdk_version')" >&2; exit 1 ;;
esac
sdk=$apple_folder/sdks/$sdk_prefix$sdk_version.sdk
if [ -d "$sdk" ]; then
    echo "$sdk_prefix SDK $sdk_version: already copied"
else
    echo "Copying the $sdk_prefix SDK $sdk_version from $mac_host"
    partial=$apple_folder/sdks/.copying-$sdk_prefix
    rm -rf "$partial"
    mkdir -p "$partial"
    ssh "$mac_host" "cd \"\$(xcrun --sdk $xcrun_sdk --show-sdk-path)\" && tar --no-mac-metadata -cf - ." \
        | tar --warning=no-unknown-keyword -xf - -C "$partial"
    copied_version=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["Version"])' \
        "$partial/SDKSettings.json")
    [ "$copied_version" = "$sdk_version" ] || {
        echo "The copied SDK says version $copied_version, not $sdk_version" >&2
        exit 1
    }
    mv "$partial" "$sdk"
fi
ln -sfn "$sdk_prefix$sdk_version.sdk" "$sdk_link"

if [ -f "$icon_folder/partial-info.plist" ]; then
    echo "$apple_platform icon for this assets/icon: already compiled"
else
    echo "Compiling the $apple_platform icon on $mac_host"
    mac_scratch=$(ssh "$mac_host" 'mktemp -d /var/tmp/notebook-rust-apple-icon.XXXXXX')
    trap 'ssh "$mac_host" "rm -rf $mac_scratch"' EXIT
    tar -cf - -C "$repository_root/assets/icon" AppIcon.icon | ssh "$mac_host" "tar -xf - -C $mac_scratch"
    ssh "$mac_host" "cd $mac_scratch && mkdir compiled && xcrun actool AppIcon.icon --compile compiled \
        $actool_arguments --app-icon AppIcon --output-partial-info-plist compiled/partial-info.plist >/dev/null"
    partial=$icon_folder.copying
    rm -rf "$partial"
    mkdir -p "$partial"
    ssh "$mac_host" "tar -cf - -C $mac_scratch/compiled ." | tar --warning=no-unknown-keyword -xf - -C "$partial"
    mv "$partial" "$icon_folder"
fi
echo "Ready to build the $apple_platform app on Linux: $sdk and $icon_folder"
