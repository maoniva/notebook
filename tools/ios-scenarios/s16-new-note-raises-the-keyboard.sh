#!/bin/bash
# A note made by the pull past the end is ready to type in: the keyboard rises with no tap on the text, though no
# note was being edited before, and letters typed on it go into the new note. Only the app runs it, on a library made
# by `generate-library --text short-note.txt --text second-short-note.txt`, as `s10-blank-paper` does. The last line
# says whether the keys were there to type on and the typed text is in the new note, at the caret.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s16-new-note-raises-the-keyboard"
pan="0.2,0.6,4"
SCENARIO_MODES=app SCENARIO_KEYBOARD_DOWN=1 bash "$here/run-scenario.sh" s16-new-note-raises-the-keyboard \
  show:end sleep:1 shot:before-pull dump:before-pull \
  "panon:Background:-1:-500:$pan" sleep:2 shot:after-pull dump:after-pull \
  "soft:Eggs" sleep:1 shot:typed dump:typed \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
def selection_and_its_line(state):
    start, end = state["selection"]
    text = state["text"]
    return start, end, text[text.rfind("\n", 0, start) + 1:].split("\n")[0]
after_pull, typed = state("after-pull"), state("typed")
start, end, line = selection_and_its_line(after_pull)
_, typed_to, typed_line = selection_and_its_line(typed)
checks = [
    ("the pull leaves a caret in an empty block", start == end and line == "", after_pull),
    ("the typed letters are at the caret", typed["text"][:typed_to].endswith("Eggs"), typed),
    ("the typed letters are the whole of their line", typed_line == "Eggs", typed),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
