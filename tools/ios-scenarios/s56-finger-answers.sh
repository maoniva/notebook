#!/bin/bash
# How soon the app answers a finger on the info sidebar's Spell Check, Auto-Caps and Note Actions, beside New Note
# (#1089): from the finger going down to the app being told and the next frame, which shows the button held, and from
# its lift to the app being told, the next frame, which shows a switch's new state, and Note Actions' menu being asked
# of iOS. Each finger is held for 0.3 s. The app has to be told within 34 ms, two refreshes, of iOS's telling the window
# of the finger, and to draw or open the menu within another 50 ms. New Note has no such limit: it is there to compare
# with. Only the app runs it, on a library of any size, in the simulator of an iPhone 17 Pro, where the buttons lie
# under the places pressed. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s56-finger-answers"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
export SCENARIO_KEYBOARD_DOWN=1
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128"
open_notes="drag:0.05,0.4,0.2,10,450,330,450"
press() {
  local moment="$1" sidebar="$2" place="$3"
  bash "$here/drive.sh" "$out/$moment" app sleep:1 "$sidebar" sleep:2 record:3 sleep:0.7 \
    "hold:$place,0.3" sleep:3.5 "shot:$moment" >/dev/null
}
press spell-check "$to_info_sidebar" 199,803
press auto-caps "$to_info_sidebar" 257,803
press note-actions "$to_info_sidebar" 380,96
press new-note "$open_notes" 363,803
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, sys
TOLD_WITHIN_MS, ANSWERED_WITHIN_MS = 34, 50
out = sys.argv[1]


def lines(moment, name):
    return [line.split() for line in open(os.path.join(out, moment, f"app-scrolled-{name}.txt"))]


def first(answers, kind, after):
    return next((float(line[-1]) for line in answers if line[0] == kind and float(line[-1]) >= after), None)


def milliseconds(start, end):
    return None if start is None or end is None else round((end - start) * 1000, 1)


ok = True
for moment in ("spell-check", "auto-caps", "note-actions", "new-note"):
    answers = lines(moment, "answers")
    for phase in ("down", "up"):
        fingers = [float(line[2]) for line in lines(moment, "fingers") if line[0] == phase]
        if len(fingers) != 1:
            sys.exit(f"{moment}: not one finger went {phase}: {fingers}")
        told = first(answers, "told", fingers[0])
        kind = "menu" if (moment, phase) == ("note-actions", "up") else "drawn"
        answered = None if told is None else first(answers, kind, told)
        waited, took = milliseconds(fingers[0], told), milliseconds(told, answered)
        good = moment == "new-note" or (waited is not None and waited <= TOLD_WITHIN_MS and took is not None and took <= ANSWERED_WITHIN_MS)
        ok &= good
        print(f"{'pass' if good else 'FAIL'}: {moment}: finger {phase}: the app is told after {waited} ms, {kind} {took} ms later")
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
