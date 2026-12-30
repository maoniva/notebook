#!/bin/bash
# The iPhone stays on the note list (#1085). The last note, which holds the caret, is deleted from the note list by its
# swipe: the list still shows, with the keyboard down. The app is left there and launched again on the library it
# saved, and opens at the note list with the keyboard down, in a film of which no frame shows the rows anywhere but
# where they rest. Left from the notebook view it opens at the notebook view. Only the app runs it, on a library made
# by `generate-library` with `--text note.txt` given 20 times, in the simulator of an iPhone 17 Pro, where the last row
# lies under its touch. Whether the list shows is read from whether its scroll view is there. The last line says
# whether every check is as expected; the pictures are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s54-note-list-stays"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
open_notes="drag:0.05,0.4,0.2,10,450,330,450"
close_notes="drag:0.05,0.4,0.2,370,450,50,450"
swipe_the_last_row="drag:0.3,0.3,0.1,100,715,290,715"
delete="button:Delete"
keep_what_was_saved() {
  local data
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" ".backup '$out/$1.sqlite'"
  sqlite3 "$out/$1.sqlite" "SELECT count(*) FROM notes WHERE deleted IS NULL" > "$out/notes-$1.txt"
}
bash "$here/drive.sh" "$out" app sleep:1 scrolled:launched "$open_notes" sleep:2 scrolled:opened shot:opened \
  "$swipe_the_last_row" sleep:1.5 shot:asked "$delete" sleep:2 scrolled:deleted keyson:deleted shot:deleted away:2 >/dev/null
keep_what_was_saved left-from-the-list
xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
SCENARIO_LIBRARY="$out/left-from-the-list.sqlite" film_while "$out/opening" bash "$here/scenario.sh" launch app
python3 -I "$here/opening_shift.py" "$out/opening.mp4" > "$out/opening-shifts.txt"
SCENARIO_LIBRARY="$out/left-from-the-list.sqlite" bash "$here/drive.sh" "$out" app \
  scrolled:list-again keyson:list-again shot:list-again "$close_notes" sleep:2 scrolled:closed away:2 >/dev/null
keep_what_was_saved left-from-the-notebook
SCENARIO_LIBRARY="$out/left-from-the-notebook.sqlite" bash "$here/drive.sh" "$out" app \
  scrolled:notebook-again shot:notebook-again >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, sys
out = sys.argv[1]
def read(name):
    return open(os.path.join(out, name)).read().strip()
def list_shows(name):
    return "note list=" in read(f"app-scrolled-{name}.txt")
def list_offset(name):
    return re.search(r"note list=(-?[0-9.]+)", read(f"app-scrolled-{name}.txt")).group(1)
opening_shifts = read("opening-shifts.txt").split()
def keyboard_is_down(name):
    return read(f"app-keys-{name}.txt").endswith("[]")
checks = [
    ("a first launch opens at the notebook view", not list_shows("launched"), read("app-scrolled-launched.txt")),
    ("the pan opens the note list", list_shows("opened"), read("app-scrolled-opened.txt")),
    ("the swiped note is deleted", read("notes-left-from-the-list.txt") == "19", read("notes-left-from-the-list.txt")),
    ("and the note list still shows", list_shows("deleted"), read("app-scrolled-deleted.txt")),
    ("with the keyboard down", keyboard_is_down("deleted"), read("app-keys-deleted.txt")),
    ("left from the note list the app opens at it", list_shows("list-again"), read("app-scrolled-list-again.txt")),
    ("its rows where they rest from the first frame", len(opening_shifts) > 10 and set(opening_shifts) == {"0"}, opening_shifts),
    ("with the last row, the marked one, as clear of the controls as before", list_offset("list-again") == list_offset("deleted"), read("app-scrolled-list-again.txt")),
    ("with the keyboard down there too", keyboard_is_down("list-again"), read("app-keys-list-again.txt")),
    ("the pan back closes the note list", not list_shows("closed"), read("app-scrolled-closed.txt")),
    ("left from the notebook view the app opens at it", not list_shows("notebook-again"), read("app-scrolled-notebook-again.txt")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
