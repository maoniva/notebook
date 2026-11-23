#!/bin/sh
# Makes the macOS app bundle "Notebook Rust" (com.avinoam.notebook-rust) on Linux, as tools/bundle-mac.sh does on the
# Mac, from a notebook-desktop built by `tools/build-apple-linux.sh macos`. The icon is the one actool compiled on the
# Mac for this checkout's assets/icon (`tools/setup-apple-linux.sh macos`). It signs the bundle ad hoc with rcodesign
# and checks what Linux can of the signature: that it is ad hoc, names the bundle's identifier and seals the
# Info.plist and the resources. Only the Mac's codesign checks it in full (tools/mac-app-linux.sh install).
#
# Usage: tools/bundle-mac-linux.sh <notebook-desktop binary> <app bundle to make, ending in .app>
set -eu

app_identifier=com.avinoam.notebook-rust
repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"

usage="usage: $0 <notebook-desktop binary> <app bundle to make, ending in .app>"
[ $# -eq 2 ] || { echo "$usage" >&2; exit 2; }
binary=$1
bundle=$2
case "$bundle" in
    *.app) ;;
    *) echo "$bundle does not end in .app" >&2; exit 2 ;;
esac

command -v rcodesign >/dev/null || { echo "rcodesign is missing: run tools/setup-linux.sh" >&2; exit 1; }
icon_folder=$(mac_icon_folder)
[ -f "$icon_folder/partial-info.plist" ] || {
    echo "No icon compiled for this assets/icon, which is new or changed: run tools/setup-apple-linux.sh macos" >&2
    exit 1
}

mkdir -p /var/tmp/notebook-rust/mac-bundle
scratch=$(mktemp -d /var/tmp/notebook-rust/mac-bundle/scratch.XXXXXX)
trap 'rm -rf "$scratch"' EXIT

rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$binary" "$bundle/Contents/MacOS/notebook-desktop"
cp "$icon_folder/AppIcon.icns" "$icon_folder/Assets.car" "$bundle/Contents/Resources/"
python3 "$repository_root/tools/mac-info-plist.py" "$bundle/Contents/Info.plist" "$app_identifier" \
    "$icon_folder/partial-info.plist"

rcodesign sign --binary-identifier "$app_identifier" "$bundle" > "$scratch/signing.log" 2>&1 || {
    cat "$scratch/signing.log" >&2
    echo "rcodesign could not sign $bundle" >&2
    exit 1
}
rcodesign print-signature-info "$bundle/Contents/MacOS/notebook-desktop" > "$scratch/signature.txt"
info_hash=$(sha256sum "$bundle/Contents/Info.plist" | cut -d ' ' -f 1)
resources_hash=$(sha256sum "$bundle/Contents/_CodeSignature/CodeResources" | cut -d ' ' -f 1)
for expected in "flags: CodeSignatureFlags(ADHOC)" "identifier: $app_identifier" "'Info (1): $info_hash'" \
    "'Resources (3): $resources_hash'"; do
    grep -qF -- "$expected" "$scratch/signature.txt" || {
        echo "The signature of $bundle lacks \"$expected\"; rcodesign says:" >&2
        cat "$scratch/signature.txt" >&2
        exit 1
    }
done
echo "Made $bundle, signed ad hoc"
