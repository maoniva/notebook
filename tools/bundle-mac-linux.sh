#!/bin/sh
# Makes the macOS app bundle "Notebook" (com.maoniva.notebook) on Linux, as tools/bundle-mac.sh does on the
# Mac, from a notebook-desktop built by `tools/build-apple-linux.sh macos`. The icon is the one actool compiled on the
# Mac for this checkout's assets/icon (`tools/setup-apple-linux.sh macos`). The licences of what it links, Skia's among
# them, go in Contents/Resources/Licences from assets/licences.
#
# With a Mac development profile in the signing folder (~/.config/notebook-rust-signing unless
# NOTEBOOK_SIGNING_FOLDER names another), a .provisionprofile that tools/mac-signing-profile-wizard.sh has the owner
# put there, it signs for development as tools/bundle-ios-linux.sh does: it copies the profile into the bundle as
# Contents/embedded.provisionprofile and signs with signing.p12, claiming the app's identifier, the team and, when the
# profile allows it, the keychain access group of the app's identifier, so that the app reaches iCloud Keychain
# (docs/research/apple-synced-keychain.md). rcodesign's output, which names the certificate, goes only to signing.log
# in that folder. A profile there that does not fit (tools/choose-signing-profile.py) is an error. With no profile
# there it signs ad hoc, and the app keeps no secrets.
#
# It checks what Linux can of the signature: that it is ad hoc or names the profile's team, names the bundle's
# identifier, seals the Info.plist and the resources, and claims the app's identifier when signed for development.
# Only the Mac's codesign checks it in full (tools/mac-app-linux.sh install).
#
# With --identifier the bundle takes another identifier, such as com.maoniva.notebook.scenarios, for a test program
# that runs from its own folder beside the app and is never installed over it; signed for development, it claims the
# keychain access group of com.maoniva.notebook.test, which the test programs on the Mac and the iPhone share for the
# test key stores, and never the app's.
#
# Usage: tools/bundle-mac-linux.sh [--identifier <identifier>] <notebook-desktop binary> <app bundle to make, ending in .app>
set -eu

app_identifier=com.maoniva.notebook
repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
umask 077

usage="usage: $0 [--identifier <identifier>] <notebook-desktop binary> <app bundle to make, ending in .app>"
keychain_group_identifier=$app_identifier
if [ "${1:-}" = "--identifier" ] && [ $# -ge 2 ]; then
    case "$2" in
        com.maoniva.notebook) ;;
        com.maoniva.notebook.?*) app_identifier=$2; keychain_group_identifier=com.maoniva.notebook.test ;;
        *) echo "$usage" >&2; echo "The identifier must start with com.maoniva.notebook." >&2; exit 2 ;;
    esac
    shift 2
fi
[ $# -eq 2 ] || { echo "$usage" >&2; exit 2; }
binary=$1
bundle=$2
case "$bundle" in
    *.app) ;;
    *) echo "$bundle does not end in .app" >&2; exit 2 ;;
