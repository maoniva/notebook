#!/bin/sh
# Runs scripts against the real program on the Mac, through the script driver, which opens a window of the native
# macOS host for each script on the display marked for agents, which it leases (tools/mac-agent-display.sh), and
# counts a script only once its window was seen there. The driver gives the host each step's input inside the
# program and saves every frame the host presents. The window ignores the mouse and never takes the keyboard, and
# closes when its script ends. Each script's frames, frame log and report go to its own folder under NOTEBOOK_DRIVEN_FOLDER, which is
# /var/tmp/notebook-rust/driven unless set, and the frames of a script that passes are removed. A script that runs under
# another platform's host abilities is not run. Each comparison with a stored image is skipped and counted, since Core Text draws the
# glyphs and a stored image holds FreeType's.
# Run it through `livetree task drive`, with script names after `--`.
#
# Usage: tools/drive-mac.sh [script-name ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
scripts_folder="$repository_root/crates/notebook-test-support/scripts"
output_root=${NOTEBOOK_DRIVEN_FOLDER:-/var/tmp/notebook-rust/driven}
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$output_root"

cd "$repository_root"
. tools/mac-agent-display.sh
cargo build --locked -j 2 -p notebook-script-driver --bin notebook-script-driver

if [ "$#" -eq 0 ]; then
    set -- $(ls "$scripts_folder" | sed -n 's/\.script$//p')
fi
on_agent_display "$0" "$@"

mkdir -p "$output_root"
passed=0
failed=0
not_run=0
skipped_images=0
for name in "$@"; do
    output_folder="$output_root/$name"
    rm -rf "$output_folder"
    status=0
    run_on_agent_display target/debug/notebook-script-driver "$scripts_folder/$name.script" "$output_folder" ||
        status=$?
    case "$status" in
        0)
            passed=$((passed + 1))
            skipped=$(sed -n 's/.*: passed, \([0-9]*\) stored images skipped;.*/\1/p' "$output_folder/report.txt" | tail -n 1)
            skipped_images=$((skipped_images + ${skipped:-0}))
            ;;
        3 | 4) not_run=$((not_run + 1)) ;;
        *) failed=$((failed + 1)) ;;
    esac
done

echo "Scripts passed: $passed, failed: $failed, not run on this host: $not_run; stored images skipped, since Core Text draws the glyphs: $skipped_images"
[ "$failed" -eq 0 ] && [ "$passed" -gt 0 ]
