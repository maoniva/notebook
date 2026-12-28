#!/bin/bash
# The note list filter button and the notebook switcher open iOS's own menus (#968). Each menu keeps the app's order
# from top to bottom, lies whole on the screen and opens over or beside its button: downwards from the filter button at
# the screen's top, upwards from the switcher at its foot. A tap outside closes the filter's menu and does nothing else,
# though it falls on a row of the note list, which would close the sidebar and go to its note. The search field keeps the
# keyboard, its text and its caret while the filter's menu opens and closes. "New Notebook…" opens the dialog that asks
# for a name. Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, so
# that rows of the note list lie under the taps, in the simulator of an iPhone 17 Pro, where the two buttons lie under
# theirs. The last line says whether every check is as expected; the pictures are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s50-platform-menus"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
open_notes="drag:0.05,0.4,0.2,10,450,330,450"
filter="tap:368,96"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 dump:before \
  "$filter" sleep:1.5 everylabel:filter shot:filter "tap:150,500" sleep:1.5 everylabel:filter-closed dump:filter-closed \
  "$filter" sleep:1.5 everylabel:filter-again "label:Edited" sleep:1.5 everylabel:filter-chosen shot:filter-chosen \
  "tap:39,803" sleep:1.5 "soft:lorem" sleep:1 dump:searching keyson:searching \
  "$filter" sleep:1.5 everylabel:filter-over-keyboard shot:filter-over-keyboard \
  "tap:150,300" sleep:1.5 dump:searched keyson:searched >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 \
  "tap:200,803" sleep:1.5 everylabel:switcher shot:switcher \
  "label:New Notebook…" sleep:2 dump:new-notebook shot:new-notebook >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
FILTER, SWITCHER = (74, 118), (781, 825)
SCREEN_HEIGHT = 874
ORDERS = ["Written", "Created", "Edited", "Recently Deleted"]
NOTEBOOK_ACTIONS = ["New Notebook…", "Rename Notebook…", "Delete Notebook…"]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
def keys(name):
    return len(json.load(open(os.path.join(out, f"app-keys-{name}.txt"))))
def items(name, labels):
    shown = json.load(open(os.path.join(out, f"app-every-label-{name}.txt")))
    return sorted((frame["y"], frame["y"] + frame["height"], label) for label, _, frame in shown if label in labels)
def in_order(found, labels):
    return [label for _, _, label in found] == labels
def on_the_screen(found):
    return bool(found) and found[0][0] >= 0 and found[-1][1] <= SCREEN_HEIGHT
filter_menu, switcher_menu = items("filter", ORDERS), items("switcher", NOTEBOOK_ACTIONS)
searching, searched = state("searching"), state("searched")
checks = [
    ("the filter's menu holds its items in the app's order", in_order(filter_menu, ORDERS), filter_menu),
    ("it opens downwards, whole on the screen", on_the_screen(filter_menu) and filter_menu[0][0] >= FILTER[0], filter_menu),
    ("a tap outside closes it", items("filter-closed", ORDERS) == [], items("filter-closed", ORDERS)),
    ("and reaches nothing under it", state("filter-closed") == state("before"), state("filter-closed")["selection"]),
    ("the filter button then opens it again", in_order(items("filter-again", ORDERS), ORDERS), items("filter-again", ORDERS)),
    ("a choice closes it", items("filter-chosen", ORDERS) == [], items("filter-chosen", ORDERS)),
    ("it opens over the keyboard", in_order(items("filter-over-keyboard", ORDERS), ORDERS), items("filter-over-keyboard", ORDERS)),
    ("which stays up once it closes", keys("searched") == keys("searching") > 20, (keys("searching"), keys("searched"))),
    ("with the field's text and caret as they were", searching["text"] == "lorem" and searched == searching, searched),
    ("the switcher's menu holds its items in the app's order", in_order(switcher_menu, NOTEBOOK_ACTIONS), switcher_menu),
    ("it opens upwards, whole on the screen", on_the_screen(switcher_menu) and switcher_menu[-1][1] <= SWITCHER[1], switcher_menu),
    ("New Notebook… opens a dialog whose field has the focus", state("new-notebook")["text"] == "", state("new-notebook")["text"]),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
