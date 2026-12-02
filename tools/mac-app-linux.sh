#!/bin/sh
# Builds the Mac app on Linux and puts it on the Mac, which builds nothing for it. Run it on Linux from the checkout
# of the branch to build, after `tools/setup-apple-linux.sh macos`.
#
# - `build` builds notebook-desktop for a Mac with Apple silicon (tools/build-apple-linux.sh macos, as a heavy livetree
#   task) and makes "Notebook.app" from it with tools/bundle-mac-linux.sh, signed and checked, at
#   target/aarch64-apple-darwin/release/Notebook.app: for development with the owner's Mac profile when the
#   signing folder holds one (tools/mac-signing-profile-wizard.sh), so that it reaches iCloud Keychain, and ad hoc
#   otherwise. It needs no connection to the Mac. `--binary <file>` takes
#   a notebook-desktop already built. `--with-sync-server` builds in the sync server's address from
#   config/sync-server (tools/built-in-sync-server.sh), never printing it, so the app syncs the library it opens with
#   the owner's real library key; without it the app has no address and syncs nothing.
# - `copy` copies that bundle over `ssh` into /var/tmp/notebook-rust/mac-app-from-linux/ on the Mac (NOTEBOOK_MAC_HOST,
#   avinoam.local unless set), with the tools the next two steps run there, replacing what an earlier copy left, and
#   checks it there with `codesign --verify --strict` and by the binary's checksum.
# - `install [--replace-library] <library file>` copies, then installs the copy with tools/install-mac.sh, which
#   refuses while the installed app is running and keeps a library already in place unless --replace-library is
#   given. It then checks the installed bundle with `codesign --verify --strict` and that its binary is the one Linux
#   built, by checksum.
# - `first-frame <library file>` copies, then opens the copy's program once on a copy of the library on the display
#   the owner marked for agents (tools/mac-agent-display.sh), waiting in livetree's queue for it. It fails unless the
#   window is on that display and the frame log says a frame was presented, and then stops that one program. The
#   frame log is kept at /var/tmp/notebook-rust/mac-app-from-linux/frames.log on the Mac.
# - `key-store-check` copies a bundle signed with a profile, then runs the copy's program once on the Mac in the
#   owner's login session (tools/in-login-session.sh) with NOTEBOOK_KEY_STORE_CHECK set. It opens no library and no
#   window: it writes a throwaway key in the test store com.maoniva.notebook.test-library-key, never the owner's
#   library keys, reads it back and deletes it, and prints each call and its answer without the key's bytes. It fails
#   unless the check passed.
#
# Usage: tools/mac-app-linux.sh build [--with-sync-server] [--binary <file>]
#        tools/mac-app-linux.sh copy
#        tools/mac-app-linux.sh install [--replace-library] <library file>
#        tools/mac-app-linux.sh first-frame <library file>
#        tools/mac-app-linux.sh key-store-check
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/apple-linux.sh"
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"

usage="usage: $0 build [--with-sync-server] [--binary <file>] | copy | install [--replace-library] <library file> | first-frame <library file> | key-store-check"
bundle="$repository_root/target/aarch64-apple-darwin/release/Notebook.app"
mac_folder=/var/tmp/notebook-rust/mac-app-from-linux
mac_bundle="$mac_folder/Notebook.app"
binary_in_bundle=Contents/MacOS/notebook-desktop

