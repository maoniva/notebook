#!/bin/sh
# Copies from the Mac what building the iPhone app on Linux needs and Linux cannot make: the iOS SDK from Xcode, in
# a folder named by the SDK's version, and the icon as actool compiles it from this checkout's assets/icon, keyed by a
# hash of that folder. Run it once on Linux, and again when Xcode's SDK or the icon changes; tools/share-iphone.sh
# says when the icon has. What is already copied is kept. It needs `ssh` to the Mac (NOTEBOOK_MAC_HOST, avinoam.local
# unless set) and nothing else there: it builds nothing on the Mac and leaves nothing behind.
#
# Usage: tools/setup-apple-linux.sh ios
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"

[ "${1:-}" = ios ] && [ $# -eq 1 ] || { echo "usage: $0 ios" >&2; exit 2; }
[ "$(uname -s)" = Linux ] || { echo "Run this on Linux" >&2; exit 1; }
mkdir -p "$apple_folder/sdks" "$apple_folder/icons"

sdk_version=$(ssh "$mac_host" 'xcrun --sdk iphoneos --show-sdk-version')
case "$sdk_version" in
    '' | *[!0-9.]*) echo "The Mac named no iOS SDK version (got '$sdk_version')" >&2; exit 1 ;;
esac
sdk=$apple_folder/sdks/iPhoneOS$sdk_version.sdk
if [ -d "$sdk" ]; then
    echo "iOS SDK $sdk_version: already copied"
else
    echo "Copying the iOS SDK $sdk_version from $mac_host"
    partial=$apple_folder/sdks/.copying
    rm -rf "$partial"
    mkdir -p "$partial"
    ssh "$mac_host" 'cd "$(xcrun --sdk iphoneos --show-sdk-path)" && tar --no-mac-metadata -cf - .' \
        | tar --warning=no-unknown-keyword -xf - -C "$partial"
    copied_version=$(python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))["Version"])' \
        "$partial/SDKSettings.json")
    [ "$copied_version" = "$sdk_version" ] || {
        echo "The copied SDK says version $copied_version, not $sdk_version" >&2
        exit 1
    }
    mv "$partial" "$sdk"
fi
ln -sfn "iPhoneOS$sdk_version.sdk" "$ios_sdk_link"

icon_folder=$(ios_icon_folder)
if [ -f "$icon_folder/partial-info.plist" ]; then
    echo "iPhone icon for this assets/icon: already compiled"
else
    echo "Compiling the iPhone icon on $mac_host"
    mac_scratch=$(ssh "$mac_host" 'mktemp -d /var/tmp/notebook-rust-apple-icon.XXXXXX')
    trap 'ssh "$mac_host" "rm -rf $mac_scratch"' EXIT
    tar -cf - -C "$repository_root/assets/icon" AppIcon.icon | ssh "$mac_host" "tar -xf - -C $mac_scratch"
    ssh "$mac_host" "cd $mac_scratch && mkdir compiled && xcrun actool AppIcon.icon --compile compiled \
        --platform iphoneos --minimum-deployment-target 17.0 --target-device iphone --target-device ipad \
        --app-icon AppIcon --output-partial-info-plist compiled/partial-info.plist >/dev/null"
    partial=$icon_folder.copying
    rm -rf "$partial"
    mkdir -p "$partial"
    ssh "$mac_host" "tar -cf - -C $mac_scratch/compiled ." | tar --warning=no-unknown-keyword -xf - -C "$partial"
    mv "$partial" "$icon_folder"
fi
echo "Ready to build the iPhone app on Linux: $sdk and $icon_folder"
