#!/bin/bash
# How soon the app hears of a finger on the info sidebar's Spell Check, Auto-Caps and Note Actions, on a checkbox in a
# note and on the toolbar, beside New Note, and how soon after that it draws, or opens iOS's menu for Note Actions
# (#1089). Each finger is held for 0.3 s, but on Note Actions for 0.1 s, since its menu opens under a finger that rests
# on it for 0.3 s (#1086). The host, which tells the app of these presses in the same call, has to be told of it within
# 34 ms, two refreshes, of iOS's telling the window, in the phase iOS gives it, going down or lifting and not cancelled.
# It has to present a frame, or turn to opening the menu, within another 50 ms, but for a checkbox as a finger goes down
# on it, which looks no different held. The menu has to show. New Note has no such limit: it is there to compare with.
# What the frame shows is not looked at here: the script info-sidebar-buttons-on-the-iphone-answer-in-the-first-frame
# holds that on the test host. The pictures show that each button did what it does. The toolbar is opened at a caret,
# by a tap after the second letter of the first note: over a selection, as a tap on a misspelled word leaves, its middle
# is Paste while the clipboard holds something to paste, which is iOS's own control, and the app is told of no finger on
# it. Only the app runs it, on a library of any size whose first note begins with a line of body text, the first word of
# which is spelled right and has three letters or more, in the simulator of an iPhone 17 Pro, where the buttons lie
# under the places pressed. The checkbox is made of that line in a copy of the library, by the number
# crates/notebook-model/src/block.rs stores for its kind, 5, and the checkbox's picture shows it ticked. The last line
# says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s56-finger-answers"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
with_checkbox="$out/with-checkbox.sqlite"
cp "$SCENARIO_LIBRARY" "$with_checkbox"
sqlite3 "$with_checkbox" "UPDATE blocks SET kind = 5 WHERE block_row = (SELECT min(block_row) FROM blocks)"
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128"
open_notes="drag:0.05,0.4,0.2,10,450,330,450"
press() {
  local moment="$1" pressing="$2"
  shift 2
  bash "$here/drive.sh" "$out/$moment" app sleep:1 "$@" sleep:2 touchtiming:start \
    "$pressing" sleep:1 touchtiming:end "shot:$moment" >/dev/null
}
press toolbar "on:Toolbar:0:hold:0.3" show:start at:2:tap sleep:1 at:2:tap
export SCENARIO_KEYBOARD_DOWN=1
press spell-check hold:199,803,0.3 "$to_info_sidebar"
press auto-caps hold:257,803,0.3 "$to_info_sidebar"
press note-actions hold:380,96,0.1 "$to_info_sidebar"
press new-note hold:363,803,0.3 "$open_notes"
SCENARIO_LIBRARY="$with_checkbox" press checkbox near:0:-12:0:hold:0.3 show:start
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, sys
TOLD_WITHIN_MS, NEXT_WITHIN_MS = 34, 50
out = sys.argv[1]


def lines(moment, name):
    return [line.split() for line in open(os.path.join(out, moment, f"app-scrolled-{name}.txt"))]


def first(timing, what, after):
    return next((float(at) for kind, at in timing if kind == what and float(at) >= after), None)


def milliseconds(start, end):
    return None if start is None or end is None else round((end - start) * 1000, 1)


def within(value, limit):
    return value is not None and value <= limit


ok = True
for moment in ("spell-check", "auto-caps", "note-actions", "checkbox", "toolbar", "new-note"):
    timing = lines(moment, "touch-timing")
    for phase in ("down", "up"):
        fingers = [float(line[2]) for line in lines(moment, "touch-timing-fingers") if line[0] == phase]
        if len(fingers) != 1:
            sys.exit(f"{moment}: not one finger went {phase}: {fingers}")
        told = first(timing, f"told-{phase}", fingers[0])
        opens_menu = (moment, phase) == ("note-actions", "up")
        what = "menu-turned-to" if opens_menu else "drawn"
        followed = None if told is None else first(timing, what, told)
        waited, took = milliseconds(fingers[0], told), milliseconds(told, followed)
        looks_no_different = (moment, phase) == ("checkbox", "down")
        good = moment == "new-note" or (within(waited, TOLD_WITHIN_MS) and (looks_no_different or within(took, NEXT_WITHIN_MS)))
        ok &= good
        rest = ""
        if opens_menu and told is not None:
            drawn, shown = first(timing, "drawn", told), first(timing, "menu-shown", told)
            rest = f", menu-shown {milliseconds(told, shown)} ms and drawn {milliseconds(told, drawn)} ms after it was told"
        print(f"{'pass' if good else 'FAIL'}: {moment}: finger {phase}: the app is told after {waited} ms, {what} {took} ms later{rest}")
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
