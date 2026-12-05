#!/bin/sh
# Measures the Mac app's first use in each arrangement for a first use that the Mac has (tools/first-use-mac.py):
# nothing and the warm-up frame, since Skia keeps no pipelines on the Mac (docs/not-yet.md). Each arrangement is
# launched five times as the first launch after an install, with the system's Metal shader caches emptied, and five
# times as a later launch, for its cold open and the slowest frame after the first while the app scrolls, types and
# opens and closes each sidebar, driving itself. The windows open on the display marked for agents, leased alone
# (tools/mac-agent-display.sh), with the large generated library. The logs stay in /var/tmp/notebook-rust/first-use-mac.
#
# Run it at the top level: `tools/first-use-mac.sh [arrangement ...]`, nothing and warm-up-frame when none is named,
# with FIRST_USE_LAUNCHES set for other than five launches of each.
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
logs_folder=/var/tmp/notebook-rust/first-use-mac
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$logs_folder"
launches=${FIRST_USE_LAUNCHES:-5}

cd "$repository_root"
. tools/mac-agent-display.sh
if [ -z "${NOTEBOOK_AGENT_DISPLAY_ASKED:-}" ]; then
    livetree task --medium -- cargo build --locked --release -j 2 -p notebook-desktop --bin notebook-desktop \
        -p notebook-script-driver --bin notebook-script-driver -p notebook-test-support --bin generate-library \
        --bin save-viewport-anchor
fi
if [ "$#" -eq 0 ]; then
    set -- nothing warm-up-frame
fi
on_agent_display --exclusive "$0" "$@"

large_library=$(target/release/generate-library large --if-missing | tail -n 1)
rm -rf "$logs_folder"
mkdir -p "$logs_folder"
cp "$large_library" "$logs_folder/opened.sqlite"
target/release/save-viewport-anchor large "$logs_folder/opened.sqlite" 121 4100
python3 tools/first-use-mac.py target/release "$logs_folder/opened.sqlite" "$logs_folder" "$launches" "$@"
