#!/bin/sh
# Makes the iOS app bundle "Notebook" (com.maoniva.notebook) for an iPhone on Linux, as
# tools/bundle-ios.sh --device does on the Mac, from a notebook-ios built by tools/build-apple-linux.sh. The icon is
# the one actool compiled on the Mac for this checkout's assets/icon (tools/setup-apple-linux.sh), and the licences of
# what it links, Skia's among them, go in Licences from assets/licences. It signs for
# development with rcodesign and the owner's key in the signing folder (~/.config/notebook-rust-signing unless
# NOTEBOOK_SIGNING_FOLDER names another): signing.p12, its password in p12-password, and the provisioning profiles
# there, chosen by tools/bundle-ios.sh's rules (tools/choose-signing-profile.py). rcodesign's output, which names the certificate, goes only to
# signing.log in that folder. With --starter-library, the bundle carries that library file as
# starter-library.sqlite, which the app copies into its data folder when it starts with no library there. With
# --identifier the bundle takes another identifier, such as com.maoniva.notebook.scenarios for the program
# notebook-ios-scenarios, so that it is installed beside the app and never over it, as tools/bundle-ios.sh does; such
# a bundle claims the keychain access group of com.maoniva.notebook.test, which the test programs on the Mac and the
# iPhone share for the test key stores, and never the app's.
#
# Usage: tools/bundle-ios-linux.sh [--build-number <n>] [--identifier <identifier>] [--starter-library <library file>]
#        <notebook-ios binary> <app bundle to make, ending in .app>
set -eu

app_identifier=com.maoniva.notebook
repository_root=$(cd "$(dirname "$0")/.." && pwd)
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
. "$repository_root/tools/apple-linux.sh"
umask 077

usage="usage: $0 [--build-number <n>] [--identifier <identifier>] [--starter-library <library file>] <notebook-ios binary> <app bundle to make, ending in .app>"
build_number=0
starter_library=""
test_keychain_group=""
if [ "${1:-}" = "--build-number" ] && [ $# -ge 2 ]; then
    build_number=$2
    shift 2
fi
if [ "${1:-}" = "--identifier" ] && [ $# -ge 2 ]; then
    case "$2" in
        com.maoniva.notebook) ;;
        com.maoniva.notebook.?*) app_identifier=$2; test_keychain_group=com.maoniva.notebook.test ;;
        *) echo "$usage" >&2; echo "The identifier must start with com.maoniva.notebook." >&2; exit 2 ;;
    esac
    shift 2
fi
if [ "${1:-}" = "--starter-library" ] && [ $# -ge 2 ]; then
    starter_library=$2
    refuse_protected_data_folder "$starter_library"
    shift 2
    [ -f "$starter_library" ] || { echo "$starter_library is not a file" >&2; exit 2; }
fi
case "$build_number" in
    '' | *[!0-9]*) echo "$usage" >&2; echo "The build number must be a whole number" >&2; exit 2 ;;
esac
[ $# -eq 2 ] || { echo "$usage" >&2; exit 2; }
binary=$1
bundle=$2
case "$bundle" in
    *.app) ;;
    *) echo "$bundle does not end in .app" >&2; exit 2 ;;
esac
refuse_protected_data_folder "$bundle"

command -v rcodesign >/dev/null || { echo "rcodesign is missing: run tools/setup-linux.sh" >&2; exit 1; }
icon_folder=$(ios_icon_folder)
[ -f "$icon_folder/partial-info.plist" ] || {
    echo "No icon compiled for this assets/icon, which is new or changed: run tools/setup-apple-linux.sh ios" >&2
    exit 1
}
mkdir -p /var/tmp/notebook-rust/iphone-bundle
scratch=$(mktemp -d /var/tmp/notebook-rust/iphone-bundle/scratch.XXXXXX)
trap 'rm -rf "$scratch"' EXIT

rm -rf "$bundle"
mkdir -p "$bundle"
cp "$binary" "$bundle/notebook-ios"
mkdir -p "$bundle/Licences"
cp "$repository_root"/assets/licences/*.txt "$bundle/Licences/"
cp "$icon_folder/Assets.car" "$icon_folder"/AppIcon*.png "$bundle/"
[ -z "$starter_library" ] || cp "$starter_library" "$bundle/starter-library.sqlite"
python3 "$repository_root/tools/ios-info-plist.py" "$bundle/Info.plist" "$app_identifier" "$build_number" \
    iPhoneOS "$icon_folder/partial-info.plist"

signing_certificate "$scratch/certificate.der"
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
chosen=$(python3 -I "$repository_root/tools/choose-signing-profile.py" iOS "$signing_folder" .mobileprovision \
    "$scratch/certificate.der" "$app_identifier" "$now")
if [ -z "$chosen" ]; then
    echo "No provisioning profile in $signing_folder covers $app_identifier, is in date and lists the certificate" >&2
    echo "in signing.p12. Copy the team's profile from the Mac's" >&2
    echo "~/Library/Developer/Xcode/UserData/Provisioning Profiles there." >&2
    exit 1
fi
chosen_profile=$(printf '%s' "$chosen" | cut -f 1)
chosen_team=$(printf '%s' "$chosen" | cut -f 2)
keychain_groups=""
if [ -n "$test_keychain_group" ]; then
    keychain_groups="<key>keychain-access-groups</key>
    <array>
        <string>$chosen_team.$test_keychain_group</string>
    </array>"
fi

cp "$chosen_profile" "$bundle/embedded.mobileprovision"
cat > "$scratch/entitlements.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>application-identifier</key>
    <string>$chosen_team.$app_identifier</string>
    <key>com.apple.developer.team-identifier</key>
    <string>$chosen_team</string>
    <key>get-task-allow</key>
    <true/>
    $keychain_groups
</dict>
</plist>
PLIST
signing_log=$signing_folder/signing.log
if ! rcodesign sign --p12-file "$signing_folder/signing.p12" --p12-password-file "$signing_folder/p12-password" \
    --entitlements-xml-file "$scratch/entitlements.plist" --timestamp-url none "$bundle" > "$signing_log" 2>&1; then
    echo "rcodesign could not sign $bundle; its output is in $signing_log" >&2
    exit 1
fi
rcodesign verify "$bundle/notebook-ios" >> "$signing_log" 2>&1 && grep -q 'no problems detected' "$signing_log" || {
    echo "rcodesign does not accept the signature of $bundle; its output is in $signing_log" >&2
    exit 1
}
echo "Made $bundle for a device, signed for development with the profile $(basename "$chosen_profile")"
