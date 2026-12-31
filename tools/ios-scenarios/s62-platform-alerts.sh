#!/bin/bash
# The app's questions are iOS's own alerts (#1107). Deleting a note by its swipe asks in one, whose words are the kit's,
# whose Cancel looks as Cancel does and whose Delete is red; Cancel keeps the note and Delete deletes it, and the
# keyboard stays down; over a search the search field has its keyboard and text back after it. A press outside the alert
# does nothing, and another app in front for 2 seconds leaves it as it was. In Recently Deleted, Delete Permanently…
# and Delete All… ask so too, and the switcher's Delete Notebook. Reset Appearance asks over the settings
# pane's sheet, which stays open behind the alert, and with the app set to dark while iOS is in light the alert is dark.
# Another app in front while the app's clock moves on by 301 seconds closes both the alert over the sheet and the
# sheet, and the app opens at a new note that takes typing; so it does with the date format's menu open over the sheet
# in place of the alert. Return on a hardware keyboard cancels.
# Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, to a copy of which
# it adds a notebook, "Work", in the simulator of an iPhone 17 Pro, where rows and buttons lie under its touches. The last
# line says whether every check is as expected; the pictures are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s62-platform-alerts"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
with_work="$out/with-work.sqlite"
cp "$SCENARIO_LIBRARY" "$with_work"
sqlite3 "$with_work" "INSERT INTO notebooks (id, name, created) SELECT randomblob(16), 'Work', created FROM notebooks LIMIT 1"
export SCENARIO_LIBRARY="$with_work"
saved() {
  local data
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "$1"
}
notes_saved() {
  saved "SELECT count(*) FILTER (WHERE deleted IS NULL), count(*) FILTER (WHERE deleted IS NOT NULL) FROM notes" > "$out/notes-$1.txt"
}
open_notes="drag:0.05,0.4,0.2,10,450,330,450"
filter="tap:368,96"
swipe_a_row="drag:0.3,0.3,0.1,100,500,290,500"
hold_deleted="hold:150,148,0.8"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 dump:before \
  "$swipe_a_row" sleep:1.5 alert:delete shot:delete keyson:delete "tap:200,120" sleep:1 alert:tapped-outside \
  away:2 alert:back "button:Cancel" sleep:1.5 alert:cancelled dump:cancelled keyson:cancelled away:2 >/dev/null
notes_saved cancelled
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "$swipe_a_row" sleep:1.5 "button:Delete" sleep:2 \
  alert:deleted keyson:deleted shot:deleted "$filter" sleep:1.5 "label:Recently Deleted" sleep:1.5 \
  "$hold_deleted" sleep:1.5 "label:Delete Permanently…" sleep:1.5 alert:permanently shot:permanently "button:Cancel" sleep:1.5 \
  "$filter" sleep:1.5 "label:Delete All…" sleep:1.5 alert:all shot:all "button:Cancel" sleep:1.5 \
  away:2 >/dev/null
notes_saved deleted
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "tap:39,803" sleep:1.5 "soft:e" sleep:1.5 dump:searching keyson:searching \
  "drag:0.3,0.3,0.1,100,250,290,250" sleep:1.5 alert:searching shot:searching "button:Cancel" sleep:2 dump:searched keyson:searched away:2 >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "tap:200,803" sleep:1.5 "label:Delete Notebook" sleep:1.5 \
  alert:notebook shot:notebook "button:Delete" sleep:2 alert:notebook-deleted away:2 >/dev/null
saved "SELECT name FROM notebooks" > "$out/notebooks.txt"
settings_pane="timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5 tap:315,803 sleep:2"
tick="tap:366,573"
end="$swipe_up_the_settings sleep:1.5"
ask_for_a_reset="$end $end $end tap:90,810 sleep:1.5"
bash "$here/drive.sh" "$out" app sleep:1 $settings_pane "tap:335,660" sleep:1 $ask_for_a_reset alert:reset shot:reset \
  "button:Cancel" sleep:1.5 alert:kept everylabel:kept shot:kept "$tick" sleep:1.5 away:1 >/dev/null
saved "SELECT value FROM device_settings WHERE setting = 'appearance_mode'" > "$out/settings-kept.txt"
bash "$here/drive.sh" "$out" app sleep:1 $settings_pane "tap:335,660" sleep:1 $ask_for_a_reset \
  "button:Reset" sleep:1.5 alert:reset-taken everylabel:reset-taken shot:reset-taken "$tick" sleep:1.5 away:1 >/dev/null
saved "SELECT value FROM device_settings WHERE setting = 'appearance_mode'" > "$out/settings-reset.txt"
bash "$here/drive.sh" "$out" app sleep:1 $settings_pane $ask_for_a_reset alert:left awayfor:301 sleep:1 \
  alert:away everylabel:away shot:away "soft:jam" sleep:1 dump:away >/dev/null
