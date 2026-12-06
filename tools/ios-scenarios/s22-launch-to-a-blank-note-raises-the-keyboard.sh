#!/bin/bash
# A launch that opens to a blank note is ready to type in: the keyboard is up as the app shows, with no tap on the
# text, and letters typed on it go into the blank note, at its start. Only the app runs it, with the keyboard down at
# launch, on a library made by `generate-library --text short-note.txt --text <a file holding one space>`, whose
# newest note is blank. The screenshots show the keyboard up at launch and the text where it was before it rose. The
# last line says whether the keys were there to type on and the typed text is in the blank note, at the caret.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s22-launch-to-a-blank-note-raises-the-keyboard"
SCENARIO_MODES=app SCENARIO_KEYBOARD_DOWN=1 bash "$here/run-scenario.sh" s22-launch-to-a-blank-note-raises-the-keyboard \
  shot:launched dump:launched \
  "soft:Eggs" sleep:1 shot:typed dump:typed \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
launched, typed = state("launched"), state("typed")
head = typed["selection"][1]
checks = [
    ("the launch leaves a caret", launched["selection"][0] == launched["selection"][1], launched),
    ("the typed letters are at the caret", typed["text"][:head].endswith("Eggs"), typed),
    ("the typed letters start the blank note", typed["text"][:head].split("\n")[-1] == "Eggs" and "Eggs" not in launched["text"], typed),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
