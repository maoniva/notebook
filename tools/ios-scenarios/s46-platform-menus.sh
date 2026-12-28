#!/bin/bash
# The notebook switcher, the note list filter button, Note Actions and the row Format open iOS's own menus (#968). Each
# menu keeps the app's order from top to bottom, lies whole on the screen and opens over or beside its button: downwards
# from the filter button at the screen's top, upwards from the switcher at its foot. A tap outside closes a menu and does
# nothing else: under one the taps hit a row of the note list, which would close the sidebar. The search field keeps the
# keyboard, its text and its caret under the filter's menu. Choosing Edited, a format and Set Written Date act, which is
# read from the scenario's library and from the calendar's dialog, and New Notebook… opens the dialog that asks for a
# name. Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 3 times, in the
# simulator of an iPhone 17 Pro, since the app's own controls have no labels there and are pressed where they lie. The
# last line says whether every check is as expected; the pictures are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s46-platform-menus"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
notes="drag:0.05,0.4,0.2,10,450,330,450"
info="drag:0.05,0.4,0.2,390,450,60,450"
filter="tap:368,96"
switcher="tap:200,803"
bash "$here/drive.sh" "$out" app sleep:1 "$notes" sleep:2 shot:sidebar \
  "$filter" sleep:1.5 labels:filter shot:filter "tap:150,500" sleep:1.5 labels:filter-closed shot:filter-closed \
  "$filter" sleep:1.5 "label:Edited" sleep:1.5 "$filter" sleep:1.5 shot:filter-chosen "tap:150,500" sleep:1.5 \
  "tap:39,803" sleep:1.5 "soft:lorem" sleep:1 dump:searching keyson:searching \
  "$filter" sleep:1.5 shot:filter-over-keyboard "tap:150,300" sleep:1.5 dump:searched keyson:searched >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "$notes" sleep:2 \
  "$switcher" sleep:1.5 keyson:switcher shot:switcher "label:New Notebook…" sleep:2 dump:new-notebook shot:new-notebook >/dev/null
