#!/bin/bash
# A finger held on a row of the note list opens iOS's own menu at the finger, with no large preview, and leaves the swipe
# and the scroll as they were (#969). A finger that rests 0.3 s on a row and then scrolls the list, or swipes the row,
# opens no menu, and the swipe asks to delete. Once the menu is open the same finger, slid as far to the right as a swipe
# that deletes and lifted there beside the menu, swipes no row and scrolls nothing, and the menu stays. A tap outside
# closes it and does nothing else. Move to Notebook and Copy to Notebook open their submenus, whose item moves or copies
# the note, and Delete asks as the swipe does. A row held in Recently Deleted offers Restore and Delete Permanently….
# Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, to a copy of which
# it adds a notebook, "Work", in the simulator of an iPhone 17 Pro, where rows and buttons lie under its touches.
# A simulator plays no haptics, so it says nothing of them. The last line says whether every check is as expected; the
# pictures are read for whether the screen is dimmed, and are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s51-held-note-list-row"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
with_work="$out/with-work.sqlite"
cp "$SCENARIO_LIBRARY" "$with_work"
sqlite3 "$with_work" "INSERT INTO notebooks (id, name, created) SELECT randomblob(16), 'Work', created FROM notebooks LIMIT 1"
export SCENARIO_LIBRARY="$with_work"
notes_saved() {
  local data
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "SELECT count(*) FILTER (WHERE notebook_row = 1 AND deleted IS NULL),
    count(*) FILTER (WHERE notebook_row = 2 AND deleted IS NULL), count(*) FILTER (WHERE deleted IS NOT NULL) FROM notes" \
    > "$out/notes-$1.txt"
}
open_notes="drag:0.05,0.4,0.2,10,450,330,450"
finger=150,500
hold="hold:$finger,0.8"
slide_after_holding="drag:0.8,0.5,0.2,$finger,380,500"
filter="tap:368,96"
delete="button:Delete"
cancel="button:Cancel"
# Back at its end the list has its rows where they were, so that the next touch falls on a row and not between two.
to_the_end="drag:0.02,0.1,0,200,700,200,300"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 dump:before scrolled:before \
  "$hold" sleep:1.5 everylabel:held shot:held "tap:60,750" sleep:1.5 everylabel:closed dump:closed scrolled:closed \
  "drag:0.3,0.4,0.2,150,300,150,500" sleep:2 everylabel:scrolled scrolled:scrolled \
  "$to_the_end" sleep:2.5 "$to_the_end" sleep:2.5 scrolled:at-the-end \
  "$slide_after_holding" sleep:1.5 everylabel:slid shot:slid scrolled:slid \
  "tap:60,750" sleep:1.5 everylabel:slid-closed shot:slid-closed \
  "drag:0.3,0.3,0.1,100,500,290,500" sleep:1.5 alert:swiped everylabel:swiped shot:swiped "$cancel" sleep:1.5 away:2 >/dev/null
notes_saved untouched
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 \
  "$hold" sleep:1.5 "label:Copy to Notebook" sleep:1.5 everylabel:copy "label:Work" sleep:2 everylabel:copied away:2 >/dev/null
notes_saved copied
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 \
  "$hold" sleep:1.5 "label:Move to Notebook" sleep:1.5 everylabel:move shot:move "label:Work" sleep:2 away:2 >/dev/null
notes_saved moved
ask_to_delete=("$hold" sleep:1.5 "label:Delete" sleep:1.5)
delete_and_show_recently_deleted=("$delete" sleep:1.5 "$filter" sleep:1.5 "label:Recently Deleted" sleep:1.5)
hold_deleted="hold:150,148,0.8"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "${ask_to_delete[@]}" alert:delete shot:delete "${delete_and_show_recently_deleted[@]}" \
  "$hold_deleted" sleep:1.5 everylabel:deleted shot:deleted \
  "label:Delete Permanently…" sleep:1.5 alert:permanently shot:permanently "$cancel" sleep:1.5 away:2 >/dev/null
notes_saved deleted
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "${ask_to_delete[@]}" "${delete_and_show_recently_deleted[@]}" \
  "$hold_deleted" sleep:1.5 "label:Restore" sleep:2 away:2 >/dev/null
notes_saved restored
python3 -I - "$out" "$finger" <<'PY' | tee "$out/checks.txt"
import json, os, re, struct, subprocess, sys, tempfile
out, finger = sys.argv[1:]
FINGER_X, FINGER_Y = map(int, finger.split(","))
SCREEN_WIDTH, SCREEN_HEIGHT = 402, 874
BARE_PAPER, PIXELS_A_POINT = (300, 850), 3
DARKEST_BARE_PAPER = 240
NOTE_ITEMS = ["Move to Notebook", "Copy to Notebook", "Duplicate", "Delete"]
DELETED_ITEMS = ["Restore", "Delete Permanently…"]
def read(name):
    return open(os.path.join(out, name)).read()
