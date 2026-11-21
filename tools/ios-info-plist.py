"""Writes the Info.plist of the iOS app bundle, for tools/bundle-ios.sh on the Mac and tools/bundle-ios-linux.sh.

It merges in the partial Info.plist that actool wrote for the icon, so both machines write the same keys.

Usage: python3 tools/ios-info-plist.py <Info.plist to write> <bundle identifier> <build number>
       <iPhoneOS|iPhoneSimulator> <actool's partial Info.plist>
"""

import plistlib
import sys


def main():
    info_plist, identifier, build_number, supported_platform, icon_plist = sys.argv[1:]
    info = {
        "CFBundleIdentifier": identifier,
        "CFBundleName": "Notebook Rust",
        "CFBundleDisplayName": "Notebook Rust",
        "CFBundleExecutable": "notebook-ios",
        "CFBundlePackageType": "APPL",
        "CFBundleVersion": build_number,
        "CFBundleShortVersionString": "0.0.0",
        "CFBundleSupportedPlatforms": [supported_platform],
        "LSRequiresIPhoneOS": True,
        "MinimumOSVersion": "17.0",
        "UIDeviceFamily": [1, 2],
        "UIRequiredDeviceCapabilities": ["arm64"],
        "UILaunchScreen": {},
        "CADisableMinimumFrameDurationOnPhone": True,
        "UIApplicationSceneManifest": {
            "UIApplicationSupportsMultipleScenes": False,
            "UISceneConfigurations": {
                "UIWindowSceneSessionRoleApplication": [
                    {"UISceneConfigurationName": "Default", "UISceneDelegateClassName": "HostSceneDelegate"}
                ]
            },
        },
    }
    with open(icon_plist, "rb") as icon_file:
        info.update(plistlib.load(icon_file))
    with open(info_plist, "wb") as info_file:
        plistlib.dump(info, info_file)


if __name__ == "__main__":
    main()
