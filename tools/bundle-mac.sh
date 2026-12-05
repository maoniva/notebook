#!/bin/sh
# Makes the macOS app bundle "Notebook" (com.maoniva.notebook) from a notebook-desktop binary built for
# macOS, with the icon from assets/icon and the licences from assets/licences in Contents/Resources/Licences, marked
# as able to draw at the screen's full resolution, and signed ad hoc.
# tools/bundle-mac-linux.sh makes the same bundle on Linux.
#
# Usage: tools/bundle-mac.sh <notebook-desktop binary> <app bundle to make, ending in .app>
set -eu

app_identifier=com.maoniva.notebook
repository_root=$(cd "$(dirname "$0")/.." && pwd)
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"

if [ $# -ne 2 ]; then
    echo "usage: $0 <notebook-desktop binary> <app bundle to make, ending in .app>" >&2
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

rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$binary" "$bundle/Contents/MacOS/notebook-desktop"
mkdir -p "$bundle/Contents/Resources/Licences"
cp "$repository_root"/assets/licences/*.txt "$bundle/Contents/Resources/Licences/"
xcrun actool "$repository_root/assets/icon/AppIcon.icon" --compile "$bundle/Contents/Resources" \
    --platform macosx --minimum-deployment-target 13.0 --target-device mac --app-icon AppIcon \
    --output-partial-info-plist "$scratch/icon.plist" >/dev/null
python3 "$repository_root/tools/mac-info-plist.py" "$bundle/Contents/Info.plist" "$app_identifier" "$scratch/icon.plist"

codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
echo "Made $bundle"
