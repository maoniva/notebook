#!/bin/bash
# Letters typed on the on-screen keyboard go into the notes sidebar's search field, the kit's text field leaf, and
# the field's text input answers the platform as the notebook view's does. The notes sidebar is opened with a pan from
# the left edge, with the keyboard down, and a tap on the search button at the left of its foot, where it lies on an
# iPhone 17 Pro, grows it into the search field and raises the keyboard. Only the app runs it, on a library made by
# `generate-library --text note.txt`.
# The last line says whether the typed word is the field's whole text with the caret after it, its first letter left
# small as iOS's own search field leaves it, where the notebook view would make it a capital, and whether a Delete took
# its last letter.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s24-search-field-typing"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 \
  "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 shot:opened \
  "tap:39,803" sleep:1.5 shot:focused dump:focused \
  "soft:lorem" sleep:1.5 shot:typed dump:typed \
  "soft:⌫" sleep:1 shot:deleted dump:deleted >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
focused, typed, deleted = state("focused"), state("typed"), state("deleted")
checks = [
    ("the tap leaves the field empty with a caret", focused["text"] == "" and focused["selection"] == [0, 0], focused),
    ("the typed word is the field's whole text, uncapitalised, the caret after it", typed["text"] == "lorem" and typed["selection"] == [5, 5], typed),
    ("a Delete takes the last letter", deleted["text"] == "lore" and deleted["selection"] == [4, 4], deleted),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
