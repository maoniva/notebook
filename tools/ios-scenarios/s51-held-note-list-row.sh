#!/bin/bash
# A finger held on a row of the note list has iOS lift the row and open its menu beside it, and leaves the swipe and the
# scroll as they were (#969, #1092). A finger that rests 0.3 s on a row and then scrolls the list, swipes the row or
# pans the strip lifts nothing, and the swipe asks to delete. Once the menu is open the same finger, slid as far to the right as a swipe
# that deletes and lifted there, swipes no row and scrolls nothing, and one slid onto an item and lifted there chooses it.
# A tap outside closes the menu and does nothing else, as does a tap on the lifted row, and going to another app closes
# it. After each the list looks as before the row was held, as it does once Delete is cancelled, and a row held again
# while the last one still fades lifts too. Move to Notebook and Copy to Notebook open their submenus,
# whose item moves or copies the note, and Delete asks as the swipe does. A row held in Recently Deleted offers Restore
# and Delete Permanently…, and a search hit the items of a row. Only the app runs it, on a library made by
# `generate-library` with `--text note.txt` given 20 times, to a copy of which it adds a notebook, "Work", in the
# simulator of an iPhone 17 Pro, where rows and buttons lie under its touches. A simulator plays no haptics, so it
# says nothing of them. The last line says whether every check is as expected; the pictures are read for whether the
# screen is dimmed and for whether the list is as it was. The films, of a row, the marked row and the row whose note is
# deleted or duplicated, in the light and the dark appearance, are for looking at.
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
hold_again="hold:$finger,1.0"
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
  shot:at-rest "$hold" sleep:1.5 "tap:$finger" sleep:2 everylabel:row-tapped dump:row-tapped shot:row-tapped \
  "$hold" sleep:1.5 away:2 sleep:1 everylabel:been-away shot:been-away \
  "$hold" sleep:1.5 "label:Delete" sleep:1.5 "$cancel" sleep:2 everylabel:delete-cancelled shot:delete-cancelled \
  "$hold" wait:1.2 "tap:60,750" wait:0.05 "$hold_again" sleep:1.5 everylabel:again-after-50-ms "tap:60,750" sleep:2 \
  "$hold" wait:1.2 "tap:60,750" wait:0.3 "$hold_again" sleep:1.5 everylabel:again-after-300-ms "tap:60,750" sleep:2 \
  "$hold" wait:1.2 "tap:60,750" wait:0.6 "$hold_again" sleep:1.5 everylabel:again-after-600-ms "tap:60,750" sleep:2 \
  shot:held-again \
  "$to_the_end" sleep:2.5 \
  "$slide_after_holding" sleep:1.5 everylabel:slid shot:slid scrolled:slid \
  "tap:60,750" sleep:1.5 everylabel:slid-closed shot:slid-closed \
  "drag:0.3,0.3,0.1,100,500,290,500" sleep:1.5 alert:swiped everylabel:swiped shot:swiped "$cancel" sleep:1.5 \
  "drag:0.3,0.3,0.1,350,500,100,500" sleep:1.5 everylabel:panned scrolled:panned shot:panned away:2 >/dev/null
notes_saved untouched
duplicate="$(python3 -I -c '
import json, sys
frame = next(frame for label, _, frame in json.load(open(sys.argv[1])) if label == "Duplicate")
print(round(frame["x"] + frame["width"] / 2), round(frame["y"] + frame["height"] / 2), sep=",")' "$out/app-every-label-held.txt")"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 \
  "drag:1.2,0.5,0.3,$finger,$duplicate" sleep:2 everylabel:slid-onto-duplicate shot:slid-onto-duplicate away:2 >/dev/null
notes_saved duplicated
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 \
  "tap:39,803" sleep:1.5 "soft:bread" sleep:1.5 "hold:150,300,0.8" sleep:1.5 everylabel:hit shot:hit "tap:60,60" sleep:1.5 >/dev/null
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
appearance_before="$(xcrun simctl ui "$SCENARIO_UDID" appearance)"
trap 'xcrun simctl ui "$SCENARIO_UDID" appearance "$appearance_before"' EXIT
for appearance in light dark; do
  xcrun simctl ui "$SCENARIO_UDID" appearance "$appearance"
  launch_past_the_keyboards_tip
  steps "$open_notes" wait:2
  film "$out/$appearance-row" "$hold" wait:0.7 "tap:60,750"
  film "$out/$appearance-marked-row" "hold:150,710,0.8" wait:0.7 "tap:60,250"
  film "$out/$appearance-delete" "$hold" wait:0.7 "label:Delete" wait:1 "$cancel"
  film "$out/$appearance-duplicate" "$hold" wait:0.7 "label:Duplicate" wait:1
