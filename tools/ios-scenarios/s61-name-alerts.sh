#!/bin/bash
# New and Rename Notebook ask for the name in an alert of iOS's own with a field (#1107). It opens with the keyboard up;
# Rename's field holds the present name, all of it selected. Create and Rename cannot be pressed while the name is empty
# or taken, a taken name says so in the alert as it is typed, and the keyboard's Done then closes nothing. A name put in
# with no key, as dictation does, one pasted and one composed on the Japanese keyboard each arrive whole. Another app in
# front for 2 seconds leaves the alert and its text. Only the app runs it, on a library made by `generate-library --text note.txt`, to a copy of which it
# adds a notebook, "Work", in the simulator of an iPhone 17 Pro, where the notebook switcher lies under its tap. The last
# line says whether every check is as expected; the pictures are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s61-name-alerts"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
with_work="$out/with-work.sqlite"
cp "$SCENARIO_LIBRARY" "$with_work"
sqlite3 "$with_work" "INSERT INTO notebooks (id, name, created) SELECT randomblob(16), 'Work', created FROM notebooks LIMIT 1"
export SCENARIO_LIBRARY="$with_work"
notebooks_saved() {
  local data
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "SELECT name FROM notebooks ORDER BY name" > "$out/notebooks-$1.txt"
}
open_notes="drag:0.05,0.4,0.2,10,450,330,450"
switcher="tap:200,803"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "$switcher" sleep:1.5 "label:New Notebook" sleep:2 \
  alert:new keyson:new shot:new "soft:work" sleep:1 alert:taken shot:taken "label:done" sleep:1 alert:taken-done \
  "soft:s" sleep:1 alert:free away:2 alert:back "soft:⌫⌫⌫⌫⌫" sleep:1 alert:emptied \
  "alertreplace:Garden and house" alert:dictated "button:Create" sleep:2 alert:created away:2 >/dev/null
notebooks_saved created
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "$switcher" sleep:1.5 "label:Rename Notebook" sleep:2 \
  alert:rename shot:rename "soft:home" sleep:1 alert:renaming "label:done" sleep:2 alert:renamed away:2 >/dev/null
notebooks_saved renamed
SCENARIO_KEYBOARDS="ja_JP-Romaji@sw=QWERTY-Japanese;hw=Automatic" bash "$here/drive.sh" "$out" app sleep:1 \
  "$open_notes" sleep:2 "$switcher" sleep:1.5 "label:New Notebook" sleep:2 "soft:nihongo" sleep:1 alert:composing shot:composing \
  "label:日本語" sleep:1 alert:composed "button:Create" sleep:2 away:2 >/dev/null
notebooks_saved composed
printf 'Pasted name' | xcrun simctl pbcopy "$SCENARIO_UDID"
bash "$here/drive.sh" "$out" app sleep:1 "$open_notes" sleep:2 "$switcher" sleep:1.5 "label:New Notebook" sleep:2 \
  tap:200,300 sleep:1.5 shot:edit-menu label:Paste sleep:1.5 maybe:"Allow Paste" sleep:1 alert:pasted chord:return sleep:2 \
  alert:returned maybe:Cancel sleep:1 away:2 >/dev/null
notebooks_saved pasted
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
NOTEBOOK = "Notebook of a text file"
def read(name):
    return open(os.path.join(out, name)).read().strip()
def alert(name):
    return json.loads(read(f"app-alert-{name}.json"))
def field(name):
    return (alert(name) or {}).get("field") or {}
def text(name):
    return field(name).get("text")
def buttons(name):
    return [(button["label"], button["look"], button["enabled"]) for button in alert(name)["buttons"]]
def asks(confirm, enabled):
    return [("Cancel", "cancel", True), (confirm, "default", enabled)]
def saved(name):
    return read(f"notebooks-{name}.txt").split("\n")
new, rename = alert("new"), alert("rename")
checks = [
    ("New asks for a name in an alert whose empty field has the keyboard", new["title"] == "New Notebook" and text("new") == "" and field("new")["has_keyboard"] and len(json.loads(read("app-keys-new.txt"))) > 20, new),
    ("with Create disabled and no problem said yet", buttons("new") == asks("Create", False) and "needs" not in (new["message"] or ""), new["message"]),
    ("a taken name says so as it is typed", text("taken").lower() == "work" and alert("taken")["message"] == "There is already a notebook named “Work”." and buttons("taken") == asks("Create", False), alert("taken")),
    ("and Done on the keyboard closes nothing", alert("taken-done") is not None and saved("created").count("Work") == 1, alert("taken-done")),
    ("and leaves the taken name selected, for a free one typed over it", field("taken-done")["selection"] == [0, 4] and text("free").lower() == "s" and alert("free")["message"] == new["message"] and buttons("free") == asks("Create", True), (field("taken-done"), alert("free"))),
    ("another app leaves the alert with its text", text("back") == text("free") and buttons("back") == buttons("free"), alert("back")),
    ("an emptied name says so", alert("emptied")["message"] == "A notebook needs a name." and buttons("emptied") == asks("Create", False), alert("emptied")),
    ("a name put in with no key arrives whole", text("dictated") == "Garden and house" and buttons("dictated") == asks("Create", True), alert("dictated")),
    ("and Create makes its notebook", alert("created") is None and saved("created") == ["Garden and house", NOTEBOOK, "Work"], saved("created")),
    ("Rename opens with the present name selected", rename["title"] == "Rename Notebook" and text("rename") == NOTEBOOK and field("rename")["selection"] == [0, len(NOTEBOOK)] and field("rename")["has_keyboard"], rename),
    ("typing replaces it", text("renaming").lower() == "home" and buttons("renaming") == asks("Rename", True), alert("renaming")),
    ("and Done renames", alert("renamed") is None and sorted(name.lower() for name in saved("renamed")) == ["home", "work"], saved("renamed")),
    ("a name being composed is held whole", field("composing")["marked"] is not None and buttons("composing") == asks("Create", True), alert("composing")),
    ("and makes its notebook", text("composed") == "日本語" and "日本語" in saved("composed"), saved("composed")),
    ("a pasted name arrives whole", text("pasted") == "Pasted name" and buttons("pasted") == asks("Create", True), alert("pasted")),
    ("and Return on a hardware keyboard creates it", alert("returned") is None and "Pasted name" in saved("pasted"), saved("pasted")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
