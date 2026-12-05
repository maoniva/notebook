#!/bin/sh
# Makes the iOS app bundle "Notebook" (com.maoniva.notebook) from a notebook-ios binary, with the icon
# from assets/icon and the licences from assets/licences in Licences. Without --device the bundle is for the simulator and signed ad hoc. With --device it is for an
# iPhone and signed for development with an Xcode-managed provisioning profile whose application identifier covers
# com.maoniva.notebook, and the certificate in the keychain that the profile names. The build number,
# CFBundleVersion, is 0 unless --build-number gives another whole number; iOS takes a bundle with a higher one as an
# update of an installed one. With --identifier the bundle takes another identifier, such as
# com.maoniva.notebook.scenarios for the text input scenarios, so that it is installed beside the app and never
# over it; that bundle is made from a notebook-ios-scenarios binary, which holds the hooks the scenarios drive, and
# the binary goes into the bundle under the name notebook-ios either way. With --starter-library, the bundle carries that library file as starter-library.sqlite, which the app
# copies into its data folder when it starts with no library there.
#
# Usage: tools/bundle-ios.sh [--device] [--build-number <n>] [--identifier <identifier>]
#        [--starter-library <library file>] <notebook-ios binary> <app bundle to make, ending in .app>
set -eu

app_identifier=com.maoniva.notebook
profiles_folder="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
repository_root=$(cd "$(dirname "$0")/.." && pwd)
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"

usage="usage: $0 [--device] [--build-number <n>] [--identifier <identifier>] [--starter-library <library file>] <notebook-ios binary> <app bundle to make, ending in .app>"
platform=simulator
build_number=0
starter_library=""
if [ "${1:-}" = "--device" ]; then
    platform=device
    shift
fi
if [ "${1:-}" = "--build-number" ] && [ $# -ge 2 ]; then
    build_number=$2
    shift 2
fi
if [ "${1:-}" = "--identifier" ] && [ $# -ge 2 ]; then
    app_identifier=$2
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
if [ $# -ne 2 ]; then
    echo "$usage" >&2
    exit 2
fi
binary=$1
bundle=$2
case "$bundle" in
    *.app) ;;
    *) echo "$bundle does not end in .app" >&2; exit 2 ;;
esac
refuse_protected_data_folder "$bundle"

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

if [ "$platform" = device ]; then
    supported_platform=iPhoneOS
    actool_platform=iphoneos
else
    supported_platform=iPhoneSimulator
    actool_platform=iphonesimulator
fi

rm -rf "$bundle"
mkdir -p "$bundle"
cp "$binary" "$bundle/notebook-ios"
mkdir -p "$bundle/Licences"
cp "$repository_root"/assets/licences/*.txt "$bundle/Licences/"
[ -z "$starter_library" ] || cp "$starter_library" "$bundle/starter-library.sqlite"
xcrun actool "$repository_root/assets/icon/AppIcon.icon" --compile "$bundle" --platform "$actool_platform" \
    --minimum-deployment-target 17.0 --target-device iphone --target-device ipad --app-icon AppIcon \
    --output-partial-info-plist "$scratch/icon.plist" >/dev/null
python3 "$repository_root/tools/ios-info-plist.py" "$bundle/Info.plist" "$app_identifier" "$build_number" \
    "$supported_platform" "$scratch/icon.plist"

if [ "$platform" = simulator ]; then
    codesign --force --sign - "$bundle"
    echo "Made $bundle for the simulator"
    exit 0
fi

identities=$(security find-identity -v -p codesigning)
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
chosen_profile=""
chosen_rank=0
for profile in "$profiles_folder"/*.mobileprovision; do
    [ -f "$profile" ] || continue
    security cms -D -i "$profile" > "$scratch/profile.plist" 2>/dev/null || continue
    profile_answer=$(python3 - "$scratch/profile.plist" "$app_identifier" "$now" <<'PYTHON'
import hashlib, plistlib, sys
profile = plistlib.load(open(sys.argv[1], "rb"))
app_identifier, now = sys.argv[2], sys.argv[3]
team = profile["TeamIdentifier"][0]
covered = profile["Entitlements"].get("application-identifier", "")
expires = profile["ExpirationDate"].strftime("%Y-%m-%dT%H:%M:%SZ")
if "iOS" not in profile.get("Platform", []) or expires <= now:
    sys.exit(0)
if covered == f"{team}.{app_identifier}":
    rank = 2
elif covered == f"{team}.*":
    rank = 1
else:
    sys.exit(0)
for certificate in profile.get("DeveloperCertificates", []):
    print(rank, team, hashlib.sha1(certificate).hexdigest().upper())
PYTHON
)
    while read -r rank team certificate; do
        [ -n "$certificate" ] || continue
        if printf '%s\n' "$identities" | grep -q "$certificate" && [ "$rank" -gt "$chosen_rank" ]; then
            chosen_profile=$profile
            chosen_rank=$rank
            chosen_team=$team
            chosen_certificate=$certificate
        fi
    done <<ANSWER
$profile_answer
ANSWER
done
if [ -z "$chosen_profile" ]; then
    echo "No provisioning profile in '$profiles_folder' covers $app_identifier with a certificate in the keychain." >&2
    echo "Open any iOS project in Xcode with the team signed in once, so Xcode makes its team profile." >&2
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
codesign --force --timestamp=none --sign "$chosen_certificate" --entitlements "$scratch/entitlements.plist" "$bundle"
codesign --verify --strict "$bundle"
echo "Made $bundle for a device, signed with $chosen_certificate and the profile $(basename "$chosen_profile")"
