#!/bin/bash
# The note list and the info sidebar's headers fade at the screen's bottom as the notebook view does, and show beside and
# under the controls above it (#1091). Only the app runs it, on a library made by `generate-library` with
# `--text short-note.txt` given 30 times. The places are those of an iPhone 17 Pro. Each picture is taken in the light
# and the dark appearance, for looking at: `notebook` with the notebook view, `list` with the note list scrolled part
# way, `search` with the search field open over it, `end` with the list at its end, `headers` with the info sidebar
# scrolled part way, `label` with the label of the pressed spell check switch over it, and `last` with the last header.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s60-fade-at-the-screens-bottom"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
before="$(xcrun simctl ui "$SCENARIO_UDID" appearance)"
trap 'xcrun simctl ui "$SCENARIO_UDID" appearance "$before"' EXIT
up="drag:0.02,0.1,0,200,650,200,150 sleep:2"
further="timeddrag:0.1,0.5,0.6,300,300,300,410 sleep:1.5"
up_to_the_label="timeddrag:0.1,0.5,0.6,300,600,300,550 sleep:1.5"
part_way="timeddrag:0.1,0.5,0.6,300,300,300,565 sleep:1.5"
for appearance in light dark; do
  xcrun simctl ui "$SCENARIO_UDID" appearance "$appearance"
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$appearance-notes" app sleep:1 show:middle shot:notebook \
    drag:0.05,0.4,0.2,10,450,330,450 sleep:2.5 $up $up $up $up shot:end $part_way shot:list \
    tap:39,803 sleep:2 shot:search >/dev/null
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$appearance-info" app sleep:1 show:middle \
    timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5 $part_way $further $further $further shot:headers \
    $up_to_the_label tap:200,803 sleep:0.5 shot:label $up $up $up $up $up $up shot:last >/dev/null
done
echo "look at the pictures in $out"
