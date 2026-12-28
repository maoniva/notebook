#!/bin/bash
# The platform's selection works in a field in a platform sheet over the notebook (#1063): a double tap selects the word,
# a drag of its handle moves the selection and neither scrolls nor closes the sheet, a handle or the space bar's floating
# caret held past the foot of what the sheet shows scrolls the sheet's scroller and not the notebook, and Paste from the
# platform's edit menu and from its paste control puts the clipboard's text into the field.
# Only the app runs it, on a library made by `generate-library --text short-note.txt`, with the sheet that
# NOTEBOOK_SCENARIO_SHEET puts over the notebook. The first tap's place is that of an iPhone 17 Pro. The later ones are
# counted from the field's text: the paste control's middle is 290 points to the right of its first character, and the
# sheet shows about 26 points under the text's middle. Each move is a launch of its own, and the sheet's scrolling is
# counted from the gesture on, without what kept the field above the rising keyboard. The last line says whether every
# check is as expected. For looking at: selected.png, with the highlight and both handles in the sheet, menu.png, with the
# platform's own menu, Paste in it, and the paste control beside the field, and controlled.png, with no question of iOS's
# about pasting.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s49-selecting-in-the-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
errors="$HOME/Library/Caches/notebook-ios-scenarios-$name"
trap 'rm -f "$errors-app.txt"' EXIT
export SIMCTL_CHILD_NOTEBOOK_SCENARIO_SHEET=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1
start() {
  local moment="$1"
  shift
  rm -f "$errors-app.txt"
  SCENARIO_STDERR="$errors" SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$moment" app sleep:1 \
    tap:100,810 sleep:1.5 maybe:Continue scrolled:before "$@" >/dev/null
}
finish() {
  cp "$errors-app.txt" "$out/$1/log.txt"
}
tap_paste_in_the_menu() {
  bash "$here/hid.sh" labels: > "$out/$1/labels.txt"
  local place
  place="$(python3 -I - "$out/$1/labels.txt" <<'PY'
import json, sys

pastes = [frame for label, _, frame in json.load(open(sys.argv[1])) if label == "Paste"]
in_the_menu = [frame for frame in pastes if frame["x"] + frame["width"] / 2 < 270]
if len(pastes) < 2 or not in_the_menu:
    raise SystemExit(f"no Paste of the menu's beside the paste control: {pastes}")
frame = in_the_menu[0]
print(f"{frame['x'] + frame['width'] / 2:.1f},{frame['y'] + frame['height'] / 2:.1f}")
PY
)"
  bash "$here/hid.sh" "tap:$place"
  sleep 1.5
  bash "$here/scenario.sh" dump "$out/$1/app-pasted"
}
printf 'pasted' | xcrun simctl pbcopy "$SCENARIO_UDID"
word=("soft:lorem" sleep:1 placeat:2:dtap sleep:1.5 dump:selected)
start dragged "${word[@]}" shot:selected logged:before handledrag:handle:5:0,14:0.3,0.6,0.3:-25,20 scrolled:after
finish dragged
start held "${word[@]}" logged:before dragnear:5:0:14:0.3,0.5,2:60 sleep:1 dump:after scrolled:after shot:after
finish held
start floated "soft:lorem" sleep:1 logged:before "spaceglide:1.0,0.8,3,1,0.1,0,60" sleep:1 dump:after scrolled:after shot:after
finish floated
start menu "soft:lorem" sleep:1 placeat:5:tap sleep:1.5 shot:menu
tap_paste_in_the_menu menu
finish menu
start control "${word[@]}" near:0:290:0:tap sleep:1.5 dump:pasted scrolled:after shot:controlled
finish control
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, re, sys

out = sys.argv[1]


def state(moment, name):
    return json.load(open(os.path.join(out, moment, f"app-{name}.json")))


def log(moment, name="log.txt"):
    return open(os.path.join(out, moment, name)).read().splitlines()


def sheet_offsets(lines):
    found = [re.match(r"sheet page scrolled to (-?[\d.]+)", line) for line in lines]
    return [float(match[1]) for match in found if match]


def sheet_offsets_from_the_gesture_on(moment):
    before = log(moment, "app-logged-before.txt")
    return (sheet_offsets(before) or [0.0])[-1:] + sheet_offsets(log(moment)[len(before) :])


def notebook_at(moment, reading):
    return open(os.path.join(out, moment, f"app-scrolled-{reading}.txt")).read().split(",")[0]


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


for moment in ("dragged", "held", "control"):
    selected = state(moment, "selected")
    check(f"a double tap selects the field's word in {moment}", selected["text"].lower() == "lorem" and selected["selection"] == [0, 5], selected)
for moment in ("dragged", "held", "floated", "menu", "control"):
    check(f"the sheet stays in {moment}", "sheet page was dismissed" not in log(moment), "")
dragged = state("dragged", "handle-after")
check("a handle's drag moves the selection's end", dragged["selection"][0] == 0 and 0 < dragged["selection"][1] < 5, dragged)
span = sheet_offsets_from_the_gesture_on("dragged")
check("a handle's drag that stays in sight scrolls nothing in the sheet", max(span) - min(span) < 1, span)
for moment in ("held", "floated"):
    moves = sheet_offsets_from_the_gesture_on(moment)
    check(f"the sheet's scroller scrolls down in {moment}", moves[-1] - moves[0] > 40, moves[:1] + moves[-3:])
for moment in ("dragged", "held", "floated", "control"):
    places = notebook_at(moment, "before"), notebook_at(moment, "after")
    check(f"the notebook stays where it is in {moment}", places[0] == places[1], places)
held = state("held", "after")
check("the word is still selected from its start after the scroll", held["text"].lower() == "lorem" and held["selection"][0] == 0, held)
menu = state("menu", "pasted")
check("Paste of the edit menu puts the clipboard's text at the caret", menu["text"].lower() == "lorempasted" and menu["selection"] == [11, 11], menu)
control = state("control", "pasted")
check("the paste control puts it in the selected word's place", control["text"] == "pasted" and control["selection"] == [6, 6], control)
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
