#!/bin/bash
# A finger that drags the text down and the keyboard off the screen ends the selection: a selected word becomes a caret
# at its end, with no caret, handle or toolbar on the screen (#948). A drag that takes the keyboard part of the way and
# back leaves the selection alone, and hides the toolbar as any scroll by the person does. A tap then places the caret,
# raises the keyboard and shows no toolbar, also where the caret already is but is not drawn, and the next tap there
# shows the toolbar, as on any caret. Another word then ends as the finger pans to the notes sidebar, and so it is once
# the notebook view is back. Only the app runs it, on a library made by `generate-library --text short-note.txt`, whose
# first line is "The first line of a short note.": "line" runs from 10 to 14, and a tap at its end puts the caret after
# the space, at 15.
#
# For each moment the selection, what lies down the middle of the screen and the keys on it are read, and a screenshot is
# saved, which shows the caret, the highlight and the handles. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s35-dismissed-keyboard-ends-the-selection"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
part_way="drag:0.1,1.2,0.1,300,250,300,640,300,300"
off="drag:0.1,1.2,0.2,300,250,300,840"
steps=()
then_look() {
  local moment="$1"
  shift
  steps+=("$@" sleep:1.5 "kinds:$moment" "dump:$moment" "shot:$moment" "keyson:$moment")
}
then_look selected show:start sleep:1 "at:12:dtap"
then_look part-way "$part_way"
then_look dismissed "$off"
then_look tapped "at:14:tap"
then_look tapped-again "at:14:tap"
then_look dismissed-again "$off"
then_look tapped-in-place "at:14:tap"
then_look tapped-in-place-again "at:14:tap"
then_look notes-sidebar "at:12:dtap" sleep:1.2 "drag:0.05,0.4,0.2,40,500,360,500"
then_look back "drag:0.05,0.4,0.2,370,450,50,450"
bash "$here/drive.sh" "$out" app "${steps[@]}" >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def read(name):
    return open(os.path.join(out, name)).read()
ok = True
def check(moment, selection, keyboard, toolbar):
    global ok
    seen = (json.loads(read(f"app-{moment}.json"))["selection"], len(json.loads(read(f"app-keys-{moment}.txt"))) > 20,
            any(line.split(",")[0] == "Toolbar" for line in read(f"app-kinds-{moment}.txt").split()))
    good = seen == (selection, keyboard, toolbar)
    ok &= good
    print(f"{'pass' if good else 'FAIL'}: {moment}: selection {seen[0]}, keyboard {seen[1]}, toolbar {seen[2]}")
check("selected", [10, 14], True, True)
check("part-way", [10, 14], True, False)
check("dismissed", [14, 14], False, False)
check("tapped", [15, 15], True, False)
check("tapped-again", [15, 15], True, True)
check("dismissed-again", [15, 15], False, False)
check("tapped-in-place", [15, 15], True, False)
check("tapped-in-place-again", [15, 15], True, True)
check("notes-sidebar", [14, 14], False, False)
check("back", [14, 14], False, False)
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
