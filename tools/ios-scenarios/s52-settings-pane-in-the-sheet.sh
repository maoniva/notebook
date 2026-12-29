#!/bin/bash
# The settings pane opens in the platform's sheet over the person's own notebook (#973), about as tall as the keyboard
# and with the keyboard down. In `changed` drags up bring the notebook's last line above it, a drag down on the
# notebook behind scrolls it and leaves the sheet, also once the finger is over it, a tap and a double tap there do
# nothing, a drag of the line height lays the notebook out anew at the place it stands at, and the tick closes the
# sheet. In `dragged` taps on the notebook leave its caret, and a drag down from the sheet's top closes it. In `typed`
# the date format's menu opens from the sheet, "Custom" shows its field, a tap raises the keyboard, a tap on the
# notebook meanwhile closes nothing, and the format typed is saved. With the keyboard up two drags down scroll the
# settings to their top, the third puts the keyboard away, and only others close the sheet. In `kept` and `reset`
# Reset Appearance asks first, and changes nothing until it is told to. Only the app runs it, on a library made by
# `generate-library` with `--text note.txt` given 20 times, in the simulator of an iPhone 17 Pro, where the settings
# lie under the taps. Each move is a launch of its own. The place is held when the text above the notebook view's top
# is the same part of the whole as before. The last line says whether every check is as expected. For looking at: the
# pictures of each move, such as end.png, with the last line right above the sheet, and slid.png beside behind.png
# with the same line at the top.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s52-settings-pane-in-the-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
library="$out/note-dates-shown.sqlite"
cp "$SCENARIO_LIBRARY" "$library"
sqlite3 "$library" "INSERT INTO synced_settings (notebook_row, setting, platform, value, changed)
  VALUES (NULL, 'note_date_shown', '', 'written', 1)"
export SCENARIO_LIBRARY="$library" SCENARIO_KEYBOARD_DOWN=1
run() {
  local moment="$1"
  shift
  bash "$here/drive.sh" "$out/$moment" app sleep:1 dump:before scrolled:before \
    timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5 tap:315,803 sleep:2 "$@" away:1 >/dev/null
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "SELECT setting, value FROM synced_settings" > "$out/$moment/settings.txt"
}
read_as() {
  echo "everylabel:$1 keyson:$1 shot:$1"
}
tick="tap:366,573"
end="drag:0.05,0.4,0.2,90,830,90,570 sleep:1.5"
to_the_end="$end $end $end"
back_to_the_format="timeddrag:0.1,0.4,0.6,200,640,200,700 sleep:1.5"
custom="$back_to_the_format tap:270,633 sleep:1.5 everylabel:menu shot:menu label:Custom sleep:2 tap:250,680 sleep:2 soft:d sleep:1"
drag_while_typing="timeddrag:0.1,0.3,0,300,430,300,700 sleep:1.5"
drag_from_the_top="timeddrag:0.1,0.3,0,200,600,200,860 sleep:1.5"
drag_up="timeddrag:0.1,0.3,0,200,430,200,130 sleep:1.5"
run changed $(read_as open) $drag_up $drag_up scrolled:end shot:end timeddrag:0.1,0.5,0.5,200,430,200,700 sleep:1.5 scrolled:behind shot:behind scrolled:rested \
  tap:200,300 sleep:1 dtap:200,300 sleep:1 scrolled:tapped $(read_as tapped) \
  drag:0.05,0.4,0.2,100,845,200,845 sleep:1.5 scrolled:slid shot:slid away:1 \
  "$tick" sleep:1.5 $(read_as closed)
run dragged tap:200,300 sleep:1 dtap:200,300 sleep:1 $drag_from_the_top $(read_as closed) dump:closed
run typed $to_the_end $custom $(read_as typing) away:1 tap:200,150 sleep:1.5 $(read_as tapped) \
  $drag_while_typing $drag_while_typing $drag_while_typing $(read_as put-away) \
  $drag_from_the_top $drag_from_the_top $drag_from_the_top $drag_from_the_top $(read_as closed)
