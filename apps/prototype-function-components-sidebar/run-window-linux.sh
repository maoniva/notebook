#!/bin/sh
# PROTOTYPE. Runs the sidebar in a window on the Linux host under a virtual X screen of its own, types a search,
# scrolls, hovers and clicks a row through xdotool, and saves screenshots and the log to the output folder.
# Usage: livetree task -- apps/prototype-function-components-sidebar/run-window-linux.sh <library> [output-folder]
set -eu
library=$1
out=${2:-/var/tmp/notebook-rust/function-components-sidebar/window}
mkdir -p "$out"
rm -f "$out"/*.png "$out"/run.log "$out"/display-number
size=300x760
Xvfb -displayfd 3 -screen 0 "${size}x24" -nolisten tcp 3>"$out/display-number" 2>"$out/xvfb.log" &
xvfb=$!
trap 'kill $app $xvfb 2>/dev/null || true' EXIT
while [ ! -s "$out/display-number" ]; do sleep 0.1; done
display=":$(cat "$out/display-number")"
DISPLAY=$display WAYLAND_DISPLAY= PROTOTYPE_LOG=1 NOTEBOOK_FRAME_LOG=1 \
    target/release/prototype-function-components-sidebar window "$library" 2>"$out/run.log" &
app=$!
sleep 3
shot() { ffmpeg -loglevel error -y -f x11grab -video_size "$size" -i "$display" -frames:v 1 "$out/$1"; }
shot first.png
DISPLAY=$display xdotool mousemove 150 26 click 1
sleep 0.3
DISPLAY=$display xdotool search --sync --name "PROTOTYPE function" windowfocus --sync
DISPLAY=$display xdotool type --delay 120 "quiet"
sleep 1
shot searched.png
DISPLAY=$display xdotool key --delay 120 Escape
sleep 0.5
DISPLAY=$display xdotool mousemove 150 400 click --repeat 3 --delay 80 5
sleep 0.5
DISPLAY=$display xdotool mousemove 150 180 click 1
sleep 0.3
DISPLAY=$display xdotool mousemove 150 300
sleep 0.5
shot scrolled-marked-hovered.png
kill $app
echo "screenshots and run.log in $out"
