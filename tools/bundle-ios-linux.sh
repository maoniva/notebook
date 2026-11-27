#!/bin/sh
# Makes the iOS app bundle "Notebook" (com.maoniva.notebook) for an iPhone on Linux, as
# tools/bundle-ios.sh --device does on the Mac, from a notebook-ios built by tools/build-apple-linux.sh. The icon is
# the one actool compiled on the Mac for this checkout's assets/icon (tools/setup-apple-linux.sh). It signs for
# development with rcodesign and the owner's key in the signing folder (~/.config/notebook-rust-signing unless
# NOTEBOOK_SIGNING_FOLDER names another): signing.p12, its password in p12-password, and the provisioning profiles
# there, chosen by tools/bundle-ios.sh's rules. rcodesign's output, which names the certificate, goes only to
# signing.log in that folder. With --starter-library, the bundle carries that library file as
# starter-library.sqlite, which the app copies into its data folder when it starts with no library there. With
# --measuring first, the bundle is the measuring build's, com.maoniva.notebook.measuring, which installs beside the
# app (tools/iphone-measuring.sh). With --measuring-gpui first, it is the GPUI measuring app's,
# com.maoniva.notebook.measuring.gpui (tools/gpui-measuring.sh), whose binary is kept under the name notebook-ios.
#
# Usage: tools/bundle-ios-linux.sh [--measuring] [--build-number <n>] [--starter-library <library file>]
#        <notebook-ios binary> <app bundle to make, ending in .app>
set -eu

app_identifier=com.maoniva.notebook
repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"
umask 077

usage="usage: $0 [--build-number <n>] [--starter-library <library file>] <notebook-ios binary> <app bundle to make, ending in .app>"
build_number=0
starter_library=""
if [ "${1:-}" = "--measuring" ]; then
    app_identifier=com.maoniva.notebook.measuring
    shift
elif [ "${1:-}" = "--measuring-gpui" ]; then
    app_identifier=com.maoniva.notebook.measuring.gpui
    shift
fi
if [ "${1:-}" = "--build-number" ] && [ $# -ge 2 ]; then
    build_number=$2
    shift 2
fi
if [ "${1:-}" = "--starter-library" ] && [ $# -ge 2 ]; then
    starter_library=$2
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

command -v rcodesign >/dev/null || { echo "rcodesign is missing: run tools/setup-linux.sh" >&2; exit 1; }
icon_folder=$(ios_icon_folder)
[ -f "$icon_folder/partial-info.plist" ] || {
    echo "No icon compiled for this assets/icon, which is new or changed: run tools/setup-apple-linux.sh ios" >&2
    exit 1
}
for file in signing.p12 p12-password; do
    [ -f "$signing_folder/$file" ] || { echo "$signing_folder/$file is missing" >&2; exit 1; }
done

mkdir -p /var/tmp/notebook-rust/iphone-bundle
scratch=$(mktemp -d /var/tmp/notebook-rust/iphone-bundle/scratch.XXXXXX)
trap 'rm -rf "$scratch"' EXIT

rm -rf "$bundle"
mkdir -p "$bundle"
cp "$binary" "$bundle/notebook-ios"
cp "$icon_folder/Assets.car" "$icon_folder"/AppIcon*.png "$bundle/"
[ -z "$starter_library" ] || cp "$starter_library" "$bundle/starter-library.sqlite"
python3 "$repository_root/tools/ios-info-plist.py" "$bundle/Info.plist" "$app_identifier" "$build_number" \
    iPhoneOS "$icon_folder/partial-info.plist"

openssl pkcs12 -in "$signing_folder/signing.p12" -passin "file:$signing_folder/p12-password" -nokeys -clcerts \
    -out "$scratch/certificate.pem" 2>/dev/null \
    || openssl pkcs12 -legacy -in "$signing_folder/signing.p12" -passin "file:$signing_folder/p12-password" \
        -nokeys -clcerts -out "$scratch/certificate.pem" 2>/dev/null \
    || { echo "openssl cannot read the certificate in $signing_folder/signing.p12 with its password" >&2; exit 1; }
openssl x509 -in "$scratch/certificate.pem" -outform der -out "$scratch/certificate.der"

now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
chosen_profile=""
chosen_rank=0
for profile in "$signing_folder"/*.mobileprovision; do
    [ -f "$profile" ] || continue
    openssl smime -verify -noverify -inform der -in "$profile" -out "$scratch/profile.plist" 2>/dev/null || continue
    profile_answer=$(python3 -I - "$scratch/profile.plist" "$scratch/certificate.der" "$app_identifier" "$now" \
        <<'PYTHON'
import plistlib, sys
profile = plistlib.load(open(sys.argv[1], "rb"))
certificate = open(sys.argv[2], "rb").read()
app_identifier, now = sys.argv[3], sys.argv[4]
team = profile["TeamIdentifier"][0]
covered = profile["Entitlements"].get("application-identifier", "")
expires = profile["ExpirationDate"].strftime("%Y-%m-%dT%H:%M:%SZ")
if "iOS" not in profile.get("Platform", []) or expires <= now:
    sys.exit(0)
if certificate not in profile.get("DeveloperCertificates", []):
    sys.exit(0)
if covered == f"{team}.{app_identifier}":
    print(2, team)
elif covered == f"{team}.*":
    print(1, team)
PYTHON
)
    rank=${profile_answer% *}
    if [ -n "$profile_answer" ] && [ "$rank" -gt "$chosen_rank" ]; then
        chosen_profile=$profile
        chosen_rank=$rank
        chosen_team=${profile_answer#* }
    fi
done
if [ -z "$chosen_profile" ]; then
    echo "No provisioning profile in $signing_folder covers $app_identifier, is in date and lists the certificate" >&2
    echo "in signing.p12. Copy the team's profile from the Mac's" >&2
    echo "~/Library/Developer/Xcode/UserData/Provisioning Profiles there." >&2
    exit 1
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
