#!/bin/bash
# A tap on a short selected word closes the toolbar's More menu. The reach of the word's two handles covers all of it,
# so the finger goes down on a selection handle, whose touch the host sends the app as well as the platform. The menu
# is opened with a tap on More, at the end of the row, which sideways pans bring into the bar. Whether the menu is open
# is read down a line near the screen's right edge, where an open menu is a run of the toolbar's kind besides the bar,
# or makes the bar's longer. Only the app runs it, on a library made by `generate-library --text short-note.txt`, whose
# second line holds "few" at 53, in the simulator of an iPhone 17 Pro, 402 points wide, where More lies 361 across. The
# last line says whether every check is as expected; the pictures are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s36-more-menu-closes"
more_across=361
SCENARIO_MODES=app bash "$here/run-scenario.sh" s36-more-menu-closes \
  show:start sleep:1 "at:10:tap" sleep:1.5 \
  "placeat:54:dtap" sleep:1.5 dump:word "kinds:word:@54" \
  "sidewayson:Toolbar:0:-180:0.1,0.3,0.1" sleep:2 "sidewayson:Toolbar:0:-180:0.1,0.3,0.1" sleep:2 \
  "sidewayson:Toolbar:0:-180:0.1,0.3,0.1" sleep:2 "kinds:closed:$more_across" shot:closed \
  "tapacross:Toolbar:0:$more_across" sleep:1.5 "kinds:open:$more_across" shot:open \
  "placeat:54:tap" sleep:1.5 "kinds:tapped:$more_across" dump:tapped shot:tapped \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def toolbar_points(name):
    runs = [line.split(",") for line in open(os.path.join(out, f"app-kinds-{name}.txt")).read().split()]
    return sum(float(bottom) - float(top) + 1 for kind, _, top, bottom in runs if kind == "Toolbar")
def kind_under_the_tap():
    points = [line.split(": ") for line in open(os.path.join(out, "app-points.txt")).read().splitlines()]
    places = {place for offset, place in points if offset == "54"}
    if len(places) != 1:
        return ["the word moved", *sorted(places)]
    down = float(places.pop().split(",")[1])
    runs = [line.split(",") for line in open(os.path.join(out, "app-kinds-word.txt")).read().split()]
    return [kind for kind, _, top, bottom in runs if float(top) <= down < float(bottom) + 1]
def selection(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))["selection"]
closed, opened, tapped = map(toolbar_points, ("closed", "open", "tapped"))
checks = [
    ("a double tap selects the word", selection("word") == [53, 56], selection("word")),
    ("a selection handle takes a finger where the word is tapped", kind_under_the_tap() == ["SelectionHandle"], kind_under_the_tap()),
    ("the toolbar shows with its menu closed", closed == 50.0, closed),
    ("a tap on More opens its menu", opened > closed + 30.0, opened),
    ("a tap on the word closes it and leaves the toolbar shown", tapped == closed, tapped),
    ("and leaves the word selected", selection("tapped") == selection("word"), selection("tapped")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