run kept $to_the_end tap:90,810 sleep:1.5 shot:asked tap:224,731 sleep:1.5 shot:kept away:1 "$tick" sleep:1.5
run reset $to_the_end tap:90,810 sleep:1.5 tap:304,731 sleep:1.5 shot:reset away:1 "$tick" sleep:1.5
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys

out = sys.argv[1]
SCREEN_HEIGHT = 874


def read(moment, name):
    return open(os.path.join(out, moment, name)).read()


def sheet(moment, name):
    shown = json.loads(read(moment, f"app-every-label-{name}.txt"))
    return [frame for label, kind, frame in shown if label is None and kind == "TextArea" and frame["x"] == 8]


def keys(moment, name):
    return len(json.loads(read(moment, f"app-keys-{name}.txt")))


def scrolled(name):
    offset, height = read("changed", f"app-scrolled-{name}.txt").split(",")[:2]
    return float(offset), float(height)


def settings(moment):
    return dict(line.split("|") for line in read(moment, "settings.txt").splitlines())


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


opened = sheet("changed", "open")
check("the settings open in a sheet about as tall as the keyboard", len(opened) == 1 and 290 <= SCREEN_HEIGHT - opened[0]["y"] <= 345, opened)
check("the keyboard is down", keys("changed", "open") == 0, keys("changed", "open"))
before, end, behind, rested, tapped, slid = (scrolled(name) for name in ("before", "end", "behind", "rested", "tapped", "slid"))
check("the end of the notebook scrolls up above the sheet", 80 < end[0] - before[0] < 400, (before, end))
check("a drag on the notebook behind scrolls it", end[0] - behind[0] > 200, (end, behind))
check("it has come to rest", rested == behind, (behind, rested))
check("a tap and a double tap there scroll nothing", tapped == rested, (rested, tapped))
check("close nothing", len(sheet("changed", "tapped")) == 1, sheet("changed", "tapped"))
check("and raise no keyboard", keys("changed", "tapped") == 0, keys("changed", "tapped"))
check("a drag of the line height lays the notebook out anew", slid[1] > behind[1] * 1.1, (behind, slid))
parts = behind[0] / behind[1], slid[0] / slid[1]
check("at the place it stands at", abs(parts[0] - parts[1]) < 0.002, parts)
check("and is saved", "line_height" in settings("changed"), settings("changed"))
check("the tick closes the sheet", sheet("changed", "closed") == [], sheet("changed", "closed"))
states = [json.loads(read("dragged", f"app-{name}.json")) for name in ("before", "closed")]
check("after taps on the notebook its text and its selection are as they were", states[0] == states[1], states[1]["selection"])
for moment in ("changed", "dragged"):
    check(f"and no keyboard in {moment}", keys(moment, "closed") == 0, keys(moment, "closed"))
check("a drag down from the sheet's top closes it", sheet("dragged", "closed") == [], sheet("dragged", "closed"))
menu = [(label, frame) for label, kind, frame in json.loads(read("typed", "app-every-label-menu.txt")) if kind == "Button" and label and label != "Dismiss context menu"]
check("the date format's menu lies whole on the screen, Custom its last", len(menu) == 8 and menu[-1][0] == "Custom" and all(0 <= frame["y"] and frame["y"] + frame["height"] <= SCREEN_HEIGHT for _, frame in menu), [label for label, _ in menu])
check("a tap on the custom format raises the keyboard", keys("typed", "typing") > 20, keys("typed", "typing"))
check("what is typed there is saved", settings("typed").get("note_date_format") == "MMMM d, yyyyd", settings("typed"))
check("a tap on the notebook meanwhile closes nothing", len(sheet("typed", "tapped")) == 1 and keys("typed", "tapped") > 20, (sheet("typed", "tapped"), keys("typed", "tapped")))
check("the third drag down puts the keyboard away", keys("typed", "put-away") == 0, keys("typed", "put-away"))
check("and leaves the sheet", len(sheet("typed", "put-away")) == 1, sheet("typed", "put-away"))
check("another closes it", sheet("typed", "closed") == [], sheet("typed", "closed"))
check("Cancel of Reset Appearance's question keeps the settings", settings("kept") == {"note_date_shown": "written"}, settings("kept"))
check("Reset takes them back", settings("reset") == {"note_date_shown": ""}, settings("reset"))
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
