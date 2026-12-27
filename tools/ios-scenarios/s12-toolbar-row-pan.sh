#!/bin/bash
# A real pan on the toolbar goes where the platform sends it: a sideways one scrolls the toolbar's row in its own
# scroll view and leaves the notebook view where it was, and an up-and-down one that starts on the bar scrolls nothing:
# not the notebook view, though the row's scroll view lies inside it, and not the row. The toolbar is shown with a
# double tap on a word, and found down the middle of the screen, where a shown toolbar is a run of its own. Text is put
# on the simulator's clipboard with `simctl pbcopy`, so that Paste is in the row, and the first two pans start on the
# platform's paste control, which lies there over the row: they paste nothing. Each reading holds the notebook's offset
# and height and then "toolbar row=" and the row's offset. Only the app runs it, on a library made by `generate-library
# --text note.txt`, long enough to scroll; the last line says whether every check is as expected. That Paste lies where
# those two start is read from the accessibility labels, in points of an iPhone 17 Pro's simulator, whose toolbar is in the
# upper 470 points.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s12-toolbar-row-pan"
printf 'pasted' | xcrun simctl pbcopy "$SCENARIO_UDID"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s12-toolbar-row-pan \
  show:start sleep:1 \
  "at:36:dtap" sleep:1.5 kinds:word labels:word scrolled:word dump:word shot:word \
  "panon:Toolbar:0:-200:0.1,0.5,0.1" sleep:2 kinds:up-from-paste scrolled:up-from-paste dump:up-from-paste \
  "sidewayson:Toolbar:0:-220:0.1,0.5,0.1" sleep:2 kinds:sideways scrolled:sideways dump:sideways shot:sideways \
  "panon:Toolbar:0:-200:0.1,0.5,0.1" sleep:2 kinds:up-and-down scrolled:up-and-down \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def reading(name):
    fields = open(os.path.join(out, f"app-scrolled-{name}.txt")).read().strip().split(",")
    children = dict(field.split("=") for field in fields[2:])
    return float(fields[0]), float(children.get("toolbar row", "nan"))
def toolbar_shown(name):
    lines = open(os.path.join(out, f"app-kinds-{name}.txt")).read().split()
    return any(line.split(",")[0] == "Toolbar" for line in lines)
def paste_lies_where_the_pans_start():
    lines = open(os.path.join(out, "app-kinds-word.txt")).read().split()
    bars = [line.split(",")[1:] for line in lines if line.startswith("Toolbar,")]
    labels = open(os.path.join(out, "app-labels-word.txt")).read().split("menu ", 1)[1].splitlines()[0]
    frames = [frame for label, _, frame in json.loads(labels) if label == "Paste"]
    if not bars or not frames:
        return False
    across, top, bottom = map(float, bars[0])
    down, frame = (top + bottom) / 2, frames[0]
    return 0 < across - frame["x"] < frame["width"] and 0 < down - frame["y"] < frame["height"]
def text_and_selection(name):
    state = json.load(open(os.path.join(out, f"app-{name}.json")))
    return state["text"], state["selection"]
word, up_from_paste, sideways, up = map(reading, ("word", "up-from-paste", "sideways", "up-and-down"))
checks = [
    ("a double tap shows the toolbar and its row's scroll view", toolbar_shown("word") and word[1] == 0.0, word),
    ("Paste lies where the first two pans start", paste_lies_where_the_pans_start(), None),
    ("an up-and-down pan that starts on Paste scrolls nothing", up_from_paste == word, up_from_paste),
    ("and leaves the toolbar shown", toolbar_shown("up-from-paste"), None),
    ("and pastes nothing", text_and_selection("up-from-paste") == text_and_selection("word"), None),
    ("a sideways pan that starts on Paste scrolls the row", sideways[1] > 50.0, sideways),
    ("and leaves the notebook view where it was", sideways[0] == word[0], sideways),
    ("and leaves the toolbar shown", toolbar_shown("sideways"), None),
    ("and pastes nothing", text_and_selection("sideways") == text_and_selection("word"), None),
    ("an up-and-down pan that starts on the bar leaves the notebook view where it was", up[0] == sideways[0], up),
    ("and the row where it was", up[1] == sideways[1], up),
    ("and leaves the toolbar shown", toolbar_shown("up-and-down"), None),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
