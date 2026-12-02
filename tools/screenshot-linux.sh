#!/bin/sh
# Runs the program on a copy of the large generated library under a virtual X screen of its own, and saves six
# screenshots: the first screen, the screen after ten clicks of the wheel, the screen after a click on the text,
# which puts the caret where it was clicked, the screen after the arrow keys move the caret, the screen after typing
# text with a Return in it, the screen after a drag across the text, which selects it, the screen after a click on
# the toolbar's bold control, which makes the selection bold (the toolbar shows when the drag's button is released,
# centred on the selection, above the line the press put the caret on), and the screen after the window is closed and the program opened again on the same library, which shows the typed text where the notebook
# was left, and then the screens before, during and after a drag of a list item in a new note of three bullets, which
# moves it to the end of its list. The library holds no sidebars the device kept, so the notes sidebar is open at the
# left of every screen, as at a first launch, and the text column lies beside it. With no window manager
# the window has no keyboard focus, so it is given the focus before the keys, which starts the caret blinking. It
# also counts the frames presented at launch, while nothing happens, after the wheel, after the click, after the
# keys, while typing, after the drag, after the click on bold and around the list drag, and fails if the program does not end by itself once asked to close.
# Run it through `livetree task screenshot`.
#
# Usage: tools/screenshot-linux.sh [output-folder]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/worktree-scratch-folder.sh"
output_folder=${1:-$worktree_scratch_folder/screenshots}
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$output_folder"
use_scratch_data_home "$output_folder/data"
screen_size=1200x900
wheel_clicks=10
click_place="603 452"
arrow_keys="Right Right Right Right Right Down Down Down"
typed_text="Typed here"
typed_after_return="on a line of its own"
drag_start="300 250"
drag_end="900 650"
bold_control_place="557 209"
list_marker_place="292 372"
list_drag_middle="292 402"
list_drag_end="292 432"

cd "$repository_root"
cargo build --locked --release -p notebook-desktop -p notebook-test-support --bin notebook-desktop \
    --bin generate-library
large_library=$(target/release/generate-library large --if-missing)