done
python3 -I - "$out" "$finger" <<'PY' | tee "$out/checks.txt"
import json, os, re, struct, subprocess, sys, tempfile
out, finger = sys.argv[1:]
FINGER_X, FINGER_Y = map(int, finger.split(","))
SCREEN_WIDTH, SCREEN_HEIGHT = 402, 874
BARE_PAPER, PIXELS_A_POINT = (300, 850), 3
DARKEST_BARE_PAPER = 240
UNDER_THE_CLOCK = 62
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
def picture(name):
    with tempfile.NamedTemporaryFile(suffix=".bmp") as copy:
        subprocess.run(["sips", "-s", "format", "bmp", os.path.join(out, f"app-{name}.png"), "--out", copy.name],
                       check=True, capture_output=True)
        data = open(copy.name, "rb").read()
    start, = struct.unpack_from("<I", data, 10)
    width, height = struct.unpack_from("<ii", data, 18)
    step = struct.unpack_from("<H", data, 28)[0] // 8
    stride = (width * step * 8 + 31) // 32 * 4
    lines = [data[start + line * stride:start + line * stride + width * step] for line in range(abs(height))]
    return (lines if height < 0 else lines[::-1]), step
def paper_brightness(name):
    lines, step = picture(name)
    x, y = (points * PIXELS_A_POINT for points in BARE_PAPER)
    return sum(lines[y][x * step:x * step + 3]) // 3
def lines_changed(name, other):
    (lines, _), (others, _) = picture(name), picture(other)
    return sum(line != before for line, before in zip(lines[UNDER_THE_CLOCK * PIXELS_A_POINT:], others[UNDER_THE_CLOCK * PIXELS_A_POINT:]))
def screen_is_dimmed(name):
    return paper_brightness(name) < DARKEST_BARE_PAPER
def list_offset(name):
    return float(re.search(r"note list=(-?[0-9.]+)", read(f"app-scrolled-{name}.txt")).group(1))
def notes(name):
    return read(f"notes-{name}.txt").strip()
def beside_the_row(found):
    return bool(found) and (
        (found[-1][2] < FINGER_Y or found[0][0] > FINGER_Y) and 0 <= found[0][0] and found[-1][2] <= SCREEN_HEIGHT
        and 0 <= found[0][1] and found[0][3] <= SCREEN_WIDTH)
offsets = {name: list_offset(name) for name in ("before", "closed", "scrolled", "at-the-end", "slid")}
checks = [
    ("a held row's menu holds its items in the app's order", labels("held") == NOTE_ITEMS, labels("held")),
    ("it opens beside the row, which the finger is on", beside_the_row(items("held")), items("held")),
    ("the list behind the lifted row recedes", screen_is_dimmed("held"), paper_brightness("held")),
    ("a tap outside closes it", labels("closed") == [], labels("closed")),
    ("and does nothing else", json.loads(read("app-closed.json")) == json.loads(read("app-before.json"))
     and offsets["closed"] == offsets["before"], offsets),
    ("a scroll that starts on a row opens no menu", labels("scrolled") == [], labels("scrolled")),
    ("and scrolls the list", offsets["closed"] - offsets["scrolled"] > 100, offsets),
    ("a tap on the lifted row closes its menu", labels("row-tapped") == [], labels("row-tapped")),
    ("and does nothing else", json.loads(read("app-row-tapped.json")) == json.loads(read("app-before.json")), ""),
    ("the list looks as it did before the row was lifted", lines_changed("row-tapped", "at-rest") == 0, lines_changed("row-tapped", "at-rest")),
    ("going to another app closes the menu", labels("been-away") == [], labels("been-away")),
    ("and leaves no lifted row behind", lines_changed("been-away", "at-rest") == 0, lines_changed("been-away", "at-rest")),
    ("a row whose Delete was cancelled is back in the list, with nothing left of the lift", labels("delete-cancelled") == [] and lines_changed("delete-cancelled", "at-rest") == 0, lines_changed("delete-cancelled", "at-rest")),
    *((f"a row held {after} after the last menu closed lifts too", labels(f"again-after-{after}") == NOTE_ITEMS, labels(f"again-after-{after}")) for after in ("50-ms", "300-ms", "600-ms")),
    ("and leaves the list as it was", lines_changed("held-again", "at-rest") == 0, lines_changed("held-again", "at-rest")),
    ("a finger slid onto an item and lifted there chooses it", labels("slid-onto-duplicate") == [] and notes("duplicated") == "21|0|0", notes("duplicated")),
    ("a held search hit has the items of a row", labels("hit") == NOTE_ITEMS, labels("hit")),
    ("the finger that opened a menu, slid away, leaves it open", labels("slid") == NOTE_ITEMS, labels("slid")),
    ("and scrolls nothing", offsets["slid"] == offsets["at-the-end"] == offsets["before"], offsets),
    ("and swipes no row, so nothing asks to delete", labels("slid-closed") == [] and not screen_is_dimmed("slid-closed"), paper_brightness("slid-closed")),
    ("a swipe that starts on a row opens no menu", set(labels("swiped")) <= {"Delete"}, labels("swiped")),
    ("and asks to delete", confirms("swiped") == "Delete", confirms("swiped")),
    ("a pan of the strip that starts on a row opens no menu", labels("panned") == [], labels("panned")),
    ("and goes to the notebook view, where no note list is", "note list=" not in read("app-scrolled-panned.txt"), read("app-scrolled-panned.txt")),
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
