#!/bin/bash
# A finger held still on a button that opens a menu opens iOS's own menu while it is still down (#1086): the note list
# filter button, the notebook switcher, Note Actions and the date format's row in the settings pane's sheet. The button
# shows it is pressed first, and the screen is filmed to tell how long after that the menu is seen. The finger lifted
# without a slide leaves the menu open, and one tap outside then closes it, so it opened once. Slid on to an item and
# lifted there it chooses the item, and Note Actions' slide scrolls nothing. A pan of the strip that starts on the filter button or the switcher, and a scroll
# that starts on Note Actions or the date format's row, open no menu.
# Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, in the simulator of
# an iPhone 17 Pro, where the buttons lie under its touches. It needs `ffmpeg`. The last line says whether every check is
# as expected; the films are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s55-menu-button-held"
rm -rf "$out"
mkdir -p "$out"
notes_sidebar_from_note="drag:0.05,0.4,0.2,10,450,330,450"
info_sidebar_from_note="timeddrag:0.02,0.15,0,330,128,30,128"
swipe_up_the_settings="drag:0.05,0.4,0.2,90,830,90,570"
labels() {
  bash "$here/hid.sh" labels > "$out/$1.json"
}
held() {
  local name="$1" place="$2" outside="$3"
  film "$out/$name" "hold:$place,1.5"
  labels "$name-held"
  steps "$outside" wait:1.5
  labels "$name-closed"
}
saved_in_the_library_once_the_app_is_left() {
  xcrun simctl launch "$SCENARIO_UDID" com.apple.mobilesafari >/dev/null
  sleep 2
  local data
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "$1"
}
place_of() {
  python3 -I -c '
import json, sys
frame = next(frame for label, _, frame in json.load(open(sys.argv[1])) if label == sys.argv[2])
middle = lambda at, size: round(frame[at] + frame[size] / 2)
print(middle("x", "width"), middle("y", "height"), sep=",")' "$out/$1.json" "$2"
}
not_opened() {
  steps "$2" wait:1.5
  labels "$1"
}
show_note_dates_in_a_copy_at "$out/note-dates-shown.sqlite"
bash "$here/scenario.sh" keyboards "en_US@sw=QWERTY;hw=Automatic" "emoji@sw=Emoji"
launch_past_the_keyboards_tip
steps "$notes_sidebar_from_note" wait:1.5
held filter 368,96 "tap:150,560"
held switcher 200,803 "tap:150,300"
edited="$(place_of filter-held Edited)"
new_notebook="$(place_of switcher-held "New Notebook")"
steps "timeddrag:0.6,0.3,0.1,368,96,$edited" wait:1.5
labels filter-slid
steps "timeddrag:0.6,0.3,0.1,200,803,$new_notebook" wait:2
labels switcher-slid
bash "$here/scenario.sh" shot "$out/switcher-slid.png"
saved_in_the_library_once_the_app_is_left "SELECT note_order FROM saved_choices" > "$out/note-order-saved.txt"
launch_past_the_keyboards_tip
steps "$notes_sidebar_from_note" wait:1.5
not_opened filter-panned "drag:0.03,0.3,0.3,368,96,300,96"
not_opened switcher-panned "drag:0.03,0.3,0.3,250,803,180,803"
launch_past_the_keyboards_tip
steps "$info_sidebar_from_note" wait:1.5
held actions 380,96 "tap:200,560"
written_date="$(place_of actions-held "Set Written Date")"
labels actions-before-the-slide
film "$out/actions-slid" "timeddrag:0.6,0.3,0.1,380,96,$written_date"
labels actions-slid
steps "tap:64,457" wait:1.5
labels actions-after-the-slide
launch_past_the_keyboards_tip
steps "$info_sidebar_from_note" wait:1.5
not_opened actions-scrolled "drag:0.03,0.3,0.3,380,96,380,300"
launch_past_the_keyboards_tip
steps "$info_sidebar_from_note" wait:1.5 "tap:315,803" wait:2 "$swipe_up_the_settings" wait:1.5 "$swipe_up_the_settings" wait:1.5 "$swipe_up_the_settings" wait:3
held format 270,583 "tap:150,300"
iso_date="$(place_of format-held "$(date +%F)")"
film "$out/format-scrolled" "drag:0.03,0.3,0.3,270,583,270,720"
labels format-scrolled
steps "$swipe_up_the_settings" wait:3 "timeddrag:0.6,0.3,0.1,270,583,$iso_date" wait:1.5
saved_in_the_library_once_the_app_is_left "SELECT value FROM synced_settings WHERE setting = 'note_date_format'" > "$out/date-format-saved.txt"
xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
python3 -I - "$here" "$out" "$(date +%F)" <<'PY' | tee "$out/checks.txt"
import json, os, sys
here, out, today = sys.argv[1:]
sys.path.insert(0, here)
from film_frames import ACTIONS, EVERY, FILTER, FORMAT, HEIGHT, SHEET_TOP, STATUS_BAR_BOTTOM, SWITCHER, WIDTH, changed_places, frames
PRESS_DIFFERS_BY, MENU_DIFFERS_BY = 6, 16
PLACES_OF_A_PRESS, PLACES_OF_A_MENU = 8, 60
EDITED_NOTE_ORDER = "2"
ISO_DATE_FORMAT = "yyyy-MM-dd"
OPENS_WITHIN_MS = {"filter": 600, "switcher": 600, "actions": 750, "format": 750}
MENUS = {"filter": (FILTER, "Recently Deleted"), "switcher": (SWITCHER, "New Notebook"),
         "actions": (ACTIONS, "Set Written Date"), "format": (FORMAT, today)}
