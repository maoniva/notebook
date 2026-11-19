#!/bin/sh
# Installs the macOS app bundle made by tools/bundle-mac.sh as "Notebook Rust.app" in /Applications, or in
# ~/Applications when /Applications is not writable, and puts a library file where the program looks when no file is
# named: library.sqlite in ~/Library/Application Support/com.avinoam.notebook-rust. A library already there is kept
# unless --replace-library is given. It refuses any bundle whose identifier is not com.avinoam.notebook-rust, and
# never replaces an installed app with another identifier.
#
# Usage: tools/install-mac.sh [--replace-library] <Notebook Rust.app> <library file>
set -eu

app_identifier=com.avinoam.notebook-rust
app_name="Notebook Rust.app"
data_folder="$HOME/Library/Application Support/$app_identifier"

replace_library=no
if [ "${1:-}" = "--replace-library" ]; then
    replace_library=yes
    shift
fi
if [ $# -ne 2 ]; then
    echo "usage: $0 [--replace-library] <Notebook Rust.app> <library file>" >&2
    exit 2
fi
bundle=$1
library=$2

bundle_identifier() {
    /usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$1/Contents/Info.plist" 2>/dev/null || true
}

identifier=$(bundle_identifier "$bundle")
echo "About to install $bundle with the bundle identifier '$identifier'"
if [ "$identifier" != "$app_identifier" ]; then
    echo "Refused: the identifier is not $app_identifier" >&2
    exit 1
fi
codesign --verify --strict "$bundle"
case "$library" in
    *com.avinoam.*) echo "Refused: $library lies in an app's data folder; name a file outside every one" >&2; exit 1 ;;
esac
[ -f "$library" ] || { echo "$library is not a file" >&2; exit 1; }

if [ -w /Applications ]; then
    applications=/Applications
else
    applications="$HOME/Applications"
    mkdir -p "$applications"
fi
installed="$applications/$app_name"
if [ -e "$installed" ]; then
    installed_identifier=$(bundle_identifier "$installed")
    if [ "$installed_identifier" != "$app_identifier" ]; then
        echo "Refused: $installed holds '$installed_identifier', which this script never replaces" >&2
        exit 1
    fi
    if pgrep -f "$installed/Contents/MacOS/" >/dev/null; then
        echo "Refused: $installed is running; quit it and run this again" >&2
        exit 1
    fi
    rm -rf "$installed"
fi
ditto "$bundle" "$installed"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$installed"
echo "Installed $installed ($(bundle_identifier "$installed"))"

[ "$(basename "$data_folder")" = "$app_identifier" ] || exit 1
mkdir -p "$data_folder"
if [ -e "$data_folder/library.sqlite" ] && [ "$replace_library" = no ]; then
    echo "Kept the library already in $data_folder; --replace-library replaces it"
    exit 0
fi
cp "$library" "$data_folder/library.sqlite.copying"
rm -f "$data_folder/library.sqlite-journal" "$data_folder/library.sqlite-wal" "$data_folder/library.sqlite-shm"
mv "$data_folder/library.sqlite.copying" "$data_folder/library.sqlite"
echo "Put $library in $data_folder/library.sqlite"
