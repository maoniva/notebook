#!/bin/bash
# Letters typed on the on-screen keyboard go into a dialog's field, the kit's text field leaf in the dialog that asks
# for a new notebook's name. The notes sidebar is opened with a pan from the left edge, with the keyboard down, then the
# notebook switcher, in the middle of its foot, and the button New of its menu, which reads "New Notebook"; the dialog's field takes the focus and raises
# the keyboard by itself. Only the app runs it, on a library made by `generate-library --text short-note.txt`, in the
# simulator of an iPhone 17 Pro, where the switcher lies under the tap; the menu is iOS's own, whose buttons and items have labels. The last line says whether the
# field is empty at first, whether the typed word and a Delete change the field's text alone, and whether a double tap
# selects the word and a drag of the end's handle moves that end alone (#1010).
# dialog.png is for looking at: the platform's caret lies in the field, which the rising keyboard moved, and no other
# caret shows.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s25-dialog-field-typing"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 dump:before \
  "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 "tap:200,803" sleep:1.5 shot:menu \
  "label:New Notebook" sleep:2 shot:dialog dump:dialog \
  "soft:lorem" sleep:1.5 shot:typed dump:typed \
  "soft:⌫" sleep:1 shot:deleted dump:deleted \
  "placeat:2:dtap" sleep:1.5 "handledrag:end:4:0,14:0.1,0.35,0.1:-14,0" shot:end >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
word, dragged = state("end-before"), state("end-after")
before, dialog, typed, deleted = state("before"), state("dialog"), state("typed"), state("deleted")
checks = [
    ("the note has the focus at first", before["text"].startswith("The first line"), before),
    ("the dialog's field takes the focus, empty", dialog["text"] == "" and dialog["selection"] == [0, 0], dialog),
    ("the typed word is the field's whole text, the caret after it", typed["text"].lower() == "lorem" and typed["selection"] == [5, 5], typed),
    ("a Delete takes the last letter", deleted["text"].lower() == "lore" and deleted["selection"] == [4, 4], deleted),
    ("a double tap selects the word", word["selection"] == [0, 4], word),
    ("the end's handle moves the end alone", dragged["selection"][0] == 0 and 0 < dragged["selection"][1] < 4, dragged),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