def shows(name, label):
    return any(shown == label for shown, _, _ in json.load(open(os.path.join(out, f"{name}.json"))))
def notebook_offset(name):
    return next(frame["y"] for _, kind, frame in json.load(open(os.path.join(out, f"{name}.json"))) if kind == "TextArea")
def share_changed(name, below=0):
    film = [frame for _, frame in frames(os.path.join(out, f"{name}.mp4"))]
    changed = [place for place in changed_places(film[-1], film[0], PRESS_DIFFERS_BY) if place[1] >= below]
    return round(len(changed) * EVERY * EVERY / (WIDTH * (HEIGHT - max(below, STATUS_BAR_BOTTOM))), 3)
def pressed_and_opened(name, button):
    moves_up_to = 3 if name == "format" else 1
    left, top, right, bottom = button
    def on_button(place):
        return left <= place[0] < right and top <= place[1] < bottom
    (_, before), *film = frames(os.path.join(out, f"{name}.mp4"))
    pressed = None
    for time, frame in film:
        if pressed is None and sum(map(on_button, changed_places(frame, before, PRESS_DIFFERS_BY, moves_up_to))) >= PLACES_OF_A_PRESS:
            pressed = time
        if sum(not on_button(place) for place in changed_places(frame, before, MENU_DIFFERS_BY, moves_up_to)) >= PLACES_OF_A_MENU:
            return pressed, time
    return pressed, None
checks = []
for name, (button, item) in MENUS.items():
    pressed, opened = pressed_and_opened(name, button)
    waited = None if None in (pressed, opened) else round((opened - pressed) * 1000)
    checks += [
        (f"{name}: the button shows it is pressed, then the menu opens under the finger still down", waited is not None and 0 < waited < OPENS_WITHIN_MS[name], f"{waited} ms later"),
        (f"{name}: the finger lifts and the menu stays", shows(f"{name}-held", item), item),
        (f"{name}: one tap outside closes it", not shows(f"{name}-closed", item), item),
    ]
format_saved = open(os.path.join(out, "date-format-saved.txt")).read().strip()
saved = open(os.path.join(out, "note-order-saved.txt")).read().strip()
checks += [
    ("a finger slid on to Edited chooses it", saved == EDITED_NOTE_ORDER and not shows("filter-slid", "Recently Deleted"), saved),
    ("a finger slid on to New Notebook chooses it, whose dialog raises the keyboard", shows("switcher-slid", "q") and not shows("switcher-slid", "Rename Notebook"), "q"),
    ("a finger slid on to Set Written Date chooses it, whose calendar dims the screen, more of it than a menu covers", (dimmed := share_changed("actions-slid")) > 0.4, dimmed),
    ("a slide from Note Actions scrolls no notebook", notebook_offset("actions-after-the-slide") == notebook_offset("actions-before-the-slide"), notebook_offset("actions-after-the-slide")),
    ("a finger slid on to a date format chooses it", format_saved == ISO_DATE_FORMAT, format_saved),
    ("a pan from the filter button opens nothing", not shows("filter-panned", "Recently Deleted"), ""),
    ("a pan from the switcher opens nothing", not shows("switcher-panned", "New Notebook"), ""),
    ("a scroll from Note Actions opens nothing", not shows("actions-scrolled", "Set Written Date"), ""),
    ("a scroll from Note Actions scrolls the notebook", notebook_offset("actions-scrolled") > notebook_offset("actions-before-the-slide"), notebook_offset("actions-scrolled")),
    ("a scroll from the date format's row opens nothing", not shows("format-scrolled", today), ""),
    ("a scroll from the date format's row scrolls the settings", (moved := share_changed("format-scrolled", SHEET_TOP)) > 0.03, moved),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
