#!/bin/sh
# Makes the iOS app bundle "Notebook Rust" (com.avinoam.notebook-rust) from a notebook-ios binary, with the icon
# from assets/icon. Without --device the bundle is for the simulator and signed ad hoc. With --device it is for an
# iPhone and signed for development with an Xcode-managed provisioning profile whose application identifier covers
# com.avinoam.notebook-rust, and the certificate in the keychain that the profile names. The build number,
# CFBundleVersion, is 0 unless --build-number gives another whole number; iOS takes a bundle with a higher one as an
# update of an installed one. With --identifier the bundle takes another identifier, such as
# com.avinoam.notebook-rust.scenarios for the text input scenarios, so that it is installed beside the app and never
# over it.
#
# Usage: tools/bundle-ios.sh [--device] [--build-number <n>] [--identifier <identifier>] <notebook-ios binary>
#        <app bundle to make, ending in .app>
set -eu

app_identifier=com.avinoam.notebook-rust
profiles_folder="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
repository_root=$(cd "$(dirname "$0")/.." && pwd)

usage="usage: $0 [--device] [--build-number <n>] [--identifier <identifier>] <notebook-ios binary> <app bundle to make, ending in .app>"
platform=simulator
build_number=0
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
cat > "$bundle/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>$app_identifier</string>
    <key>CFBundleName</key>
    <string>Notebook Rust</string>
    <key>CFBundleDisplayName</key>
    <string>Notebook Rust</string>
    <key>CFBundleExecutable</key>
    <string>notebook-ios</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleVersion</key>
    <string>$build_number</string>
    <key>CFBundleShortVersionString</key>
    <string>0.0.0</string>
    <key>CFBundleSupportedPlatforms</key>
    <array>
        <string>$supported_platform</string>
    </array>
    <key>LSRequiresIPhoneOS</key>
    <true/>
    <key>MinimumOSVersion</key>
    <string>17.0</string>
    <key>UIDeviceFamily</key>
    <array>
        <integer>1</integer>
        <integer>2</integer>
    </array>
    <key>UIRequiredDeviceCapabilities</key>
    <array>
        <string>arm64</string>
    </array>
    <key>UILaunchScreen</key>
    <dict/>
    <key>UIApplicationSceneManifest</key>
    <dict>
        <key>UIApplicationSupportsMultipleScenes</key>
        <false/>
        <key>UISceneConfigurations</key>
        <dict>
            <key>UIWindowSceneSessionRoleApplication</key>
            <array>
                <dict>
                    <key>UISceneConfigurationName</key>
                    <string>Default</string>
                    <key>UISceneDelegateClassName</key>
                    <string>HostSceneDelegate</string>
                </dict>
            </array>
        </dict>
    </dict>
</dict>
</plist>
PLIST

xcrun actool "$repository_root/assets/icon/AppIcon.icon" --compile "$bundle" --platform "$actool_platform" \
    --minimum-deployment-target 17.0 --target-device iphone --target-device ipad --app-icon AppIcon \
    --output-partial-info-plist "$scratch/icon.plist" >/dev/null
/usr/libexec/PlistBuddy -c "Merge $scratch/icon.plist" "$bundle/Info.plist" >/dev/null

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
