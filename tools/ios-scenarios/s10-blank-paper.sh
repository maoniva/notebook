#!/bin/bash
# A real pan that starts on blank paper scrolls the notebook view: on the first note's top margin, on the separator
# between the two notes and on the paper below the last note, where the pull past the end makes a new note. A hold
# and a double tap on the margin select nothing, and an up-and-down pan that starts on the toolbar's row leaves the
# notebook view still, though the row's scroll view lies inside it (`docs/design/scroll-view.md`). Only the app runs
# it, on a library made by `generate-library --text short-note.txt --text second-short-note.txt`. Each short note's
# margins make it as tall as the screen, so the middle of the notebook, shown at the middle of the screen, is the
# separator. Each reading of the scroll view during a pan is taken while the finger is still down and compared with one
# taken before it, and the last line says whether every one is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s10-blank-paper"
pan="0.2,0.6,4"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s10-blank-paper \
  show:start sleep:1 \
  "on:Background:0:hold:0.8" sleep:1 dump:held-on-margin \
  "on:Background:0:dtap" sleep:1 dump:double-tapped-on-margin \
  show:start scrolled:before-margin bgscrolled:3,margin "panon:Background:0:-150:$pan" sleep:2 \
  show:middle scrolled:before-separator bgscrolled:3,separator "panon:Middle:0:-150:$pan" sleep:2 \
  show:end scrolled:before-below-last-note bgscrolled:3,below-last-note "panon:Background:-1:-500:$pan" sleep:2 \
  scrolled:after-pull shot:after-pull \
  "at:24:dtap" sleep:1 shot:toolbar scrolled:before-toolbar bgscrolled:3,toolbar "panon:Toolbar:0:150:$pan" sleep:1.5 \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def scrolled(name):
    offset, height = open(os.path.join(out, f"app-scrolled-{name}.txt")).read().split(",")[:2]
    return float(offset), float(height)
def selection(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))["selection"]
checks = []
for name in ("held-on-margin", "double-tapped-on-margin"):
    chosen = selection(name)
    checks.append((f"{name} selects nothing", chosen[0] == chosen[1], chosen))
for name in ("margin", "separator", "below-last-note"):
    before, _ = scrolled(f"before-{name}")
    during, _ = scrolled(name)
    checks.append((f"a pan on the {name} scrolls", abs(during - before) > 20, (before, during)))
_, height_before = scrolled("before-below-last-note")
_, height = scrolled("after-pull")
checks.append(("the pull below the last note makes a new note", height > height_before, (height_before, height)))
before, _ = scrolled("before-toolbar")
during, _ = scrolled("toolbar")
checks.append(("an up-and-down pan on the toolbar leaves the notebook view still", abs(during - before) < 1, (before, during)))
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
