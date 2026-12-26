#!/bin/sh
# Runs the program on a small generated library under a virtual X screen of its own, resizes its window in steps as
# a drag of its corner would and moves it, closes it and opens it again, and checks that it opens at that size and
# place. It also reads the window's place from the library file, and checks from the frame log that a frame was
# drawn during the resize, for a size the window passed through before its last, and that every frame presented
# while resizing was drawn for the size of the window it was presented in. The last step, once the window is still,
# changes only its height, and its frame must show kept images as an earlier frame drew them: kept images other than
# the root's, which a new size draws again, outlive the swapchain. The screen has no window
# manager, so the window has no frame and its position is the position of its inside. Run it through
# `livetree task window-place`. Each run writes to a folder of its own,
# /var/tmp/notebook-rust/worktrees/<checkout>/window-place/<time>-<process>/, unless a folder is given.
#
# The program is started with TZ=UTC, so that the dates it shows do not follow the machine's time zone.
#
# Usage: tools/window-place-linux.sh [output-folder]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/task-run-linux.sh"
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
screen_size=1600x1200
resize_steps="1150x870 1100x840 1050x810 1000x780 950x760 900x740"
expected_size=900x700
expected_position="150 100"

cd "$repository_root"
cargo build --locked --release -p notebook-desktop -p notebook-test-support --bin notebook-desktop \
    --bin generate-library
output_folder=${1:-$(new_run_folder window-place)}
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

launch() {
    env -u WAYLAND_DISPLAY -u TZDIR DISPLAY="$display" TZ=UTC NOTEBOOK_FRAME_LOG=1 \
        target/release/notebook-desktop "$output_folder/library.sqlite" 2>"$output_folder/$1" &
    app_pid=$!
    waited=0
    until grep -q "presented" "$output_folder/$1"; do
        sleep 0.1
        waited=$((waited + 1))
        [ "$waited" -lt 100 ] || { echo "the program presented no frame" >&2; exit 1; }
    done
    sleep 0.5
    window_id=$(find_window "$display" Notebook)
}

close() {
    DISPLAY="$display" tools/close-x11-window.py "$window_id"
    waited=0
    while kill -0 "$app_pid" 2>/dev/null; do
        sleep 0.1
        waited=$((waited + 1))
        [ "$waited" -lt 50 ] || { echo "The program did not end within 5 s of being asked to close" >&2; exit 1; }
    done
    wait "$app_pid" 2>/dev/null || true
    app_pid=""
}

geometry() {
    DISPLAY="$display" xdotool getwindowgeometry --shell "$window_id" |
        awk -F= '/^X=/{x=$2} /^Y=/{y=$2} /^WIDTH=/{w=$2} /^HEIGHT=/{h=$2} END{print x, y, w "x" h}'
}

launch frames.log
geometry_at_first_launch=$(geometry)
for size in $resize_steps; do
    DISPLAY="$display" xdotool windowsize "$window_id" "${size%x*}" "${size#*x}"
    sleep 0.05
done
sleep 0.5
DISPLAY="$display" xdotool windowsize "$window_id" "${expected_size%x*}" "${expected_size#*x}"
sleep 0.5
DISPLAY="$display" xdotool windowmove "$window_id" $expected_position
sleep 0.5
geometry_before_closing=$(geometry)
close

saved_place=$(python3 -I -c '
import sqlite3, sys
row = sqlite3.connect(sys.argv[1]).execute(
    "SELECT width, height, x, y, maximised FROM saved_window_places").fetchone()
print(row)' "$output_folder/library.sqlite")

launch frames-reopened.log
geometry_after_reopening=$(geometry)
ffmpeg -loglevel error -y -f x11grab -video_size "$screen_size" -i "$display" -frames:v 1 \
    "$output_folder/after-reopening.png"
close

frames_while_resizing=$(grep -c "sizes:" "$output_folder/frames.log" || true)
sizes_passed_through=$(echo "$resize_steps" | tr ' ' '\n')
frames_drawn_during_resize=$(grep -o "sizes: drawn_for=[0-9]*x[0-9]*" "$output_folder/frames.log" |
    sed 's/.*=//' | grep -cxF "$sizes_passed_through" || true)
frames_of_another_size=$(grep "sizes:" "$output_folder/frames.log" "$output_folder/frames-reopened.log" |
    awk '{ split($0, field, /[ =]/); drawn = ""; window = "";
           for (i = 1; i <= length(field); i++) {
               if (field[i] == "drawn_for") drawn = field[i + 1];
               if (field[i] == "window") window = field[i + 1];
           }
           if (drawn != window) print }')
kept_images_after_last_step=$(awk -v size="drawn_for=$expected_size" '
    / kept images:/ { kept = $0 }
    / sizes:/ && index($0, size " ") { print kept; exit }' "$output_folder/frames.log")
first_frame_reopened=$(grep -m 1 "sizes:" "$output_folder/frames-reopened.log")

echo "Window at the first launch (x y size): $geometry_at_first_launch"
echo "Window before closing: $geometry_before_closing"
echo "Window place in the library file (width, height, x, y, maximised): $saved_place"
echo "Window after opening again: $geometry_after_reopening"
echo "Frames presented at the first launch, with their sizes logged: $frames_while_resizing"
echo "Frames drawn during the resize, for a size before its last: $frames_drawn_during_resize"
echo "The first frame of the last size: $kept_images_after_last_step"
echo "First frame after opening again: $first_frame_reopened"
echo "Screenshot: $output_folder/after-reopening.png"
echo "Frame logs: $output_folder/frames.log $output_folder/frames-reopened.log"
if [ "$geometry_before_closing" != "$expected_position $expected_size" ]; then
    echo "The window was not resized to $expected_size and moved to $expected_position" >&2
    exit 1
fi
if [ "$frames_drawn_during_resize" -eq 0 ]; then
    echo "No frame was drawn during the resize: none of the first launch's frames was drawn for one of" \
        $sizes_passed_through >&2
    exit 1
fi
case "$kept_images_after_last_step" in
*" drawn_again=0 "* | *" only_composed=0 "* | "")
    echo "The first frame of $expected_size does not show the root drawn again beside kept images that outlived the" \
        "resize" >&2
    exit 1
    ;;
esac
if [ "$saved_place" != "(900, 700, 150, 100, 0)" ]; then
    echo "The library file does not hold the window's place" >&2
    exit 1
fi
if [ "$geometry_after_reopening" != "$expected_position $expected_size" ]; then
    echo "The window opened again at $geometry_after_reopening, not at $expected_position $expected_size" >&2
    exit 1
fi
case "$first_frame_reopened" in
*"drawn_for=$expected_size "*) ;;
*)
    echo "The first frame after opening again was not drawn for $expected_size" >&2
    exit 1
    ;;
esac
if [ -n "$frames_of_another_size" ]; then
    echo "Frames were presented that were drawn for another size than their window's:" >&2
    echo "$frames_of_another_size" >&2
    exit 1
fi
