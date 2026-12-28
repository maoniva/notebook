#!/bin/sh
# Takes on the Mac the part of `livetree task speed` that can be measured there, with the large generated library:
# typing, through the host's driven window, since no key can be posted to the program from an agent's session
# (docs/machines.md); saving, through `measure-saving`, as on Linux; the Mac's two frame budgets, in three runs each
# of a scroll of the notebook view, a scroll of the note list and typing, the app driving itself in a scroll trace
# (`notebook-script-driver trace` and `frames`); and the cold open of the program, from process start to its first
# frame presented, on the first launch after an install, with the Metal shader caches emptied, and on a later launch
# (docs/research/macos-scrolling/cold-open.py). Scrolling against NSTextView is measured by
# tools/compare-scrolling-mac.sh, and the arrangements for a first use by tools/first-use-mac.sh.
#
# The window opens on the display marked for agents, leased alone, as tools/mac-agent-display.sh does. Typing and
# saving are reported against the budgets in xtask/src/speed_budgets.rs by `cargo xtask speed --logs`, and the frame
# budgets and cold opens against the same file's, which `cargo xtask speed-budget` prints; the logs stay in
# /var/tmp/notebook-rust/speed-mac. It fails when any is over its budget.
#
# Run it at the top level, not inside another livetree task: it builds, then leases the display alone for itself, and
# a lease asked from inside another livetree task is not granted, so the tool stops.
#
# A Mac on battery draws slower, so the tool warns of one at the start and at the end.
#
# Usage: tools/speed-mac.sh
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
logs_folder=/var/tmp/notebook-rust/speed-mac
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$logs_folder"
cold_open_launches=10
cold_open_launches_after_install=5
frame_runs="notebook-view-scroll note-list-scroll typing"
runs_of_each=3

cd "$repository_root"
. tools/mac-agent-display.sh
if [ -z "${NOTEBOOK_AGENT_DISPLAY_ASKED:-}" ]; then
    cargo build --locked --release -j 2 -p notebook-desktop -p notebook-test-support -p notebook-script-driver \
        -p xtask --bin notebook-desktop --bin generate-library --bin measure-saving --bin save-viewport-anchor \
        --bin notebook-script-driver --bin xtask
fi
on_agent_display --exclusive "$0" "$@"

warn_when_on_battery() {
    case $(pmset -g batt) in
    *"'Battery Power'"*) echo "WARNING: the Mac is on battery, so a missed budget may be the Mac's and not the app's" ;;
    esac
}
warn_when_on_battery

large_library=$(target/release/generate-library large --if-missing | tail -n 1)
rm -rf "$logs_folder"
mkdir -p "$logs_folder/typing" "$logs_folder/saving" "$logs_folder/frames"
for measured in typing saving; do
    cp "$large_library" "$logs_folder/$measured/library.sqlite"
    target/release/save-viewport-anchor large "$logs_folder/$measured/library.sqlite" 121 4100
done

run_on_agent_display target/release/notebook-script-driver type "$logs_folder/typing/library.sqlite" \
    "$logs_folder/typing/typing.log"
sleep 1.5
target/release/measure-saving "$logs_folder/saving/library.sqlite" >"$logs_folder/saving/saving.log"
over=0
cargo xtask speed typing saving --logs "$logs_folder" || over=1

echo
drawing_budget=$(target/release/xtask speed-budget mac-frame-drawing)
refreshes_budget=$(target/release/xtask speed-budget mac-refreshes-without-a-frame)
for run in $frame_runs; do
    number=1
    while [ "$number" -le "$runs_of_each" ]; do
        library=$logs_folder/frames/$run-$number.sqlite
        cp "$large_library" "$library"
        target/release/save-viewport-anchor large "$library" 121 4100
        sleep 1.5
        NOTEBOOK_FRAME_LOG=1 run_on_agent_display target/release/notebook-script-driver trace "$run" app "$library" \
            "$logs_folder/frames/$run-$number-trace.txt" >/dev/null 2>"$logs_folder/frames/$run-$number-frame-log.txt" ||
            { echo "$run, run $number: the trace was not recorded"; over=1; }
        target/release/notebook-script-driver frames "$logs_folder/frames/$run-$number-trace.txt" "$drawing_budget" \
            "$refreshes_budget" || over=1
        number=$((number + 1))
    done
done

# Holds the median of a run of cold-open.py to the budget `cargo xtask speed-budget` prints for it. A run that fails,
# or ends with no median, is over its budget.
hold_cold_open() {
    budget=$(target/release/xtask speed-budget "$1")
    shift
    measured=0
    python3 docs/research/macos-scrolling/cold-open.py target/release/notebook-desktop "$large_library" "$@" \
        >"$logs_folder/cold-open.txt" || measured=$?
    cat "$logs_folder/cold-open.txt"
    median=$(tail -n 1 "$logs_folder/cold-open.txt" | sed -n 's/^median \([0-9.]*\)$/\1/p')
    if [ "$measured" -ne 0 ] || [ -z "$median" ]; then
        echo "${budget%%=*}: no median was measured"
        over=1
    elif awk -v median="$median" -v budget="${budget#*=}" 'BEGIN { exit !(median + 0 <= budget + 0) }'; then
        echo "${budget%%=*}: the median $median ms is within ${budget#*=} ms"
    else
        echo "${budget%%=*}: the median $median ms is over ${budget#*=} ms"
        over=1
    fi
}

echo
hold_cold_open mac-cold-open-after-install "$cold_open_launches_after_install" after-install --first
echo
hold_cold_open mac-cold-open-later-launch "$cold_open_launches" later-launch
warn_when_on_battery
exit "$over"
