#!/bin/bash
# A press of the platform's paste control, which lies at its slot in the toolbar's row, pastes over the selected word
# without the platform asking first, and the strip then pans with the notebook view in its pane while a word is
# selected. The text is put on the simulator's clipboard with `simctl pbcopy`, a double tap selects the word "first", and
# the press falls on Paste where the accessibility tree says it lies. Only the app runs it, on a library made by
# `generate-library --text short-note.txt`. The last line says whether every check is as expected. panning.png, taken
# with the finger still down, is for looking at: the pan lets the keyboard go, so no handle or Paste is left behind
# over the moved note.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s26-paste-control"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
printf 'pasted' | xcrun simctl pbcopy "$SCENARIO_UDID"
bash "$here/drive.sh" "$out" app show:start sleep:1 \
  "at:6:dtap" sleep:1.5 shot:word kinds:word dump:word \
  "label:Paste" sleep:1.5 shot:pasted dump:pasted \
  "at:6:dtap" sleep:1.5 shot:word-again dump:word-again \
  "bgshot:1.6,$out/panning.png" "drag:0.05,0.4,3,60,480,230,480" sleep:2 shot:panned dump:panned >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
word, pasted, again, panned = state("word"), state("pasted"), state("word-again"), state("panned")
checks = [
    ("a double tap selects the word", word["selection"] == [4, 9], word),
    ("Paste puts the clipboard's text in the word's place, the caret after it", pasted["text"].startswith("The pasted line") and pasted["selection"] == [10, 10], pasted),
    ("a double tap selects the pasted word", again["selection"] == [4, 10], again),
    ("the pan of the strip leaves the note's text, and makes the selection a caret at its end as the keyboard goes", panned["text"] == again["text"] and panned["selection"] == [10, 10], panned),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
