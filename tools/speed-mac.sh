#!/bin/sh
# Takes on the Mac the part of `livetree task speed` that can be measured there, with the large generated library:
# typing, through the host's driven window, since no key can be posted to the program from an agent's session
# (docs/machines.md); saving, through `measure-saving`, as on Linux; and the cold open of the program on a later
# launch, from process start to its first frame presented (docs/research/macos-scrolling/cold-open.py). Scrolling,
# reading and the cold open on a first launch are measured elsewhere: scrolling on macOS by its scroll traces, the
# first launch, which compiles the graphics card's shaders, by ticket #78 (ADR 0010).
#
# The window opens on the display marked for agents, leased alone, as tools/mac-agent-display.sh does. Typing and
# saving are reported against the budgets in xtask/src/speed_budgets.rs by `cargo xtask speed --logs`; the logs stay in
# /var/tmp/notebook-rust/speed-mac.
#
# Run it at the top level, `livetree task --medium --requires-display agent --exclusive -- tools/speed-mac.sh`: a
# lease of the display alone asked from inside another livetree task, as `livetree task speed` would ask it, is not
# granted, and the tool stops.
#
# Usage: tools/speed-mac.sh
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
logs_folder=/var/tmp/notebook-rust/speed-mac
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$logs_folder"
cold_open_launches=10

cd "$repository_root"
. tools/mac-agent-display.sh
cargo build --locked --release -j 2 -p notebook-desktop -p notebook-test-support -p notebook-script-driver \
    --bin notebook-desktop --bin generate-library --bin measure-saving --bin save-viewport-anchor \
    --bin notebook-script-driver
on_agent_display --exclusive "$0" "$@"

large_library=$(target/release/generate-library large --if-missing | tail -n 1)
rm -rf "$logs_folder"
mkdir -p "$logs_folder/typing" "$logs_folder/saving"
for measured in typing saving; do
    cp "$large_library" "$logs_folder/$measured/library.sqlite"
    target/release/save-viewport-anchor large "$logs_folder/$measured/library.sqlite" 121 4100
done

run_on_agent_display target/release/notebook-script-driver type "$logs_folder/typing/library.sqlite" \
    "$logs_folder/typing/typing.log"
sleep 1.5
target/release/measure-saving "$logs_folder/saving/library.sqlite" >"$logs_folder/saving/saving.log"
cargo xtask speed typing saving --logs "$logs_folder"

echo
python3 docs/research/macos-scrolling/cold-open.py target/release/notebook-desktop "$large_library" \
    "$cold_open_launches" later-launch