mkdir -p "$output_folder"
rm -f "$output_folder"/library.sqlite* "$output_folder"/*.png "$output_folder"/frames.log
cp "$large_library" "$output_folder/library.sqlite"

# How many bytes of text the library file holds in bold, from the spans of its blocks: nine bytes a span, its start
# and end as little-endian u32 and its formats, of which bold is the lowest bit.
bold_bytes() {
    python3 -I - "$1" <<'PY'
import sqlite3, sys
connection = sqlite3.connect(sys.argv[1])
total = 0
for (spans,) in connection.execute("SELECT spans FROM blocks"):
    for start in range(0, len(spans), 9):
        record = spans[start : start + 9]
        if record[8] & 1:
            total += int.from_bytes(record[4:8], "little") - int.from_bytes(record[0:4], "little")
print(total)
PY
}
bold_bytes_before=$(bold_bytes "$output_folder/library.sqlite")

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

frames() {
    grep -c "presented" "$output_folder/frames.log" || true
}

wait_for_frames() {
    waited=0
    until [ "$(frames)" -ge "$1" ]; do
        sleep 0.1
        waited=$((waited + 1))
        [ "$waited" -lt 100 ] || { echo "the program presented no frame $1" >&2; exit 1; }
    done
}

screenshot() {
    ffmpeg -loglevel error -y -f x11grab -video_size "$screen_size" -i "$display" -frames:v 1 "$output_folder/$1"
}

env -u WAYLAND_DISPLAY DISPLAY="$display" NOTEBOOK_FRAME_LOG=1 \
    target/release/notebook-desktop "$output_folder/library.sqlite" 2>"$output_folder/frames.log" &
app_pid=$!

wait_for_frames 1
sleep 1
frames_at_launch=$(frames)
screenshot first-screen.png

sleep 2
frames_while_idle=$(($(frames) - frames_at_launch))

DISPLAY="$display" xdotool mousemove 600 450 click --repeat "$wheel_clicks" --delay 50 4
sleep 1
frames_after_wheel=$(($(frames) - frames_at_launch - frames_while_idle))
screenshot after-wheel.png

DISPLAY="$display" xdotool mousemove $click_place click 1
sleep 0.2
frames_after_click=$(($(frames) - frames_at_launch - frames_while_idle - frames_after_wheel))
screenshot after-click.png

DISPLAY="$display" xdotool search --sync --name "^Notebook$" windowfocus --sync
sleep 0.2
frames_on_focus=$(($(frames) - frames_at_launch - frames_while_idle - frames_after_wheel - frames_after_click))
DISPLAY="$display" xdotool key --delay 50 $arrow_keys
sleep 0.2
frames_after_keys=$(($(frames) - frames_at_launch - frames_while_idle - frames_after_wheel - frames_after_click -
    frames_on_focus))
screenshot after-keys.png

frames_before_typing=$(frames)
DISPLAY="$display" xdotool type --delay 50 "$typed_text"
DISPLAY="$display" xdotool key --delay 50 Return
DISPLAY="$display" xdotool type --delay 50 "$typed_after_return"
sleep 0.2
frames_after_typing=$(($(frames) - frames_before_typing))
screenshot after-typing.png

frames_before_drag=$(frames)
sleep 0.6
DISPLAY="$display" xdotool mousemove $drag_start mousedown 1
sleep 0.1
DISPLAY="$display" xdotool mousemove $drag_end mouseup 1
sleep 0.2
frames_after_drag=$(($(frames) - frames_before_drag))
screenshot after-drag.png

frames_before_bold=$(frames)
DISPLAY="$display" xdotool mousemove $bold_control_place click 1
sleep 0.2
frames_after_bold=$(($(frames) - frames_before_bold))
screenshot after-toolbar-bold.png

window_id=$(DISPLAY="$display" xdotool search --name "^Notebook$" | head -n 1)
DISPLAY="$display" tools/close-x11-window.py "$window_id"
waited=0
while kill -0 "$app_pid" 2>/dev/null; do
    sleep 0.1
    waited=$((waited + 1))
    [ "$waited" -lt 50 ] || { echo "The program did not end within 5 s of being asked to close" >&2; exit 1; }
done
wait "$app_pid" 2>/dev/null || true
app_pid=""
bold_bytes_after=$(bold_bytes "$output_folder/library.sqlite")

env -u WAYLAND_DISPLAY DISPLAY="$display" NOTEBOOK_FRAME_LOG=1 \
    target/release/notebook-desktop "$output_folder/library.sqlite" 2>"$output_folder/frames-reopened.log" &
app_pid=$!
waited=0
until grep -q "presented" "$output_folder/frames-reopened.log"; do
    sleep 0.1
    waited=$((waited + 1))
    [ "$waited" -lt 100 ] || { echo "the reopened program presented no frame" >&2; exit 1; }
done
sleep 1
screenshot after-reopening.png

DISPLAY="$display" xdotool search --sync --name "^Notebook$" windowfocus --sync
DISPLAY="$display" xdotool key --delay 50 ctrl+n
DISPLAY="$display" xdotool type --delay 50 "One"
DISPLAY="$display" xdotool key --delay 50 Return
DISPLAY="$display" xdotool type --delay 50 "Two"
DISPLAY="$display" xdotool key --delay 50 Return
DISPLAY="$display" xdotool type --delay 50 "Three"
DISPLAY="$display" xdotool key --delay 50 ctrl+a ctrl+shift+8
sleep 0.3
screenshot before-list-drag.png
frames_before_list_drag=$(grep -c "presented" "$output_folder/frames-reopened.log" || true)
DISPLAY="$display" xdotool mousemove $list_marker_place mousedown 1
DISPLAY="$display" xdotool mousemove $list_drag_middle
sleep 0.1
DISPLAY="$display" xdotool mousemove $list_drag_end
sleep 0.3
screenshot during-list-drag.png
DISPLAY="$display" xdotool mouseup 1
sleep 0.4
frames_after_list_drag=$(($(grep -c "presented" "$output_folder/frames-reopened.log" || true) - frames_before_list_drag))
screenshot after-list-drag.png
kill "$app_pid"
wait "$app_pid" 2>/dev/null || true
app_pid=""
saved_text_found=$(cat "$output_folder"/library.sqlite* | grep -a -c "$typed_after_return" || true)

echo "Frames presented at launch: $frames_at_launch"
echo "Frames presented in 2 s with nothing happening: $frames_while_idle"
echo "Frames presented after $wheel_clicks clicks of the wheel: $frames_after_wheel"
echo "Frames presented in 0.2 s after a click at $click_place: $frames_after_click"
echo "Frames presented in 0.2 s after the keys $arrow_keys: $frames_after_keys"
echo "Frames presented while typing \"$typed_text\", Return and \"$typed_after_return\": $frames_after_typing"
echo "Frames presented in 0.8 s around a drag from $drag_start to $drag_end, with the caret blinking before it: \
$frames_after_drag"
echo "Frames presented in 0.2 s after a click on the toolbar's bold control at $bold_control_place: $frames_after_bold"
echo "Bytes of text in bold in the library before and after the click on bold: $bold_bytes_before, $bold_bytes_after"
echo "Frames presented while a list item was dragged from $list_marker_place and in 0.4 s after its drop: \
$frames_after_list_drag"
echo "First frame: $(grep -m 1 "frame 1 presented" "$output_folder/frames.log")"
echo "Screenshots: $output_folder/first-screen.png $output_folder/after-wheel.png $output_folder/after-click.png" \
    "$output_folder/after-keys.png $output_folder/after-typing.png $output_folder/after-drag.png" \
    "$output_folder/after-toolbar-bold.png" \
    "$output_folder/after-reopening.png" "$output_folder/before-list-drag.png" \
    "$output_folder/during-list-drag.png" "$output_folder/after-list-drag.png"
echo "Frame log: $output_folder/frames.log"
if [ "$frames_while_idle" -ne 0 ]; then
    echo "The program presented frames while nothing happened" >&2
    exit 1
fi
if [ "$frames_after_wheel" -eq 0 ] || cmp -s "$output_folder/first-screen.png" "$output_folder/after-wheel.png"; then
    echo "The wheel did not move the notebook" >&2
    exit 1
fi
if [ "$frames_after_click" -eq 0 ] || cmp -s "$output_folder/after-wheel.png" "$output_folder/after-click.png"; then
    echo "The click did not move the caret" >&2
    exit 1
fi
if [ "$frames_after_keys" -eq 0 ] || cmp -s "$output_folder/after-click.png" "$output_folder/after-keys.png"; then
    echo "The arrow keys did not move the caret" >&2
    exit 1
fi
if [ "$frames_after_typing" -eq 0 ] || cmp -s "$output_folder/after-keys.png" "$output_folder/after-typing.png"; then
    echo "Typing showed no text" >&2
    exit 1
fi
if [ "$frames_after_drag" -eq 0 ] || cmp -s "$output_folder/after-typing.png" "$output_folder/after-drag.png"; then
    echo "The drag did not select" >&2
    exit 1
fi
if [ "$bold_bytes_after" -le "$bold_bytes_before" ]; then
    echo "The toolbar's bold control did not make the selection bold: the library holds $bold_bytes_after bytes in bold, $bold_bytes_before before" >&2
    exit 1
fi
if [ "$saved_text_found" -eq 0 ]; then
    echo "The typed text was not saved in the library file" >&2
    exit 1
fi
if cmp -s "$output_folder/first-screen.png" "$output_folder/after-reopening.png"; then
    echo "The program opened again at the end of the notebook, not where it was left" >&2
    exit 1
fi
if [ "$frames_after_list_drag" -eq 0 ] || cmp -s "$output_folder/before-list-drag.png" "$output_folder/during-list-drag.png" ||
    cmp -s "$output_folder/before-list-drag.png" "$output_folder/after-list-drag.png"; then
    echo "The list item was not dragged" >&2
    exit 1
fi
