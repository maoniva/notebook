#!/bin/bash
# Letters typed on the on-screen keyboard go into the field of the alert that asks for a new notebook's name, which is
# iOS's own (#1107). The notes sidebar is opened with a pan from the left edge, with the keyboard down, then the
# notebook switcher, in the middle of its foot, and the button New of its menu, which reads "New Notebook"; the alert's
# field takes the focus and raises the keyboard by itself. Only the app runs it, on a library made by `generate-library
# --text short-note.txt`, in the simulator of an iPhone 17 Pro, where the switcher lies under the tap; the menu and the
# alert are iOS's own, whose buttons and items have labels. The last line says whether the field is empty at first,
# whether the typed word and a Delete change the field's text alone, and whether Cancel leaves the note as it was.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s25-dialog-field-typing"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 dump:before \
  "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 "tap:200,803" sleep:1.5 shot:menu \
  "label:New Notebook" sleep:2 shot:dialog alert:dialog \
  "soft:lorem" sleep:1.5 shot:typed alert:typed \
  "soft:⌫" sleep:1 shot:deleted alert:deleted \
  "button:Cancel" sleep:1.5 dump:cancelled >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
def field(name):
    return json.load(open(os.path.join(out, f"app-alert-{name}.json")))["field"]
before, cancelled = state("before"), state("cancelled")
dialog, typed, deleted = field("dialog"), field("typed"), field("deleted")
checks = [
    ("the note has the focus at first", before["text"].startswith("The first line"), before),
    ("the alert's field takes the keyboard, empty", dialog["text"] == "" and dialog["has_keyboard"], dialog),
    ("the typed word is the field's whole text, the caret after it", typed["text"].lower() == "lorem" and typed["selection"] == [5, 5], typed),
    ("a Delete takes the last letter", deleted["text"].lower() == "lore" and deleted["selection"] == [4, 4], deleted),
    ("Cancel leaves the note and its caret as they were", cancelled == before, cancelled),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
