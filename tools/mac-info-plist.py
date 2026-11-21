"""Writes the Info.plist of the macOS app bundle, for tools/bundle-mac.sh on the Mac and tools/bundle-mac-linux.sh.

It merges in the partial Info.plist that actool wrote for the icon, so both machines write the same keys.

Usage: python3 tools/mac-info-plist.py <Info.plist to write> <bundle identifier> <actool's partial Info.plist>
"""

import plistlib
import sys


def main():
    info_plist, identifier, icon_plist = sys.argv[1:]
    info = {
        "CFBundleIdentifier": identifier,
        "CFBundleName": "Notebook Rust",
        "CFBundleDisplayName": "Notebook Rust",
        "CFBundleExecutable": "notebook-desktop",
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleVersion": "0.0.0",
        "CFBundleShortVersionString": "0.0.0",
        "CFBundleSupportedPlatforms": ["MacOSX"],
        "LSMinimumSystemVersion": "13.0",
        "LSApplicationCategoryType": "public.app-category.productivity",
        "NSHighResolutionCapable": True,
        "NSPrincipalClass": "NSApplication",
    }
    with open(icon_plist, "rb") as icon_file:
        info.update(plistlib.load(icon_file))
    with open(info_plist, "wb") as info_file:
        plistlib.dump(info, info_file)


if __name__ == "__main__":
    main()