[ "$(uname -s)" = Linux ] || { echo "Run this on Linux" >&2; exit 1; }
step=${1:-}
[ $# -ge 1 ] && shift

build() {
    binary=""
    with_sync_server=""
    if [ "${1:-}" = --with-sync-server ]; then
        with_sync_server=--with-sync-server
        shift
    fi
    if [ "${1:-}" = --binary ] && [ $# -eq 2 ]; then
        binary=$2
    elif [ $# -ne 0 ]; then
        echo "$usage" >&2
        exit 2
    fi
    if [ -n "$binary" ]; then
        [ -f "$binary" ] || { echo "$binary is not a file" >&2; exit 1; }
        binary=$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")
    fi
    cd "$repository_root"
    if [ -z "$binary" ]; then
        branch=$(git symbolic-ref --quiet --short HEAD || echo "(no branch)")
        echo "Building notebook-desktop for the Mac from $branch at $(git rev-parse --short HEAD)"
        livetree task --heavy -- tools/build-apple-linux.sh $with_sync_server macos
        binary=target/aarch64-apple-darwin/release/notebook-desktop
    fi
    [ -f "$binary" ] || { echo "$binary is not a file" >&2; exit 1; }
    tools/bundle-mac-linux.sh "$binary" "$bundle"
    echo "Its binary's checksum is $(sha256sum "$bundle/$binary_in_bundle" | cut -d ' ' -f 1)"
}

# Copies the bundle and the tools that run on the Mac into a new folder there, which then takes the place of the
# folder an earlier copy left, and checks the copy.
copy() {
    [ -d "$bundle" ] || { echo "No bundle at $bundle: run $0 build first" >&2; exit 1; }
    built_checksum=$(sha256sum "$bundle/$binary_in_bundle" | cut -d ' ' -f 1)
    mkdir -p /var/tmp/notebook-rust/mac-app-from-linux
    staging=$(mktemp -d /var/tmp/notebook-rust/mac-app-from-linux/staging.XXXXXX)
    trap 'rm -rf "$staging"' EXIT
    cp -R "$bundle" "$staging/"
    cp "$repository_root/tools/install-mac.sh" "$repository_root/tools/mac-agent-display.sh" \
        "$repository_root/tools/first-frame-mac.sh" "$repository_root/tools/mac-env.sh" \
        "$repository_root/tools/in-login-session.sh" "$tools_folder/protected-data-folders.sh" \
        "$tools_folder/protected-data-folders.txt" "$repository_root/rust-toolchain.toml" "$staging/"
    ssh "$mac_host" "rm -rf $mac_folder.next && mkdir -p $mac_folder.next"
    tar -cf - -C "$staging" . | ssh "$mac_host" "tar -xf - -C $mac_folder.next"
    ssh "$mac_host" "rm -rf $mac_folder && mv $mac_folder.next $mac_folder"
    rm -rf "$staging"
    trap - EXIT
    copied_checksum=$(ssh "$mac_host" "codesign --verify --strict '$mac_bundle' && \
        shasum -a 256 '$mac_bundle/$binary_in_bundle'" | cut -d ' ' -f 1)
    [ "$copied_checksum" = "$built_checksum" ] || {
        echo "The binary on the Mac has the checksum '$copied_checksum', not $built_checksum" >&2
        exit 1
    }
    echo "Copied to $mac_host:$mac_bundle, which codesign accepts"
}

copy_library() {
    library=$1
    refuse_protected_data_folder "$library"
    [ -f "$library" ] || { echo "$library is not a file" >&2; exit 1; }
    scp -q "$library" "$mac_host:$mac_folder/library.sqlite"
}

install() {
    replace_library=""
    if [ "${1:-}" = --replace-library ]; then
        replace_library=--replace-library
        shift
    fi
    [ $# -eq 1 ] || { echo "$usage" >&2; exit 2; }
    [ -f "$1" ] || { echo "$1 is not a file" >&2; exit 1; }
    copy
    copy_library "$1"
    built_checksum=$(sha256sum "$bundle/$binary_in_bundle" | cut -d ' ' -f 1)
    # The Mac's own shell is zsh, so the steps run in sh, from a script sent on its standard input.
    ssh "$mac_host" sh -s <<SCRIPT
set -eu
cd $mac_folder
install_status=0
./install-mac.sh $replace_library "Notebook.app" library.sqlite > install.log || install_status=\$?
cat install.log
[ "\$install_status" -eq 0 ] || exit "\$install_status"
installed=\$(sed -n 's/^Installed \(.*\) (com\.maoniva\.notebook)\$/\1/p' install.log)
[ -n "\$installed" ] || { echo "install-mac.sh named no installed bundle" >&2; exit 1; }
codesign --verify --strict "\$installed"
installed_checksum=\$(shasum -a 256 "\$installed/$binary_in_bundle" | cut -d ' ' -f 1)
if [ "\$installed_checksum" != "$built_checksum" ]; then
    echo "The installed binary has the checksum \$installed_checksum, not $built_checksum, the one Linux built" >&2
    exit 1
fi
echo "codesign accepts \$installed, and its binary is the one Linux built ($built_checksum)"
SCRIPT
}

first_frame() {
    [ $# -eq 1 ] || { echo "$usage" >&2; exit 2; }
    [ -f "$1" ] || { echo "$1 is not a file" >&2; exit 1; }
    copy
    copy_library "$1"
    ssh "$mac_host" "cd $mac_folder && . ./mac-env.sh && ./first-frame-mac.sh '$mac_bundle' library.sqlite frames.log"
}

key_store_check() {
    [ -f "$bundle/Contents/embedded.provisionprofile" ] || {
        echo "The bundle at $bundle is signed ad hoc, which cannot reach the keychain: run" >&2
        echo "tools/mac-signing-profile-wizard.sh, then $0 build" >&2
        exit 1
    }
    copy
    ssh "$mac_host" "cd $mac_folder && ./in-login-session.sh env NOTEBOOK_KEY_STORE_CHECK=1 \
        '$mac_bundle/$binary_in_bundle'"
}

case "$step" in
    build) build "$@" ;;
    copy) [ $# -eq 0 ] || { echo "$usage" >&2; exit 2; }; copy ;;
    install) install "$@" ;;
    first-frame) first_frame "$@" ;;
    key-store-check) [ $# -eq 0 ] || { echo "$usage" >&2; exit 2; }; key_store_check ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
