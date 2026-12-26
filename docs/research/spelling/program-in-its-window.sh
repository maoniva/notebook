#!/bin/sh
# Builds program-in-its-window.m on the Mac and loads it into notebook-desktop, on a library of two lines, in a window
# on the display marked for agents. What it saw is printed and kept in <results folder> with its pictures, and the last
# line says whether the person's settings and dictionary are as they were. Run it from the root of a checkout, after
# `cargo build --release` of notebook-desktop and of notebook-test-support's generate-library.
#
# Usage: docs/research/spelling/program-in-its-window.sh <results folder>
set -eu
. tools/mac-env.sh
tools_folder=$PWD/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$1"
. tools/mac-agent-display.sh
on_agent_display "$0" "$@"
results=$1
rm -rf "$results"
mkdir -p "$results"
clang -dynamiclib -fobjc-arc -framework AppKit docs/research/spelling/program-in-its-window.m -o "$results/loaded.dylib"
printf 'Did you recieve it?\nEvery word is right.\n' >"$results/note.txt"
target/release/generate-library --text "$results/note.txt" --path "$results/library.sqlite" >/dev/null
state() {
    defaults export -g - | shasum
    ls -lR ~/Library/Spelling 2>&1 | shasum
}
before=$(state)
run_on_agent_display env PROGRAM_WINDOW_RESULTS="$results" DYLD_INSERT_LIBRARIES="$results/loaded.dylib" \
    target/release/notebook-desktop "$results/library.sqlite" >"$results/seen.txt" 2>&1
cat "$results/seen.txt"
if [ "$before" = "$(state)" ]; then
    echo "settings and dictionary as they were"
else
    echo "SETTINGS OR DICTIONARY CHANGED"
    exit 1
fi
