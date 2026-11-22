#!/bin/bash
# A finger that touches down on the caret and moves further than a tap on the caret may drags it, and the caret should
# stay where the finger left it, as in UITextView (`docs/design/toolbar.md`, "A drag of the caret"). Today the app
# fails every quick drag, which UIKit's tap recognizer takes for a tap at the lift (issue #165,
# `docs/research/ios-caret-drag.md`). Each drag below starts on a caret that a tap 60 points to the left of the one a
# selection placed on line 20 of the note put mid-line, and runs against UITextView and then the app: 5 to 40 points
# along the line and across to the lines below, in 0.05 to 1 second, one with a finger that wavers on the way and one
# after a rest. After each the caret's place, the place nearest where the finger lifted and where it started go to
# <mode>-drags.txt. Wherever UITextView moved the caret the app must have moved it too, the same way, staying on its
# line when UITextView did, and to the place nearest the finger when the finger stayed on the line. Run on a library
# made by `generate-library --text long-note.txt`, with SCENARIO_NOTE set to long-note.txt. The touches are seconds
# apart, so that none is taken as a double tap. The last line says whether every drag ended as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s21-caret-drag"
drags=(
  "right-5-quick:0.02,0.05,0:5,0"
  "right-10-quick:0.02,0.08,0:10,0"
  "right-15-quick:0.02,0.1,0:15,0"
  "right-20-quick:0.02,0.1,0:20,0"
  "right-20-slow:0.02,0.5,0.1:20,0"
  "right-40-quick:0.02,0.15,0:40,0"
  "right-40-slow:0.02,1,0.1:40,0"
  "left-15-quick:0.02,0.1,0:-15,0"
  "left-30-slow:0.02,0.6,0.1:-30,0"
  "down-a-line-quick:0.02,0.1,0:0,18"
  "down-and-across-quick:0.02,0.12,0:12,18"
  "down-two-lines-slow:0.02,0.8,0.1:20,36"
  "right-18-wavering:0.02,0.2,0:3,1,8,-1,14,1,18,0"
  "right-12-after-a-rest:0.3,0.1,0:12,0"
)
caret=$((19 * 81 + 40))
steps=(show:start sleep:1)
for drag in "${drags[@]}"; do
  IFS=: read -r name timing moves <<<"$drag"
  steps+=("select:$caret" "refshowat:$caret,300" sleep:1 tapbeside:-60 sleep:1.5 "caretdrag:$name:$timing:$moves" "dump:$name")
done
bash "$here/run-scenario.sh" s21-caret-drag "${steps[@]}" >/dev/null || true
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, sys
out = sys.argv[1]
def drags(mode):
    seen = {}
    for line in open(os.path.join(out, f"{mode}-drags.txt")):
        name, *fields = line.split()
        seen[name] = {key: tuple(map(float, value.split(","))) for key, value in (field.split("=") for field in fields)}
    return seen
def moved(drag):
    return abs(drag["caret"][0] - drag["start"][0]) > 1 or abs(drag["caret"][1] - drag["start"][1]) > 1
def changed_line(drag):
    return abs(drag["caret"][1] - drag["start"][1]) > 1
def at_finger(drag):
    return all(abs(a - b) <= 1.5 for a, b in zip(drag["caret"], drag["nearest"]))
def across(drag):
    return drag["caret"][0] - drag["start"][0]
reference, app = drags("ref"), drags("app")
ok = True
for name, ref in reference.items():
    mine = app[name]
    if not moved(ref):
        print(f"skip: {name}: UITextView left the caret where it was (app {mine['caret']} from {mine['start']})")
        continue
    same_way = moved(mine) and changed_line(mine) == changed_line(ref) and across(mine) * across(ref) >= 0
    along_the_line = abs(mine["lift"][1] - mine["start"][1]) < 1
    passed = same_way and (at_finger(mine) or not along_the_line)
    ok &= passed
    print(f"{'pass' if passed else 'FAIL'}: {name}: app caret {mine['caret']} from {mine['start']}, nearest the lift {mine['nearest']}; UITextView {ref['caret']} from {ref['start']}")
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
