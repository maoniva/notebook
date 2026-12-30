#!/bin/bash
# The note list filter button, the notebook switcher, Note Actions and the date format's row open iOS's own menus
# (#968). Each menu keeps the app's order from top to bottom, lies whole on the screen and opens over its button, also
# the first of a launch: downwards from the filter button and Note Actions at the screen's top, upwards from the
# switcher at its foot. The switcher's menu has New, Rename and Delete side by side at its top, over the notebooks
# though it opens upwards, each read in full (#1105), and the notebook read with its count of notes (#1098), in words
# UIKit puts together from the item's title and subtitle. With one notebook a tap on Delete does nothing. A tap
# outside closes the filter's menu and does nothing else, though it falls on a row of the note list, which would close
# the sidebar and go to its note. The search field keeps the keyboard, its text and its caret while the filter's menu
# opens and closes. New opens the alert that asks for a name, "Set Written Date" iOS's own calendar, over which
# nothing of the app's lies under a finger, and a date format chosen in the settings pane's sheet is saved. Only the app runs
# it, on a library made by `generate-library` with `--text note.txt` given 20 times, so that rows of the note list lie
# under the taps, in the simulator of an iPhone 17 Pro, where the buttons lie under theirs. The last line says whether
# every check is as expected; the pictures are for looking at, dark.png among them, a menu of the app in dark while
# iOS is in light.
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
  "tap:150,300" sleep:1.5 dump:searched keyson:searched away:2 >/dev/null
data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
sqlite3 "$data/Documents/scenario.sqlite" "SELECT note_order FROM saved_choices" > "$out/note-order-saved.txt"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 \
  "$filter" sleep:1.5 "tap:150,500" wait:0.1 "$filter" sleep:1.5 everylabel:filter-soon-again >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 \
  "tap:200,803" sleep:1.5 everylabel:switcher shot:switcher \
  "label:Delete Notebook" sleep:1.5 everylabel:delete-tapped "label:New Notebook" sleep:2 alert:new-notebook shot:new-notebook "button:Cancel" sleep:1 >/dev/null
show_note_dates_in_a_copy_at "$out/note-dates-shown.sqlite"
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128"
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 kinds:info-sidebar \
  "tap:380,96" sleep:1.5 everylabel:actions shot:actions \
  "label:Set Written Date" sleep:1.5 everylabel:actions-chosen kinds:written-date shot:written-date "tap:64,457" sleep:1 >/dev/null
swipe_up_the_settings="drag:0.05,0.4,0.2,90,830,90,570"
today="$(date +%F)"
today_in_words="$(date "+%B %-d, %Y")"
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "tap:315,803" sleep:2 \
  "$swipe_up_the_settings" sleep:1.5 "$swipe_up_the_settings" sleep:1.5 "$swipe_up_the_settings" sleep:1.5 "tap:270,583" sleep:1.5 everylabel:format shot:format \
  "label:$today" sleep:1.5 everylabel:format-chosen shot:format-chosen "tap:366,573" sleep:1.5 away:2 >/dev/null
data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
sqlite3 "$data/Documents/scenario.sqlite" "SELECT value FROM synced_settings WHERE setting = 'note_date_format'" > "$out/format-saved.txt"
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "tap:315,803" sleep:2 "tap:335,660" sleep:1 \
  "tap:366,573" sleep:1.5 "$open_notes" sleep:2 "$filter" sleep:1.5 shot:dark "tap:150,500" sleep:1.5 >/dev/null
python3 -I - "$out" "$today_in_words" "$today" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out, today_in_words, today = sys.argv[1:]
FILTER, SWITCHER, ACTIONS, FORMAT = (346, 74, 390, 118), (74, 781, 328, 825), (366, 83, 394, 109), (219, 565, 382, 601)
SCREEN_WIDTH, SCREEN_HEIGHT = 402, 874
ORDERS = ["Written", "Created", "Edited", "Recently Deleted"]
EDITED_NOTE_ORDER = "2"
NOTEBOOK_BUTTONS = ["New Notebook", "Rename Notebook", "Delete Notebook"]
NOTEBOOK = "Notebook of a text file"
NOTEBOOK_WITH_ITS_COUNT = f"{NOTEBOOK}, 20 notes"
NOTE_ACTIONS = ["Set Written Date", "Delete Note"]
FORMATS = [today_in_words, today, "Custom"]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
def keys(name):
    return len(json.load(open(os.path.join(out, f"app-keys-{name}.txt"))))
def kinds(name):
    return {line.split(",")[0] for line in open(os.path.join(out, f"app-kinds-{name}.txt")).read().split()}
def saved(name):
    return open(os.path.join(out, f"{name}-saved.txt")).read().strip()