(
  show_note_dates_in_a_copy_at "$out/note-dates-shown.sqlite"
  bash "$here/drive.sh" "$out" app sleep:1 $settings_pane $end $end $end "tap:$date_format_button" sleep:1.5 \
    everylabel:menu-left shot:menu-left awayfor:301 sleep:1 everylabel:menu-away shot:menu-away "soft:jam" sleep:1 dump:menu-away >/dev/null
)
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "$swipe_a_row" sleep:1.5 \
  chord:return sleep:1.5 alert:returned shot:returned maybe:Cancel sleep:1 away:2 >/dev/null
notes_saved returned
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def read(name):
    return open(os.path.join(out, name)).read().strip()
def alert(name):
    return json.loads(read(f"app-alert-{name}.json"))
def words(name):
    shown = alert(name) or {}
    return shown.get("title"), shown.get("message")
def buttons(name):
    return [(button["label"], button["look"], button["enabled"]) for button in (alert(name) or {"buttons": []})["buttons"]]
def keys(name):
    return len(json.loads(read(f"app-keys-{name}.txt")))
def sheet_shows(name):
    return any(label is None and kind == "TextArea" and frame["x"] == 8 for label, kind, frame in json.loads(read(f"app-every-label-{name}.txt")))
def format_menu_shows(name):
    return any(label == "Custom" and kind == "Button" for label, kind, frame in json.loads(read(f"app-every-label-{name}.txt")))
def asks(confirm):
    return [("Cancel", "cancel", True), (confirm, "destructive", True)]
delete_title, delete_message = words("delete")
typed = json.loads(read("app-away.json"))["text"]
typed_after_menu = json.loads(read("app-menu-away.json"))["text"]
checks = [
    ("a swipe asks to delete in an alert, in today's words", delete_title.startswith("Delete “") and delete_title.endswith("”?") and delete_message == "You can restore it from Recently Deleted.", words("delete")),
    ("with Cancel and a red Delete", buttons("delete") == asks("Delete"), buttons("delete")),
    ("with the keyboard down", keys("delete") < 20, keys("delete")),
    ("a press outside does nothing", alert("tapped-outside") == alert("delete"), alert("tapped-outside")),
    ("it is still there after another app", alert("back") == alert("delete"), alert("back")),
    ("Cancel closes it and keeps the note", alert("cancelled") is None and read("notes-cancelled.txt") == "20|0", read("notes-cancelled.txt")),
    ("with the caret and the keyboard as they were", json.loads(read("app-cancelled.json")) == json.loads(read("app-before.json")) and keys("cancelled") == 0, keys("cancelled")),
    ("Delete closes it and deletes the note, with the keyboard down", alert("deleted") is None and read("notes-deleted.txt") == "19|1" and keys("deleted") == 0, read("notes-deleted.txt")),
    ("Cancel over a search gives the search field its keyboard, text and caret back", alert("searching") is not None and json.loads(read("app-searched.json")) == json.loads(read("app-searching.json")) and keys("searched") == keys("searching") > 20, (keys("searched"), read("app-searched.json"))),
    ("Delete Permanently… asks in an alert", words("permanently")[0].startswith("Permanently Delete “") and words("permanently")[1] == "This cannot be undone." and buttons("permanently") == asks("Delete Permanently"), alert("permanently")),
    ("Delete All… asks in an alert", words("all") == ("Permanently Delete All?", "This cannot be undone.") and buttons("all") == asks("Delete All"), alert("all")),
    ("Delete Notebook asks in an alert", buttons("notebook") == asks("Delete"), alert("notebook")),
    ("and deletes it", alert("notebook-deleted") is None and read("notebooks.txt") == "Work", read("notebooks.txt")),
    ("Reset Appearance asks over the sheet", words("reset") == ("Reset Appearance?", "Every setting here goes back to its default.") and buttons("reset") == asks("Reset") and alert("reset")["controllers_under"] == 2, alert("reset")),
    ("dark as the app is, while iOS is light", alert("reset")["dark"] and not alert("delete")["dark"], alert("reset")["dark"]),
    ("Cancel leaves the sheet open and the settings", alert("kept") is None and sheet_shows("kept") and read("settings-kept.txt").lower() == "dark", read("settings-kept.txt")),
    ("Reset leaves the sheet open and takes the settings back", alert("reset-taken") is None and sheet_shows("reset-taken") and read("settings-reset.txt") == "", read("settings-reset.txt")),
    ("Return on a hardware keyboard cancels and deletes nothing", alert("returned") is None and read("notes-returned.txt") == "20|0", (alert("returned"), read("notes-returned.txt"))),
    ("five minutes away close the alert and the sheet under it", alert("left") is not None and alert("away") is None and not sheet_shows("away"), alert("away")),
    ("and a new note takes typing", typed.lower().endswith("jam"), typed[-20:]),
    ("five minutes away close an open menu and the sheet under it", format_menu_shows("menu-left") and not format_menu_shows("menu-away") and not sheet_shows("menu-away"), (format_menu_shows("menu-left"), format_menu_shows("menu-away"), sheet_shows("menu-away"))),
    ("and a new note takes typing after it", typed_after_menu.lower().endswith("jam"), typed_after_menu[-20:]),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
