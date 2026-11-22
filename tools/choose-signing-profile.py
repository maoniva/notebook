#!/usr/bin/env python3
"""Chooses the provisioning profile an Apple app is signed with on Linux, for tools/bundle-ios-linux.sh and
tools/bundle-mac-linux.sh.

Of the profiles in the folder with the extension given (.mobileprovision for the iPhone, .provisionprofile for the
Mac), it keeps those for the platform (iOS or OSX) that are in date and list the certificate, and of them prefers one
whose application identifier is the team's identifier followed by the app's, then the team's wildcard. It prints the
chosen profile's path, its team and whether it allows the keychain access group of the app's identifier, separated by
tabs, or nothing when none fits. It reads each profile's signed contents with openssl and checks no signature, which
the device does when the app is installed.

Usage: tools/choose-signing-profile.py <iOS|OSX> <folder> <extension> <certificate.der> <app identifier> <now>
"""

import pathlib
import plistlib
import subprocess
import sys


def profile_contents(profile):
    decoded = subprocess.run(
        ["openssl", "smime", "-verify", "-noverify", "-inform", "der", "-in", str(profile)],
        capture_output=True,
        check=False,
    )
    if decoded.returncode != 0:
        return None
    try:
        return plistlib.loads(decoded.stdout)
    except plistlib.InvalidFileException:
        return None


def application_identifier(entitlements):
    return entitlements.get("application-identifier") or entitlements.get(
        "com.apple.application-identifier", ""
    )


def allows_group(allowed_groups, group):
    return any(allowed == group or (allowed.endswith("*") and group.startswith(allowed[:-1]))
               for allowed in allowed_groups)


def rank(contents, platform, certificate, app_identifier, now):
    if platform not in contents.get("Platform", []):
        return None
    if contents["ExpirationDate"].strftime("%Y-%m-%dT%H:%M:%SZ") <= now:
        return None
    if certificate not in contents.get("DeveloperCertificates", []):
        return None
    team = contents["TeamIdentifier"][0]
    entitlements = contents.get("Entitlements", {})
    covered = application_identifier(entitlements)
    group = f"{team}.{app_identifier}"
    allows = allows_group(entitlements.get("keychain-access-groups", []), group)
    if covered == group:
        return 2, team, allows
    if covered == f"{team}.*":
        return 1, team, allows
    return None


def main():
    if len(sys.argv) != 7:
        print(__doc__.strip().splitlines()[-1], file=sys.stderr)
        sys.exit(2)
    platform, folder, extension, certificate_file, app_identifier, now = sys.argv[1:]
    certificate = pathlib.Path(certificate_file).read_bytes()
    chosen = None
    for profile in sorted(pathlib.Path(folder).glob(f"*{extension}")):
        contents = profile_contents(profile)
        found = contents and rank(contents, platform, certificate, app_identifier, now)
        if found and (chosen is None or found[0] > chosen[1][0]):
            chosen = (profile, found)
    if chosen:
        profile, (_, team, allows) = chosen
        print(f"{profile}\t{team}\t{'yes' if allows else 'no'}")


main()
