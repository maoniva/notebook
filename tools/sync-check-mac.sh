#!/bin/sh
# Runs on the Mac: opens a test bundle's program on a library under /var/tmp/notebook-rust/, syncing with the server
# NOTEBOOK_SYNC_SERVER names, for the seconds given, then stops it and says what its library file holds of sync. The
# program runs in the owner's login session (tools/in-login-session.sh), where it reaches iCloud Keychain, and its
# window opens on the display marked for agents (tools/mac-agent-display.sh). It must be a developer build, which
# syncs with an address from the environment through the test key stores `com.maoniva.notebook.test-library-key` and
# `…test-device-key`, bundled under another identifier than the app's by `tools/bundle-mac-linux.sh --identifier`,
# so it never reaches the owner's library key or the app the owner uses. It refuses a bundle of the app's identifier,
# a library outside /var/tmp/notebook-rust/ or inside an app's data folder, and runs while no notebook-desktop runs.
# It fails when the program ends before its seconds, as when it did not start. It needs livetree on the PATH, and
# sources mac-env.sh beside it when it is not, so a folder it was copied into with mac-env.sh, mac-agent-display.sh,
# in-login-session.sh, protected-data-folders.sh and protected-data-folders.txt runs it under nohup from an ssh shell.
# What the file holds of sync it reads through read-sync-library, built for the Mac and copied beside it, since only
# the sync engine reads the engine's tables.
#
# Usage: NOTEBOOK_SYNC_SERVER=<address> tools/sync-check-mac.sh <test bundle .app> <library file> <seconds> <frame log>
set -eu

usage="usage: NOTEBOOK_SYNC_SERVER=<address> $0 <test bundle .app> <library file> <seconds> <frame log>"
[ $# -eq 4 ] || { echo "$usage" >&2; exit 2; }
[ -n "${NOTEBOOK_SYNC_SERVER:-}" ] || { echo "$usage" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
tools_folder=$here
. "$tools_folder/protected-data-folders.sh"
bundle=$1
library=$2
seconds=$3
frame_log=$4
[ -x "$here/read-sync-library" ] ||
    { echo "Refused: $here lacks read-sync-library, which this script needs beside it" >&2; exit 1; }
case "$seconds" in
    '' | *[!0-9]*) echo "$usage" >&2; exit 2 ;;
esac
identifier=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$bundle/Contents/Info.plist")
case "$identifier" in
    com.maoniva.notebook.?*) ;;
    *) echo "Refused: $bundle is $identifier, not a test bundle beside the app" >&2; exit 1 ;;
esac
refuse_protected_data_folder "$library"
case "$library" in
    /var/tmp/notebook-rust/?* | /private/var/tmp/notebook-rust/?*) ;;
    *) echo "Refused: $library is not under /var/tmp/notebook-rust/" >&2; exit 1 ;;
esac

if ! command -v livetree >/dev/null 2>&1 && [ -r "$here/mac-env.sh" ]; then
    . "$here/mac-env.sh"
fi
command -v livetree >/dev/null 2>&1 ||
    { echo "Refused: livetree is not on PATH; copy tools/mac-env.sh beside this script, which finds it" >&2; exit 1; }
. "$here/mac-agent-display.sh"
on_agent_display "$0" "$@"

if pgrep -x notebook-desktop >/dev/null; then
    echo "Refused: a notebook-desktop is already running" >&2
    exit 1
fi
"$here/in-login-session.sh" env HOST_WINDOW_REGION="$HOST_WINDOW_REGION" NOTEBOOK_SYNC_SERVER="$NOTEBOOK_SYNC_SERVER" \
    NOTEBOOK_FRAME_LOG=1 sh -c '"$1" "$2" 2>"$3" & program=$!; sleep "$4"
        kill "$program" || { echo "the program ended before its $4 seconds; see $3" >&2; exit 1; }
        wait "$program" || true' \
    sh "$bundle/Contents/MacOS/notebook-desktop" "$library" "$frame_log" "$seconds"

"$here/read-sync-library" "$library"
sqlite3 "file:$library?mode=ro" \
    "SELECT 'queued changes: ' || count(*) FROM unsynced_changes;
     SELECT 'blocks: ' || count(*) FROM blocks;"
