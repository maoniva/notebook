#!/bin/sh
# Installs the iOS app bundle made by `tools/bundle-ios.sh --device` on an iPhone through devicectl, puts a library
# file where the program looks when no file is named (Library/Application Support/com.avinoam.notebook-rust/
# library.sqlite in the app's own data container), and launches the app once. A library already there is kept
# unless --replace-library is given, which removes com.avinoam.notebook-rust and its container first. The iPhone is
# the one paired iOS device, or the one NOTEBOOK_DEVICE names by its UDID. It refuses any bundle whose identifier is
# not com.avinoam.notebook-rust, and touches no other app or container on the phone.
#
# Usage: tools/install-iphone.sh [--replace-library] <Notebook Rust .app for a device> <library file>
set -eu

app_identifier=com.avinoam.notebook-rust
library_destination="Library/Application Support/$app_identifier/library.sqlite"

replace_library=no
if [ "${1:-}" = "--replace-library" ]; then
    replace_library=yes
    shift
fi
if [ $# -ne 2 ]; then
    echo "usage: $0 [--replace-library] <Notebook Rust .app for a device> <library file>" >&2
    exit 2
fi
bundle=$1
library=$2

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

identifier=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$bundle/Info.plist" 2>/dev/null || true)
echo "About to install $bundle with the bundle identifier '$identifier'"
if [ "$identifier" != "$app_identifier" ]; then
    echo "Refused: the identifier is not $app_identifier" >&2
    exit 1
fi
codesign --verify --strict "$bundle"
[ -f "$bundle/embedded.mobileprovision" ] || { echo "$bundle is not signed for a device" >&2; exit 1; }
case "$library" in
    *com.avinoam.*) echo "Refused: $library lies in an app's data folder; name a file outside every one" >&2; exit 1 ;;
esac
[ -f "$library" ] || { echo "$library is not a file" >&2; exit 1; }

xcrun devicectl list devices --quiet --json-output "$scratch/devices.json" >/dev/null
device=$(python3 - "$scratch/devices.json" "${NOTEBOOK_DEVICE:-}" <<'PYTHON'
import json, sys
devices = json.load(open(sys.argv[1]))["result"]["devices"]
wanted = sys.argv[2]
phones = [
    device["hardwareProperties"]["udid"]
    for device in devices
    if device["hardwareProperties"].get("platform") == "iOS"
    and device["connectionProperties"].get("pairingState") == "paired"
    and wanted in ("", device["hardwareProperties"]["udid"])
]
print(phones[0] if len(phones) == 1 else "")
PYTHON
)
if [ -z "$device" ]; then
    echo "Found no single paired iPhone; name one by its UDID in NOTEBOOK_DEVICE" >&2
    exit 1
fi
security cms -D -i "$bundle/embedded.mobileprovision" > "$scratch/profile.plist"
if ! python3 -c 'import plistlib, sys; sys.exit(sys.argv[2] not in plistlib.load(open(sys.argv[1], "rb")).get("ProvisionedDevices", []))' \
    "$scratch/profile.plist" "$device"; then
    echo "The bundle's provisioning profile does not list the iPhone $device" >&2
    exit 1
fi
echo "The iPhone: $device"

app_installed() {
    xcrun devicectl device info apps --device "$device" --bundle-id "$app_identifier" --quiet \
        --json-output "$scratch/apps.json" >/dev/null
    python3 -c 'import json, sys; sys.exit(not json.load(open(sys.argv[1]))["result"]["apps"])' "$scratch/apps.json"
}

if [ "$replace_library" = yes ] && app_installed; then
    echo "Removing $app_identifier and its container to replace the library"
    xcrun devicectl device uninstall app --device "$device" "$app_identifier" --quiet
fi

library_present=no
if app_installed; then
    xcrun devicectl device info files --device "$device" --domain-type appDataContainer \
        --domain-identifier "$app_identifier" --quiet --json-output "$scratch/files.json" >/dev/null
    if grep -q "$library_destination\"" "$scratch/files.json"; then
        library_present=yes
    fi
fi

xcrun devicectl device install app --device "$device" "$bundle" --quiet
app_installed || { echo "$app_identifier is not on the iPhone after installing it" >&2; exit 1; }
echo "Installed $app_identifier on $device"

if [ "$library_present" = yes ]; then
    echo "Kept the library already in the app's container; --replace-library replaces it"
else
    xcrun devicectl device copy to --device "$device" --domain-type appDataContainer \
        --domain-identifier "$app_identifier" --source "$library" --destination "$library_destination" --quiet
    echo "Put $library in the app's container at $library_destination"
fi

xcrun devicectl device process launch --device "$device" --terminate-existing "$app_identifier" --quiet
echo "Launched $app_identifier on $device"