def items(name):
    shown = json.loads(read(f"app-every-label-{name}.txt"))
    return sorted((frame["y"], frame["x"], frame["y"] + frame["height"], frame["x"] + frame["width"], label)
                  for label, _, frame in shown if label in NOTE_ITEMS + DELETED_ITEMS + ["Work"])
def labels(name):
    return [label for *_, label in items(name)]
def confirms(name):
    alert = json.loads(read(f"app-alert-{name}.json"))
    return alert and alert["buttons"][-1]["label"]
def paper_brightness(name):
    with tempfile.NamedTemporaryFile(suffix=".bmp") as copy:
        subprocess.run(["sips", "-s", "format", "bmp", os.path.join(out, f"app-{name}.png"), "--out", copy.name],
                       check=True, capture_output=True)
        data = open(copy.name, "rb").read()
    start, = struct.unpack_from("<I", data, 10)
    width, height = struct.unpack_from("<ii", data, 18)
    step = struct.unpack_from("<H", data, 28)[0] // 8
    x, y = (points * PIXELS_A_POINT for points in BARE_PAPER)
    line = y if height < 0 else height - 1 - y
    place = start + line * ((width * step * 8 + 31) // 32 * 4) + x * step
    return sum(data[place:place + 3]) // 3
def screen_is_dimmed(name):
    return paper_brightness(name) < DARKEST_BARE_PAPER
def list_offset(name):
    return float(re.search(r"note list=(-?[0-9.]+)", read(f"app-scrolled-{name}.txt")).group(1))
def notes(name):
    return read(f"notes-{name}.txt").strip()
def at_the_finger(found):
    return bool(found) and (
        0 <= found[0][0] <= FINGER_Y + 20 and FINGER_Y - 20 <= found[-1][2] <= SCREEN_HEIGHT
        and 0 <= found[0][1] <= FINGER_X <= found[0][3] <= SCREEN_WIDTH)
offsets = {name: list_offset(name) for name in ("before", "closed", "scrolled", "at-the-end", "slid")}
checks = [
    ("a held row's menu holds its items in the app's order", labels("held") == NOTE_ITEMS, labels("held")),
    ("it opens at the finger", at_the_finger(items("held")), items("held")),
    ("with no large preview, which would dim the list behind it", not screen_is_dimmed("held"), paper_brightness("held")),
    ("a tap outside closes it", labels("closed") == [], labels("closed")),
    ("and does nothing else", json.loads(read("app-closed.json")) == json.loads(read("app-before.json"))
     and offsets["closed"] == offsets["before"], offsets),
    ("a scroll that starts on a row opens no menu", labels("scrolled") == [], labels("scrolled")),
    ("and scrolls the list", offsets["closed"] - offsets["scrolled"] > 100, offsets),
    ("the finger that opened a menu, slid away, leaves it open", labels("slid") == NOTE_ITEMS, labels("slid")),
    ("and scrolls nothing", offsets["slid"] == offsets["at-the-end"] == offsets["before"], offsets),
    ("and swipes no row, so nothing asks to delete", labels("slid-closed") == [] and not screen_is_dimmed("slid-closed"), paper_brightness("slid-closed")),
    ("a swipe that starts on a row opens no menu", set(labels("swiped")) <= {"Delete"}, labels("swiped")),
    ("and asks to delete", confirms("swiped") == "Delete", confirms("swiped")),
    ("none of it changed a note", notes("untouched") == "20|0|0", notes("untouched")),
    ("Copy to Notebook opens the other notebooks", "Work" in labels("copy"), items("copy")),
    ("and copies the note", labels("copied") == [] and notes("copied") == "20|1|0", notes("copied")),
    ("Move to Notebook opens the other notebooks", "Work" in labels("move"), items("move")),
    ("and moves the note", notes("moved") == "19|1|0", notes("moved")),
    ("Delete asks first", confirms("delete") == "Delete", confirms("delete")),
    ("a row held in Recently Deleted offers its own items", labels("deleted") == DELETED_ITEMS, labels("deleted")),
    ("Delete Permanently… asks first", confirms("permanently") == "Delete Permanently", confirms("permanently")),
    ("and the note is still there once cancelled", notes("deleted") == "19|0|1", notes("deleted")),
    ("Restore brings the note back", notes("restored") == "20|0|0", notes("restored")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
