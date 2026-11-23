#!/bin/bash
# A tap close to the caret is a tap on the caret in place, a little more forgiving than UITextView's edit menu: it
# shows the toolbar, held still for 0.3 s, moved 3 points, or 7 points to the left of the caret, where UIKit alone
# would put the caret at the end of the word before; the same tap again hides it; and the caret stays where it was
# (`docs/design/toolbar.md`, "A tap on the caret"). A tap 10 points beside the caret moves it and shows nothing. Only
# the app runs it, on a library made by `generate-library --text short-note.txt`, whose first line is "The first
# line of a short note.": offset 10 is the start of "line", and 9 the end of "first". Whether the toolbar is drawn is
# read from what lies down the middle of the screen, as in s11-toolbar-with-a-finger. The touches are a second and a
# half apart, so that none is taken as a double tap. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s18-tap-near-the-caret"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s18-tap-near-the-caret \
  show:start sleep:1 \
  "at:10:tap" sleep:1.5 kinds:first-tap dump:first-tap \
  "at:10:hold:0.3" sleep:1.5 kinds:held dump:held \
  "at:10:hold:0.3" sleep:1.5 kinds:held-again dump:held-again \
  "pan:10:3:0.02,0.1,0.02" sleep:1.5 kinds:moved dump:moved \
  "pan:10:3:0.02,0.1,0.02" sleep:1.5 kinds:moved-again dump:moved-again \
  "near:10:-7:0:tap" sleep:1.5 kinds:beside dump:beside \
  "near:10:-7:0:tap" sleep:1.5 kinds:beside-again dump:beside-again \
  "near:10:-10:0:tap" sleep:1.5 kinds:further dump:further \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def toolbar_shown(name):
    lines = open(os.path.join(out, f"app-kinds-{name}.txt")).read().split()
    return any(line.split(",")[0] == "Toolbar" for line in lines)
def selection(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))["selection"]
checks = [
    ("a first tap places the caret at 10 and shows nothing", selection("first-tap") == [10, 10] and not toolbar_shown("first-tap"), selection("first-tap")),
    ("a tap held still on the caret for 0.3 s shows the toolbar", toolbar_shown("held"), selection("held")),
    ("the same hold again hides it", not toolbar_shown("held-again"), selection("held-again")),
    ("a tap on the caret that moves 3 points shows it", toolbar_shown("moved"), selection("moved")),
    ("the same tap again hides it", not toolbar_shown("moved-again"), selection("moved-again")),
    ("a tap 7 points left of the caret shows it", toolbar_shown("beside"), selection("beside")),
    ("the same tap again hides it", not toolbar_shown("beside-again"), selection("beside-again")),
    ("the caret stayed at 10 through every tap on it", all(selection(name) == [10, 10] for name in ("held", "held-again", "moved", "moved-again", "beside", "beside-again")), None),
    ("a tap 10 points left of the caret moves it to 9", selection("further") == [9, 9], selection("further")),
    ("and shows nothing", not toolbar_shown("further"), selection("further")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
