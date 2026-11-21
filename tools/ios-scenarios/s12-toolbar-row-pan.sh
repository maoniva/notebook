#!/bin/bash
# A real pan on the toolbar goes where the platform sends it: a sideways one scrolls the toolbar's row in its own
# scroll view and leaves the notebook view where it was, and an up-and-down one that starts on the bar scrolls nothing:
# not the notebook view, though the row's scroll view lies inside it, and not the row. The toolbar is shown with
# a double tap on a word, and found down the middle of the screen, where a shown toolbar is a run of its own. Each
# reading holds the notebook's offset and height and then "toolbar row=" and the row's offset. Only the app runs it,
# on a library made by `generate-library --text note.txt`, long enough to scroll; the last line says whether every
# check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s12-toolbar-row-pan"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s12-toolbar-row-pan \
  show:start sleep:1 \
  "at:36:dtap" sleep:1.5 kinds:word scrolled:word \
  "sidewayson:Toolbar:0:-220:0.1,0.5,0.1" sleep:2 kinds:sideways scrolled:sideways \
  "panon:Toolbar:0:-200:0.1,0.5,0.1" sleep:2 kinds:up-and-down scrolled:up-and-down \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, sys
out = sys.argv[1]
def reading(name):
    fields = open(os.path.join(out, f"app-scrolled-{name}.txt")).read().strip().split(",")
    children = dict(field.split("=") for field in fields[2:])
    return float(fields[0]), float(children.get("toolbar row", "nan"))
def toolbar_shown(name):
    lines = open(os.path.join(out, f"app-kinds-{name}.txt")).read().split()
    return any(line.split(",")[0] == "Toolbar" for line in lines)
word, sideways, up = reading("word"), reading("sideways"), reading("up-and-down")
checks = [
    ("a double tap shows the toolbar and its row's scroll view", toolbar_shown("word") and word[1] == 0.0, word),
    ("a sideways pan on the bar scrolls the row", sideways[1] > 50.0, sideways),
    ("and leaves the notebook view where it was", sideways[0] == word[0], sideways),
    ("and leaves the toolbar shown", toolbar_shown("sideways"), None),
    ("an up-and-down pan that starts on the bar leaves the notebook view where it was", up[0] == sideways[0], up),
    ("and the row where it was", up[1] == sideways[1], up),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
