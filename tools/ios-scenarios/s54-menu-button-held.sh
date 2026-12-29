#!/bin/bash
# A finger held still on a button that opens a menu opens iOS's own menu while it is still down (#1086): the note list
# filter button, the notebook switcher, Note Actions and the date format's row in the settings pane's sheet. The button
# shows it is pressed first, and the screen is filmed to tell how long after that the menu is seen. The finger lifted
# without a slide leaves the menu open, and one tap outside then closes it, so it opened once. Slid on to an item and
# lifted there it chooses the item. A pan of the strip that starts on the filter button or the switcher, and a scroll
# that starts on Note Actions or the date format's row, open no menu.
# Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, in the simulator of
# an iPhone 17 Pro, where the buttons lie under its touches. It needs `ffmpeg`. The last line says whether every check is
# as expected; the films are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s54-menu-button-held"
rm -rf "$out"
mkdir -p "$out"
notes_sidebar_from_note="drag:0.05,0.4,0.2,10,450,330,450"
info_sidebar_from_note="timeddrag:0.02,0.15,0,330,128,30,128"
to_the_settings_end="drag:0.05,0.4,0.2,90,830,90,570"
steps() {
  bash "$here/hid.sh" "$@" >/dev/null
}
labels() {
  bash "$here/hid.sh" labels > "$out/$1.json"
}
launch() {
  bash "$here/scenario.sh" launch app
  steps maybe:Continue wait:1
}
held() {
  local name="$1" place="$2" outside="$3" log="$out/$1.log"
  xcrun simctl io "$SCENARIO_UDID" recordVideo --codec h264 --force "$out/$name.mp4" >/dev/null 2>"$log" &
  local video=$!
  until grep -q "Recording started" "$log"; do sleep 0.1; done
  steps wait:0.7 "hold:$place,1.5" wait:0.5
  kill -INT "$video"
  wait "$video" || true
  labels "$name-held"
  steps "$outside" wait:1.5
  labels "$name-closed"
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
written="$out/note-dates-shown.sqlite"
cp "$SCENARIO_LIBRARY" "$written"
sqlite3 "$written" "INSERT INTO synced_settings (notebook_row, setting, platform, value, changed)
  VALUES (NULL, 'note_date_shown', '', 'written', 1)"
export SCENARIO_LIBRARY="$written"
bash "$here/scenario.sh" keyboards "en_US@sw=QWERTY;hw=Automatic" "emoji@sw=Emoji"
launch
steps "$notes_sidebar_from_note" wait:1.5
held filter 368,96 "tap:150,560"
held switcher 200,803 "tap:150,300"
edited="$(place_of filter-held Edited)"
new_notebook="$(place_of switcher-held "New Notebook…")"
steps "timeddrag:0.6,0.3,0.1,368,96,$edited" wait:1.5
labels filter-slid
steps "timeddrag:0.6,0.3,0.1,200,803,$new_notebook" wait:2
labels switcher-slid
bash "$here/scenario.sh" shot "$out/switcher-slid.png"
xcrun simctl launch "$SCENARIO_UDID" com.apple.mobilesafari >/dev/null
sleep 2
data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
sqlite3 "$data/Documents/scenario.sqlite" "SELECT note_order FROM saved_choices" > "$out/note-order-saved.txt"
launch
steps "$notes_sidebar_from_note" wait:1.5
not_opened filter-panned "drag:0.03,0.3,0.3,368,96,300,96"
not_opened switcher-panned "drag:0.03,0.3,0.3,250,803,180,803"
launch
steps "$info_sidebar_from_note" wait:1.5
held actions 380,96 "tap:200,560"
not_opened actions-scrolled "drag:0.03,0.3,0.3,380,96,380,300"
launch
steps "$info_sidebar_from_note" wait:1.5 "tap:315,803" wait:2 "$to_the_settings_end" wait:1.5 "$to_the_settings_end" wait:1.5 "$to_the_settings_end" wait:3
held format 270,583 "tap:150,300"
not_opened format-scrolled "drag:0.03,0.3,0.3,270,583,270,720"
xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
python3 -I - "$here" "$out" "$(date +%F)" <<'PY' | tee "$out/checks.txt"
import json, os, sys
here, out, today = sys.argv[1:]
sys.path.insert(0, here)
from film_frames import changed_places, frames
PRESS_DIFFERS_BY, MENU_DIFFERS_BY = 6, 16
PLACES_OF_A_PRESS, PLACES_OF_A_MENU = 8, 60
SURELY_BEFORE_THE_LIFT = 1.0
EDITED_NOTE_ORDER = "2"
MENUS = {"filter": ((346, 74, 390, 118), "Recently Deleted"), "switcher": ((74, 781, 328, 825), "New Notebook…"),
         "actions": ((366, 83, 394, 109), "Set Written Date"), "format": ((219, 565, 382, 601), today)}
def shows(name, label):
    return any(shown == label for shown, _, _ in json.load(open(os.path.join(out, f"{name}.json"))))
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
        (f"{name}: the button shows it is pressed, then the menu opens under the finger still down", waited is not None and 0 < waited < SURELY_BEFORE_THE_LIFT * 1000, f"{waited} ms later"),
        (f"{name}: the finger lifts and the menu stays", shows(f"{name}-held", item), item),
        (f"{name}: one tap outside closes it", not shows(f"{name}-closed", item), item),
    ]
saved = open(os.path.join(out, "note-order-saved.txt")).read().strip()
checks += [
    ("a finger slid on to Edited chooses it", saved == EDITED_NOTE_ORDER and not shows("filter-slid", "Recently Deleted"), saved),
    ("a finger slid on to New Notebook… chooses it, which closes the menu", not shows("switcher-slid", "Rename Notebook…"), "Rename Notebook…"),
    ("a pan from the filter button opens nothing", not shows("filter-panned", "Recently Deleted"), ""),
    ("a pan from the switcher opens nothing", not shows("switcher-panned", "New Notebook…"), ""),
    ("a scroll from Note Actions opens nothing", not shows("actions-scrolled", "Set Written Date"), ""),
    ("a scroll from the date format's row opens nothing", not shows("format-scrolled", today), ""),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
