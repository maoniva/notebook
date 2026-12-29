#!/bin/bash
# The notebook's name heads the note list on the note list filter button's line and scrolls with the rows (#1099). The
# notes sidebar is opened with a pan from the left edge with the keyboard down, and its list flicked to its start. Only the
# app runs it, on a library longer than the list: one made by `generate-library` with `--text note.txt` given 20 times.
# Each picture is taken in the light and the dark appearance, for looking at: `top` with the name level with the button,
# `scrolling` with the rows a little up and the name under the status bar's fade, `pulled` while a finger holds the list
# past its top, `scrolled` with the name gone, `deleted` with "Recently Deleted" in its place, and `closed` after a pan to
# the left that starts on the name. A tap on the name comes before `top`, and does nothing.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s59-note-list-heading"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
before="$(xcrun simctl ui "$SCENARIO_UDID" appearance)"
trap 'xcrun simctl ui "$SCENARIO_UDID" appearance "$before"' EXIT
to_start="drag:0.02,0.1,0,200,300,200,700 sleep:2"
for appearance in light dark; do
  xcrun simctl ui "$SCENARIO_UDID" appearance "$appearance"
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$appearance" app sleep:1 \
    drag:0.05,0.4,0.2,10,450,330,450 sleep:2.5 $to_start $to_start $to_start tap:60,86 sleep:1 shot:top \
    timeddrag:0.1,0.5,0.6,200,500,200,475 sleep:1 shot:scrolling $to_start \
    timeddrag:0.1,0.5,0.6,60,86,60,386 sleep:1.5 scrolled:back \
    timeddrag:0.1,0.5,0.6,200,600,200,300 sleep:1.5 shot:scrolled $to_start $to_start \
    tap:368,86 sleep:1.5 label:"Recently Deleted" sleep:1.5 shot:deleted \
    drag:0.05,0.4,0.2,330,86,20,86 sleep:2.5 shot:closed >/dev/null
done
echo "look at the pictures in $out"