esac
refuse_protected_data_folder "$bundle"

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
mkdir -p "$bundle/Contents/Resources/Licences"
cp "$repository_root"/assets/licences/*.txt "$bundle/Contents/Resources/Licences/"
cp "$icon_folder/AppIcon.icns" "$icon_folder/Assets.car" "$bundle/Contents/Resources/"
python3 "$repository_root/tools/mac-info-plist.py" "$bundle/Contents/Info.plist" "$app_identifier" \
    "$icon_folder/partial-info.plist"

# Signs the bundle ad hoc and checks it, printing nothing.
sign_ad_hoc() {
    rcodesign sign --binary-identifier "$app_identifier" "$bundle" > "$scratch/signing.log" 2>&1 || {
        cat "$scratch/signing.log" >&2
        echo "rcodesign could not sign $bundle" >&2
        exit 1
    }
    rcodesign print-signature-info "$bundle/Contents/MacOS/notebook-desktop" > "$scratch/signature.txt"
    check_signature "flags: CodeSignatureFlags(ADHOC)"
}

# Signs the bundle for development with the profile chosen for the team, and checks it, with rcodesign's output in
# the signing log.
sign_for_development() {
    profile=$1
    team=$2
    allows_keychain_group=$3
    keychain_groups=""
    if [ "$allows_keychain_group" = yes ]; then
        keychain_groups="<key>keychain-access-groups</key>
    <array>
        <string>$team.$keychain_group_identifier</string>
    </array>"
    fi
    cp "$profile" "$bundle/Contents/embedded.provisionprofile"
    cat > "$scratch/entitlements.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>com.apple.application-identifier</key>
    <string>$team.$app_identifier</string>
    <key>com.apple.developer.team-identifier</key>
    <string>$team</string>
    $keychain_groups
</dict>
</plist>
PLIST
    signing_log=$signing_folder/signing.log
    if ! rcodesign sign --binary-identifier "$app_identifier" --p12-file "$signing_folder/signing.p12" \
        --p12-password-file "$signing_folder/p12-password" --entitlements-xml-file "$scratch/entitlements.plist" \
        --timestamp-url none "$bundle" > "$signing_log" 2>&1; then
        echo "rcodesign could not sign $bundle; its output is in $signing_log" >&2
        exit 1
    fi
    rcodesign verify "$bundle/Contents/MacOS/notebook-desktop" >> "$signing_log" 2>&1 \
        && grep -q 'no problems detected' "$signing_log" || {
        echo "rcodesign does not accept the signature of $bundle; its output is in $signing_log" >&2
        exit 1
    }
    rcodesign print-signature-info "$bundle/Contents/MacOS/notebook-desktop" > "$scratch/signature.txt"
    check_signature "apple_team_id: $team" "<key>com.apple.application-identifier</key>" \
        "<string>$team.$app_identifier</string>"
    grep -qF "flags: CodeSignatureFlags(ADHOC)" "$scratch/signature.txt" && {
        echo "rcodesign signed $bundle ad hoc, not with signing.p12; its output is in $signing_log" >&2
        exit 1
    }
    return 0
}

# Fails unless the signature rcodesign printed holds each line given and the hashes of the Info.plist and the
# resources. Only an ad hoc signature, which names no certificate, is printed on failure.
check_signature() {
    info_hash=$(sha256sum "$bundle/Contents/Info.plist" | cut -d ' ' -f 1)
    resources_hash=$(sha256sum "$bundle/Contents/_CodeSignature/CodeResources" | cut -d ' ' -f 1)
    for expected in "$@" "identifier: $app_identifier" "'Info (1): $info_hash'" "'Resources (3): $resources_hash'"; do
        grep -qF -- "$expected" "$scratch/signature.txt" && continue
        echo "The signature of $bundle lacks \"$expected\"" >&2
        if grep -qF "flags: CodeSignatureFlags(ADHOC)" "$scratch/signature.txt"; then
            cat "$scratch/signature.txt" >&2
        fi
        exit 1
    done
}

if ls "$signing_folder"/*.provisionprofile >/dev/null 2>&1; then
    signing_certificate "$scratch/certificate.der"
    now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
    chosen=$(python3 -I "$repository_root/tools/choose-signing-profile.py" OSX "$signing_folder" .provisionprofile \
        "$scratch/certificate.der" "$app_identifier" "$now")
    if [ -z "$chosen" ]; then
        echo "No Mac provisioning profile in $signing_folder covers $app_identifier, is in date and lists the" >&2
        echo "certificate in signing.p12: run tools/mac-signing-profile-wizard.sh, or remove the profiles there to" >&2
        echo "sign ad hoc." >&2
        exit 1
    fi
    chosen_profile=$(printf '%s' "$chosen" | cut -f 1)
    sign_for_development "$chosen_profile" "$(printf '%s' "$chosen" | cut -f 2)" "$(printf '%s' "$chosen" | cut -f 3)"
    echo "Made $bundle, signed for development with the profile $(basename "$chosen_profile")"
else
    sign_ad_hoc
    echo "Made $bundle, signed ad hoc: no Mac profile in $signing_folder, so the app keeps no secrets"
fi
