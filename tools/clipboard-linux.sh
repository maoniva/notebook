#!/bin/sh
# Runs the program on a small generated library under a virtual X screen of its own and checks its clipboard with
# xclip, another program on the same screen: text typed into a new note and copied reaches xclip as plain text, with
# the app's own format offered beside it, and plain text that xclip puts on the clipboard pastes into the note as
# blocks, which copying again gives back with the same heads. The screen has no window manager, so the window is
# given the keyboard's focus before the keys. Each run writes to a folder of its own,
# /var/tmp/notebook-rust/worktrees/<checkout>/clipboard/<time>-<process>/, unless a folder is given. Run it through
# `livetree task clipboard`.
#
# The program is started with TZ=UTC, so that the dates it shows do not follow the machine's time zone.
#
# Usage: tools/clipboard-linux.sh [output-folder]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/task-run-linux.sh"
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
screen_size=1200x900
typed_text="Plain text out"
pasted_text=$(printf 'Groceries\n- Bread\n\t- Whole wheat\n[x] Milk')

cd "$repository_root"
cargo build --locked --release -p notebook-desktop -p notebook-test-support --bin notebook-desktop \
    --bin generate-library
output_folder=${1:-$(new_run_folder clipboard)}
refuse_protected_data_folder "$output_folder"
use_scratch_data_home "$output_folder/data"

mkdir -p "$output_folder"
rm -f "$output_folder"/library.sqlite* "$output_folder"/*.log "$output_folder"/*.png
target/release/generate-library small --path "$output_folder/library.sqlite"

display_number_file="$output_folder/display-number"
xvfb_pid=""
app_pid=""
stop_everything() {
    [ -n "$app_pid" ] && kill "$app_pid" 2>/dev/null || true
    [ -n "$xvfb_pid" ] && kill "$xvfb_pid" 2>/dev/null || true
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

env -u WAYLAND_DISPLAY -u TZDIR DISPLAY="$display" TZ=UTC NOTEBOOK_FRAME_LOG=1 \
    target/release/notebook-desktop "$output_folder/library.sqlite" 2>"$output_folder/frames.log" \
    >"$output_folder/program-output.log" &
app_pid=$!
waited=0
until grep -q "presented" "$output_folder/frames.log"; do
    sleep 0.1
    waited=$((waited + 1))
    [ "$waited" -lt 100 ] || { echo "the program presented no frame" >&2; exit 1; }
done
sleep 0.5

keys() {
    DISPLAY="$display" xdotool key --delay 50 "$@"
    sleep 0.5
}

clipboard() {
    DISPLAY="$display" xclip -selection clipboard -o "$@"
}

window_id=$(find_window "$display" Notebook)
focus_window "$display" "$window_id"
keys ctrl+n
DISPLAY="$display" xdotool type --delay 50 "$typed_text"
keys ctrl+a ctrl+c
copied_out=$(clipboard)
copied_targets=$(clipboard -t TARGETS)

printf '%s' "$pasted_text" | DISPLAY="$display" xclip -selection clipboard -i
sleep 0.2
keys ctrl+a ctrl+v
keys ctrl+a ctrl+c
copied_again=$(clipboard)
ffmpeg -loglevel error -y -f x11grab -video_size "$screen_size" -i "$display" -frames:v 1 \
    "$output_folder/after-paste.png"

echo "Copied out, as xclip reads it: $copied_out"
echo "Targets offered beside it: $(echo "$copied_targets" | tr '\n' ' ')"
echo "Copied again after pasting xclip's text:"
echo "$copied_again"
echo "Screenshot: $output_folder/after-paste.png"
failed=0
if [ "$copied_out" != "$typed_text" ]; then
    echo "xclip read \"$copied_out\" from the clipboard, not \"$typed_text\"" >&2
    failed=1
fi
if ! echo "$copied_targets" | grep -qx "com.maoniva.notebook.fragment"; then
    echo "The app's own format was not offered beside the plain text" >&2
    failed=1
fi
if [ "$copied_again" != "$pasted_text" ]; then
    echo "The text xclip put on the clipboard did not paste into the note as blocks with the same heads" >&2
    failed=1
fi
exit "$failed"
