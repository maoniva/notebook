#!/bin/sh
# Runs on the Mac, with the iPhone connected: checks sync between the Mac and the iPhone with test programs beside the
# apps, and measures writing a remote change on the iPhone. It waits, trying every 30 seconds for up to the minutes
# given, until the iPhone is unlocked and reachable, since iOS launches nothing on a locked phone. Then, with
# com.maoniva.notebook.scenarios installed on the phone (tools/bundle-ios-linux.sh --identifier):
#
# 1. It launches the phone's program three times with NOTEBOOK_MEASURE_SLICE_WRITING, on the slice-writing.sqlite
#    already copied into its data folder, keeping each console in slices-<n>.log.
# 2. It copies iphone-library.sqlite into the phone's program's data folder as its library file, opens the Mac's test program with
#    tools/sync-check-mac.sh on the Mac's library for the seconds given, launches the phone's program with the same
#    NOTEBOOK_SYNC_SERVER a few seconds later, and says how long the phone's notebooks took to reach the Mac's library
#    file. Then it copies the phone's library file back, with its -wal and -shm files, which hold what the phone
#    wrote since its last checkpoint, and says what it holds of the Mac's notebook.
#
# It fails with a line of its own when the Mac's program does not start or ends early, and when the scenarios app is
# not installed on the phone. The folder needs sync-check-mac.sh, mac-agent-display.sh, in-login-session.sh,
# protected-data-folders.sh, protected-data-folders.txt, read-sync-library built for the Mac, and mac-env.sh, which
# finds livetree, beside it, so it runs as it is from an ssh shell.
#
# Both programs sync through the test key stores, which iCloud Keychain carries between them in the keychain access
# group of com.maoniva.notebook.test, never the app's; the libraries are under /var/tmp/notebook-rust/ on the Mac and
# in the scenarios app's own container on the phone. It touches no other app or container on the phone. Start it
# under nohup and read sync-check-iphone.log in the folder given; its last line starts with `sync check:`.
#
# Usage: NOTEBOOK_SYNC_SERVER=<address> tools/sync-check-iphone.sh <folder> <minutes to wait> <seconds to sync>
set -eu

