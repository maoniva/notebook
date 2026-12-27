#!/bin/bash
# A flick of 40 points over the notes, at 450 to 900 points a second, changes pane and leaves the caret alone (#988).
# The platform's own tap recognizer takes a touch that short for a tap, and would cancel it as the finger lifts. Each
# flick starts on the text a few lines below the caret, and the pane is read from what lies down the middle of the
# screen after it. One flick is followed at once by one back, soon enough for the two to be a double tap. Then a tap
# still places the caret, a double tap still selects a word, and a short drag up, whose touch the notebook's scroll
# takes from the app, moves no pane, and nor does a quick drag of the caret. Only the app runs it, on a library made
# by `generate-library --text long-note.txt`, each line of which is 81 characters, in the simulator of an iPhone 17
# Pro, 402 points wide. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
source "$here/../../docs/research/ios-paged-scroll-view/swipes.sh"
name="s37-short-flicks-change-pane"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
caret=$((2 * 81 + 20))
word=$((9 * 81 + 21))
flicks=(40pt-450 40pt-600 40pt-900)
steps=(show:start sleep:1)
for way in right left; do
  drag_back="timeddrag:0.02,0.15,0,330,128,30,128"
  [ "$way" = left ] && drag_back="timeddrag:0.02,0.15,0,72,128,372,128"
  for flick in "${flicks[@]}"; do
    moment="$way-$flick"
    steps+=("placeat:$caret:tap" sleep:1.2 "dump:$moment-before" "$(swipe_drag "$flick" 300 "$way")" sleep:1.2)
    steps+=("kinds:$moment" "dump:$moment-after" "$drag_back" sleep:1.2 "kinds:$moment-back")
  done
done
steps+=("$(swipe_drag 40pt-900 300 right)" wait:0.15 "$(swipe_drag 40pt-900 300 left)" sleep:1.2 kinds:there-and-back dump:there-and-back)
steps+=("placeat:$word:tap" sleep:1.2 dump:tapped "placeat:$word:dtap" sleep:1.2 dump:double-tapped)
steps+=("placeat:$caret:tap" sleep:1.2 scrolled:up-before "timeddrag:0.02,0.05,0,200,300,200,260" sleep:2)
steps+=(kinds:up scrolled:up-after)
steps+=(show:start sleep:1 "select:$caret" sleep:1 tapbeside:-60 sleep:1.5 "caretdrag:quick:0.02,0.1,0:40,0" kinds:caret-drag)
bash "$here/drive.sh" "$out" app "${steps[@]}" >/dev/null
python3 -I - "$out" "$word" "${flicks[@]}" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out, word, flicks = sys.argv[1], int(sys.argv[2]), sys.argv[3:]
def read(name):
    return open(os.path.join(out, name)).read()
def selection(moment):
    return json.loads(read(f"app-{moment}.json"))["selection"]
def on_the_notebook_view(moment):
    runs = [line.split(",") for line in kinds(moment)]
    return any(kind == "Text" and float(bottom) - float(top) > 300 for kind, _, top, bottom in runs)
def kinds(moment):
    return read(f"app-kinds-{moment}.txt").split()
def scrolled(moment):
    return float(read(f"app-scrolled-{moment}.txt").split(",")[0])
ok = True
def check(what, good, seen):
    global ok
    ok &= good
    print(f"{'pass' if good else 'FAIL'}: {what} ({seen})")
for way in ("right", "left"):
    for flick in flicks:
        moment = f"{way}-{flick}"
        check(f"{moment}: the pane changed", not on_the_notebook_view(moment), kinds(moment))
        before, after = selection(f"{moment}-before"), selection(f"{moment}-after")
        check(f"{moment}: the caret stayed", before == after and before[0] == before[1], f"{before} to {after}")
        check(f"{moment}: the notebook view came back", on_the_notebook_view(f"{moment}-back"), kinds(f"{moment}-back"))
check("a flick there and one straight back: the notebook view shows", on_the_notebook_view("there-and-back"), kinds("there-and-back"))
caret = selection("there-and-back")
check("and no word is selected and the caret stayed", caret == selection("left-40pt-900-after"), caret)
start, end = selection("tapped")
check("a tap places the caret", start == end and abs(start - word) <= 6, [start, end])
start, end = selection("double-tapped")
check("a double tap selects a word", start <= word <= end and 1 < end - start < 12, [start, end])
check("a short drag up scrolls the notebook", scrolled("up-after") > scrolled("up-before") + 10, f"{scrolled('up-before')} to {scrolled('up-after')}")
check("and moves no pane", on_the_notebook_view("up"), kinds("up"))
check("a quick drag of the caret moves no pane", on_the_notebook_view("caret-drag"), kinds("caret-drag"))
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
