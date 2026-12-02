# Sourced by the tools that build and sign the Apple apps on Linux, after they set repository_root. It names the
# folder that holds what was copied from the Mac once (the SDKs and the icon as actool compiled it) and the key that
# says which compiled icon belongs to the checkout's assets/icon. `choose_apple_platform <ios|macos>` sets what
# differs between the two apps.
#
# The folder is in the home folder, not under /var/tmp, whose files systemd-tmpfiles deletes 30 days after they were
# last used: that would take a header the build has not read lately out of the SDK and break a later build.

apple_folder=${NOTEBOOK_APPLE_FOLDER:-${XDG_DATA_HOME:-$HOME/.local/share}/notebook-rust-apple}
mac_host=${NOTEBOOK_MAC_HOST:-avinoam.local}
signing_folder=${NOTEBOOK_SIGNING_FOLDER:-$HOME/.config/notebook-rust-signing}
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$apple_folder"
refuse_protected_data_folder "$signing_folder"
ios_sdk_link=$apple_folder/sdks/iPhoneOS.sdk
mac_sdk_link=$apple_folder/sdks/MacOSX.sdk

# Writes the certificate of signing.p12 in the signing folder, opened with its password in p12-password, to the
# file given, in DER, or fails saying which file is missing or unreadable.
signing_certificate() {
    for file in signing.p12 p12-password; do
        [ -f "$signing_folder/$file" ] || { echo "$signing_folder/$file is missing" >&2; exit 1; }
    done
    openssl pkcs12 -in "$signing_folder/signing.p12" -passin "file:$signing_folder/p12-password" -nokeys -clcerts \
        -out "$1.pem" 2>/dev/null \
        || openssl pkcs12 -legacy -in "$signing_folder/signing.p12" -passin "file:$signing_folder/p12-password" \
            -nokeys -clcerts -out "$1.pem" 2>/dev/null \
        || { echo "openssl cannot read the certificate in $signing_folder/signing.p12 with its password" >&2; exit 1; }
    openssl x509 -in "$1.pem" -outform der -out "$1"
    rm -f "$1.pem"
}

# Prints a short hash of every file under assets/icon with its path, so that a changed icon gives a new key.
icon_key() {
    (cd "$repository_root/assets/icon" && find . -type f -print | LC_ALL=C sort | while IFS= read -r file; do
        sha256sum "$file"
    done) | sha256sum | cut -c1-16
}

ios_icon_folder() {
    printf '%s/icons/ios-%s\n' "$apple_folder" "$(icon_key)"
}

mac_icon_folder() {
    printf '%s/icons/macos-%s\n' "$apple_folder" "$(icon_key)"
}

# Sets apple_platform, xcrun_sdk (xcrun's name for the SDK), sdk_prefix (the start of the SDK folder's name),
# sdk_link, icon_folder and actool_arguments for one platform, or fails with the usage given as its second argument.
choose_apple_platform() {
    apple_platform=${1:-}
    case "$apple_platform" in
        ios)
            xcrun_sdk=iphoneos
            sdk_prefix=iPhoneOS
            sdk_link=$ios_sdk_link
            icon_folder=$(ios_icon_folder)
            actool_arguments="--platform iphoneos --minimum-deployment-target 17.0 --target-device iphone \
--target-device ipad"
            ;;
        macos)
            xcrun_sdk=macosx
            sdk_prefix=MacOSX
            sdk_link=$mac_sdk_link
            icon_folder=$(mac_icon_folder)
            actool_arguments="--platform macosx --minimum-deployment-target 13.0 --target-device mac"
            ;;
        *) echo "$2" >&2; exit 2 ;;
    esac
}