usage="usage: NOTEBOOK_SYNC_SERVER=<address> $0 <folder> <minutes to wait> <seconds to sync>"
[ $# -eq 3 ] || { echo "$usage" >&2; exit 2; }
[ -n "${NOTEBOOK_SYNC_SERVER:-}" ] || { echo "$usage" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
tools_folder=$here
. "$tools_folder/protected-data-folders.sh"
folder=$1
minutes=$2
seconds=$3
identifier=com.maoniva.notebook.scenarios
library_in_container="Library/Application Support/com.maoniva.notebook/library.sqlite"
device=${NOTEBOOK_DEVICE:-$(xcrun devicectl list devices 2>/dev/null | grep iPhone |
    grep -oE '[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}' | head -n 1)}
[ -n "$device" ] || { echo "sync check: no iPhone is paired"; exit 1; }
refuse_protected_data_folder "$folder"
cd "$folder"
for tool in sync-check-mac.sh mac-agent-display.sh in-login-session.sh mac-env.sh protected-data-folders.sh \
    protected-data-folders.txt; do
    [ -r "$here/$tool" ] || { echo "sync check: $here lacks $tool, which this script needs beside it"; exit 1; }
done
[ -x "$here/read-sync-library" ] ||
    { echo "sync check: $here lacks read-sync-library, built for the Mac, which this script needs beside it"; exit 1; }

launch() {
    xcrun devicectl device process launch --device "$device" --terminate-existing --console \
        --environment-variables "$1" "$identifier" > "$2" 2>&1
}

tries=0
until launch '{"NOTEBOOK_MEASURE_SLICE_WRITING": "1"}' slices-1.log; do
    if ! grep -q -e "Locked" -e "could not be established" -e "not connected" -e "unable to locate a device" \
        slices-1.log; then
        if xcrun devicectl device info apps --device "$device" --json-output apps.json > apps.log 2>&1 &&
            ! grep -q "\"$identifier\"" apps.json; then
            echo "sync check: $identifier is not installed on the iPhone; install it with xcrun devicectl device" \
                "install app (docs/installing.md)"
            exit 1
        fi
        echo "sync check: the phone's program did not run; see slices-1.log"
        exit 1
    fi
    tries=$((tries + 1))
    [ "$tries" -lt $((minutes * 2)) ] ||
        { echo "sync check: the iPhone stayed locked or out of reach for $minutes minutes"; exit 1; }
    sleep 30
done
echo "The iPhone is unlocked; measured slice writing once"
for run in 2 3; do
    launch '{"NOTEBOOK_MEASURE_SLICE_WRITING": "1"}' "slices-$run.log"
done
echo "Measured slice writing three times on the iPhone"

xcrun devicectl device copy to --device "$device" --domain-type appDataContainer --domain-identifier "$identifier" \
    --source iphone-library.sqlite --destination "$library_in_container" > copy-to.log 2>&1
"$here/sync-check-mac.sh" "$folder/Notebook Rust Scenarios.app" "$folder/library.sqlite" "$seconds" \
    "$folder/frames.log" > mac-run.log 2>&1 &
mac_run=$!
sleep 10
if ! kill -0 "$mac_run" 2>/dev/null; then
    wait "$mac_run" || true
    cat mac-run.log
    echo "sync check: the Mac's test program did not start; see mac-run.log"
    exit 1
fi
launched_at=$(date +%s)
launch "{\"NOTEBOOK_SYNC_SERVER\": \"$NOTEBOOK_SYNC_SERVER\"}" iphone-console.log &
console=$!
reached=""
while kill -0 "$mac_run" 2>/dev/null; do
    if [ -z "$reached" ] && [ "$(sqlite3 "file:$folder/library.sqlite?mode=ro" \
        "SELECT count(*) FROM notebooks WHERE name IN ('Journal', 'Recipes', 'Work')" 2>/dev/null || echo 0)" = 3 ]; then
        reached=$(( $(date +%s) - launched_at ))
    fi
    sleep 1
done
mac_status=0
wait "$mac_run" || mac_status=$?
kill "$console" 2>/dev/null || true
phone_program=$(xcrun devicectl device info processes --device "$device" 2>/dev/null |
    awk '/NotebookRustScenarios.app/ { print $1; exit }')
[ -z "$phone_program" ] || xcrun devicectl device process terminate --device "$device" --pid "$phone_program" \
    > terminate.log 2>&1 || true
cat mac-run.log
if [ "$mac_status" -ne 0 ]; then
    echo "sync check: the Mac's test program failed or ended before its $seconds seconds; see mac-run.log"
    exit 1
fi
rm -f iphone-after.sqlite iphone-after.sqlite-wal iphone-after.sqlite-shm
: > copy-from.log
for suffix in "" -wal -shm; do
    xcrun devicectl device copy from --device "$device" --domain-type appDataContainer \
        --domain-identifier "$identifier" --source "$library_in_container$suffix" \
        --destination "iphone-after.sqlite$suffix" >> copy-from.log 2>&1 ||
        [ -n "$suffix" ] ||
        { echo "sync check: the phone's library file could not be copied back; see copy-from.log"; exit 1; }
done
phone_holds=$(sqlite3 "file:$folder/iphone-after.sqlite?mode=ro" \
    "SELECT count(*) FROM notebooks WHERE name = 'Small generated notebook'" 2>/dev/null || echo 0)
phone_report=$("$here/read-sync-library" "$folder/iphone-after.sqlite") ||
    { echo "sync check: read-sync-library could not read the phone's library file"; exit 1; }
phone_joined=$(echo "$phone_report" | sed -n 's/^joined: //p')
echo "phone: joined $phone_joined, holds the Mac's notebook: $phone_holds"
echo "sync check: the phone's notebooks reached the Mac ${reached:-never} s after the phone's launch; the phone holds the Mac's notebook: $phone_holds"
