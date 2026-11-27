"""Writes the Info.plist of the iOS app bundle, for tools/bundle-ios.sh on the Mac and tools/bundle-ios-linux.sh.

It merges in the partial Info.plist that actool wrote for the icon, so both machines write the same keys. A bundle
identifier that ends in `.measuring` is the measuring build's (tools/iphone-measuring.sh): it is named "Measuring" on
the Home Screen and says why it reaches the local network, in case iOS asks before it posts its numbers. One that
ends in `.measuring.gpui` is the GPUI measuring app's (tools/gpui-measuring.sh): it is named "GPUI", names GPUI's
scene delegate and may turn on its side.

Usage: python3 tools/ios-info-plist.py <Info.plist to write> <bundle identifier> <build number>
       <iPhoneOS|iPhoneSimulator> <actool's partial Info.plist>
"""

import plistlib
import sys


def main():
    info_plist, identifier, build_number, supported_platform, icon_plist = sys.argv[1:]
    info = {
        "CFBundleIdentifier": identifier,
        "CFBundleName": "Notebook",
        "CFBundleDisplayName": "Notebook",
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
    if identifier.endswith(".measuring"):
        info["CFBundleDisplayName"] = "Measuring"
        info["NSLocalNetworkUsageDescription"] = "Posts frame timings to the listener on the tailnet."
    if identifier.endswith(".measuring.gpui"):
        info["CFBundleDisplayName"] = "GPUI"
        info["NSLocalNetworkUsageDescription"] = "Posts frame timings to the listener on the tailnet."
        info["UIApplicationSceneManifest"]["UISceneConfigurations"]["UIWindowSceneSessionRoleApplication"] = [
            {"UISceneConfigurationName": "Default Configuration", "UISceneDelegateClassName": "GPUIIosSceneDelegate"}
        ]
        info["UISupportedInterfaceOrientations"] = [
            "UIInterfaceOrientationPortrait",
            "UIInterfaceOrientationLandscapeLeft",
            "UIInterfaceOrientationLandscapeRight",
        ]
    with open(icon_plist, "rb") as icon_file:
        info.update(plistlib.load(icon_file))
    with open(info_plist, "wb") as info_file:
        plistlib.dump(info, info_file)


if __name__ == "__main__":
    main()
