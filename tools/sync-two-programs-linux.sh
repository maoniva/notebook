#!/bin/sh
# Runs two real desktop programs on Linux, each with a library file and a data folder of its own, syncing through the
# Worker at the address given, under a virtual X screen of their own on the software driver: text typed into a new
# note in the first must be in the second program's library file within a few seconds. The first program finds no
# library key in its data folder and starts a library, keeping its key in the test store, since an address from
# NOTEBOOK_SYNC_SERVER syncs through the test key stores; once its file is on that library, `tools/sync-library-key.py`
# copies its key to the second's data folder, as iCloud Keychain would carry it, and the second joins the library,
# dropping its own untouched starter notebook. `tools/sync-worker.sh contract` runs it after the contract scenarios,
# so it is part of `livetree task sync-worker`.
#
# Usage: tools/sync-two-programs-linux.sh <worker address> [output-folder]
set -eu

[ $# -ge 1 ] || { echo "usage: $0 <worker address> [output-folder]" >&2; exit 2; }
repository_root=$(cd "$(dirname "$0")/.." && pwd)
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
worker=$1
. "$repository_root/tools/worktree-scratch-folder.sh"
output_folder=${2:-$worktree_scratch_folder/sync-two-programs}
use_scratch_data_home "$output_folder"
screen_size=1200x900
typed_text="Synced through the Worker"
largest_wait_seconds=5

cd "$repository_root"
livetree task --heavy -- cargo build --locked -p notebook-desktop --bin notebook-desktop \
    -p notebook-test-support --bin read-sync-library

rm -rf "$output_folder"
mkdir -p "$output_folder/first/data" "$output_folder/second/data"

display_number_file="$output_folder/display-number"
xvfb_pid=""
first_pid=""
second_pid=""
stop_everything() {
    for pid in "$first_pid" "$second_pid" "$xvfb_pid"; do
        [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -f "$display_number_file"
}
trap stop_everything EXIT INT TERM

Xvfb -displayfd 3 -screen 0 "${screen_size}x24" -nolisten tcp 3>"$display_number_file" 2>"$output_folder/xvfb.log" &
xvfb_pid=$!
waited=0
while [ ! -s "$display_number_file" ]; do
    sleep 0.1
    waited=$((waited + 1))
    [ "$waited" -lt 100 ] || { echo "Xvfb did not start" >&2; exit 1; }
done
display=":$(cat "$display_number_file")"

start_program() {
    use_scratch_data_home "$output_folder/$1/data"
    env -u WAYLAND_DISPLAY DISPLAY="$display" NOTEBOOK_FRAME_LOG=1 NOTEBOOK_SYNC_SERVER="$worker" \
        target/debug/notebook-desktop "$output_folder/$1/library.sqlite" 2>"$output_folder/$1/frames.log" \
        >"$output_folder/$1/program-output.log" &
}

wait_for_frame() {
    waited=0
    until grep -q "presented" "$output_folder/$1/frames.log"; do
        sleep 0.1
        waited=$((waited + 1))
        [ "$waited" -lt 300 ] || { echo "the $1 program presented no frame" >&2; exit 1; }
    done
}

library_joined() {
    report=$(target/debug/read-sync-library "$output_folder/$1/library.sqlite") ||
        { echo "sync-two-programs: the $1 program's library file could not be read; logs in $output_folder" >&2; exit 1; }
    echo "$report" | sed -n 's/^joined: //p'
}

blocks_holding_text() {
    sqlite3 "file:$output_folder/$1/library.sqlite?mode=ro" \
        "SELECT count(*) FROM blocks WHERE text = '$typed_text'" 2>/dev/null || echo 0
}

start_program first
first_pid=$!
wait_for_frame first
first_window=$(DISPLAY="$display" xdotool search --sync --name "^Notebook$" | head -n 1)
waited=0
first_joined=$(library_joined first)
until [ "$first_joined" = 1 ]; do
    sleep 0.1
    waited=$((waited + 1))
    [ "$waited" -lt 300 ] || { echo "sync-two-programs: the first program started no library; logs in $output_folder" >&2; exit 1; }
    first_joined=$(library_joined first)
done
python3 tools/sync-library-key.py --store test-library-keys "$output_folder/first/data" "$output_folder/second/data"
start_program second
second_pid=$!
wait_for_frame second
sleep 3

DISPLAY="$display" xdotool windowfocus --sync "$first_window"
DISPLAY="$display" xdotool key --delay 50 ctrl+n
sleep 0.5
DISPLAY="$display" xdotool type --delay 30 "$typed_text"
typed_at=$(date +%s.%N)

until [ "$(blocks_holding_text second)" = 1 ]; do
    if python3 -c "import sys, time; sys.exit(time.time() - float(sys.argv[1]) <= 30)" "$typed_at"; then
        echo "sync-two-programs: the second program's library never held the typed text; logs in $output_folder" >&2
        exit 1
    fi
    sleep 0.1
done
took=$(python3 -c "import sys, time; print(f'{time.time() - float(sys.argv[1]):.1f}')" "$typed_at")
if [ "$(blocks_holding_text first)" != 1 ]; then
    echo "sync-two-programs: the first program's library does not hold the typed text; logs in $output_folder" >&2
    exit 1
fi
if python3 -c "import sys; sys.exit(float(sys.argv[1]) <= float(sys.argv[2]))" "$took" "$largest_wait_seconds"; then
    echo "sync-two-programs: the typed text took $took s to reach the second program, over $largest_wait_seconds s" >&2
    exit 1
fi
echo "sync-two-programs: the typed text reached the second program's library $took s after it was typed"
rm -rf "$output_folder"