def items(name, labels):
    shown = json.load(open(os.path.join(out, f"app-every-label-{name}.txt")))
    return sorted((frame["y"], frame["x"], frame["y"] + frame["height"], frame["x"] + frame["width"], label)
                  for label, _, frame in shown if label in labels or (label or "").startswith(f"{NOTEBOOK}, ") and NOTEBOOK in labels)
def in_order(found, labels):
    return [label for *_, label in found] == labels
def on_the_screen(found):
    return bool(found) and all(0 <= top and 0 <= left and bottom <= SCREEN_HEIGHT and right <= SCREEN_WIDTH
                               for top, left, bottom, right, _ in found)
def side_by_side(found):
    return max(item[0] for item in found) - min(item[0] for item in found) < 1 if found else False
def opens_over(found, button):
    if not on_the_screen(found):
        return False
    left, top, right, bottom = button
    return (min(item[1] for item in found) < right and max(item[3] for item in found) > left
            and found[0][0] < bottom + 20 and found[-1][2] > top - 20)
filter_menu, switcher_menu = items("filter", ORDERS), items("switcher", NOTEBOOK_BUTTONS + [NOTEBOOK])
actions_menu, format_menu = items("actions", NOTE_ACTIONS), items("format", FORMATS)
searching, searched = state("searching"), state("searched")
checks = [
    ("the filter's menu holds its items in the app's order", in_order(filter_menu, ORDERS), filter_menu),
    ("it opens over its button, downwards", opens_over(filter_menu, FILTER) and filter_menu[-1][2] > FILTER[3], filter_menu),
    ("a tap outside closes it", items("filter-closed", ORDERS) == [], items("filter-closed", ORDERS)),
    ("and reaches nothing under it", state("filter-closed") == state("before"), state("filter-closed")["selection"]),
    ("the filter button then opens it again", in_order(items("filter-again", ORDERS), ORDERS), items("filter-again", ORDERS)),
    ("a choice closes it", items("filter-chosen", ORDERS) == [], items("filter-chosen", ORDERS)),
    ("and is saved as the note order", saved("note-order") == EDITED_NOTE_ORDER, saved("note-order")),
    ("a tap on the button as the menu closes opens it again", in_order(items("filter-soon-again", ORDERS), ORDERS), items("filter-soon-again", ORDERS)),
    ("it opens over the keyboard", in_order(items("filter-over-keyboard", ORDERS), ORDERS), items("filter-over-keyboard", ORDERS)),
    ("which stays up once it closes", keys("searched") == keys("searching") > 20, (keys("searching"), keys("searched"))),
    ("with the field's text and caret as they were", searching["text"] == "lorem" and searched == searching, searched),
    ("the switcher's menu holds New, Rename and Delete side by side", in_order(switcher_menu[:3], NOTEBOOK_BUTTONS) and side_by_side(switcher_menu[:3]), switcher_menu),
    ("over the notebook", any(item[4].startswith(NOTEBOOK) and item[0] >= switcher_menu[0][2] for item in switcher_menu[3:]), switcher_menu),
    ("read with its count of notes", NOTEBOOK_WITH_ITS_COUNT in [label for *_, label in switcher_menu], switcher_menu),
    ("a tap on Delete with one notebook leaves it open", in_order(items("delete-tapped", NOTEBOOK_BUTTONS), NOTEBOOK_BUTTONS), items("delete-tapped", NOTEBOOK_BUTTONS)),
    ("it opens over its button, upwards", opens_over(switcher_menu, SWITCHER) and switcher_menu[-1][2] <= SWITCHER[3], switcher_menu),
    ("New opens an alert whose empty field has the focus", (field := json.load(open(os.path.join(out, "app-alert-new-notebook.json")))["field"])["text"] == "" and field["has_keyboard"], field),
    ("Note Actions holds its items in the app's order", in_order(actions_menu, NOTE_ACTIONS), actions_menu),
    ("it opens over its button, downwards", opens_over(actions_menu, ACTIONS) and actions_menu[-1][2] > ACTIONS[3], actions_menu),
    ("Set Written Date closes it", items("actions-chosen", NOTE_ACTIONS) == [], items("actions-chosen", NOTE_ACTIONS)),
    ("and opens the calendar, over the app", kinds("written-date") == {"Control"} != kinds("info-sidebar"), kinds("written-date")),
    ("the date format's menu holds its items in the app's order", in_order(format_menu, FORMATS), format_menu),
    ("it opens over its row", opens_over(format_menu, FORMAT), format_menu),
    ("a format chosen closes it", items("format-chosen", FORMATS) == [], items("format-chosen", FORMATS)),
    ("and is saved", saved("format") == "yyyy-MM-dd", saved("format")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
