#!/bin/sh
# Builds the program and runs tools/end-to-end-linux.py on a copy of the small generated library, on a session bus,
# IBus and settings of its own under the output folder, so the desktop's own session is never touched. That goes
# through what a person does in the real program under a virtual X screen and fails when a step's rows, text or
# frame differ from what is expected. Run it through `livetree task end-to-end`; `-- --record` writes the stored
# frames in tools/end-to-end-frames/ anew from what the screen shows.
#
# Usage: tools/end-to-end-linux.sh [--record]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
output_folder=/var/tmp/notebook-rust/end-to-end
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"

cd "$repository_root"
cargo build --locked --release -p notebook-desktop -p notebook-test-support --bin notebook-desktop \
    --bin generate-library
small_library=$(target/release/generate-library small --if-missing)

rm -rf "$output_folder"
use_scratch_data_home "$output_folder/data"
mkdir -p "$output_folder/config" "$output_folder/runtime" "$output_folder/data" "$output_folder/cache"
chmod 700 "$output_folder/runtime"
cp "$small_library" "$output_folder/library.sqlite"

env XDG_CONFIG_HOME="$output_folder/config" XDG_RUNTIME_DIR="$output_folder/runtime" \
    XDG_CACHE_HOME="$output_folder/cache" \
    dbus-run-session -- sh -c 'exec python3 -I -u "$0" "$@" 2>&3' tools/end-to-end-linux.py "$output_folder" "$@" \
    3>&2 2>"$output_folder/session-bus.log"
