#!/bin/bash
# The keys of a hardware keyboard in the settings pane's sheet, which opened with nothing holding the text input (#1167).
# In `through` Tab goes to Mode, Font, Weight and Font size and Shift+Tab back, Right chooses Light in Mode and Left
# chooses Semilight in Weight, and the app's focus ring shows around the control the focus is on and around no other. In
# `field` Tab goes on to the custom format's field, where a letter is typed, and out of it to Space below, where Right
# chooses 2. In `closing`, with the caret in a note, Escape closes the sheet and Return is pressed while it slides away,
# which changes no note. Only the app runs it, in the light appearance, on a library made by `generate-library` with
# `--text note.txt` given 20 times, in the simulator of an iPhone 17 Pro, whose places the taps are. Each move is a launch
# of its own. The last line says whether every check is as expected. For looking at: mode.png and weight-again.png in
# `through`, space-below.png in `field`, and closed.png in `closing`.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s67-tab-in-the-settings"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
before="$(xcrun simctl ui "$SCENARIO_UDID" appearance)"
trap 'xcrun simctl ui "$SCENARIO_UDID" appearance "$before"' EXIT
xcrun simctl ui "$SCENARIO_UDID" appearance light
run() {
  local moment="$1"
  shift
  bash "$here/drive.sh" "$out/$moment" app sleep:1 ${in_the_note:-} timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5 tap:315,803 sleep:2 "$@" \
    away:1 tap:366,573 sleep:1.5 >/dev/null
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "SELECT setting, value FROM synced_settings
    UNION SELECT setting, value FROM device_settings" > "$out/$moment/settings.txt"
}
read_as() {
  echo "sleep:0.5 everylabel:$1 shot:$1"
}
next="chord:tab sleep:0.3"
back="chord:shift+tab sleep:0.3"
hear_modifiers_again
run through $(read_as opened) $next $(read_as mode) chord:right sleep:0.3 $next $(read_as font) $next $(read_as weight) \
  $next $(read_as font-size) $back $(read_as weight-again) chord:left sleep:0.3 $back $back $(read_as mode-again)
in_the_note="tap:200,300 sleep:1.5"
run closing chord:tab $(read_as open) chord:escape wait:0.06 chord:return wait:0.06 chord:return sleep:1 $(read_as closed)
sqlite3 "$data/Documents/scenario.sqlite" "VACUUM INTO '$out/closing/saved.sqlite'"
in_the_note=""
show_note_dates_in_a_copy_at "$out/custom-format.sqlite"
sqlite3 "$SCENARIO_LIBRARY" "INSERT INTO synced_settings (notebook_row, setting, platform, value, changed)
  VALUES (NULL, 'note_date_format', '', 'd.M.yy', 1)"
on="chord:tab wait:0.2"
run field $on $on $on $on $on $on $on $on $on $on $on $on $on $on $on hw:d $(read_as field) $on $on $on $(read_as space-below) \
  chord:right sleep:0.5
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sqlite3, subprocess, sys

out = sys.argv[1]
WIDTH, HEIGHT = 402, 874
CONTROLS = ("Mode", "Font", "Weight")


def places(moment, name):
    with open(os.path.join(out, moment, f"app-every-label-{name}.txt")) as file:
        return {label: frame for label, _, frame in json.load(file) if label}


def grey(moment, name):
    return subprocess.run(["ffmpeg", "-v", "error", "-i", os.path.join(out, moment, f"app-{name}.png"), "-vf",
                           f"scale={WIDTH}:{HEIGHT}:flags=area,format=gray", "-f", "rawvideo", "-"],
                          capture_output=True, check=True).stdout


def ringed(moment, name, control):
    """The least part of the middle of the control's top and foot that has a darker line right outside it, None
    where the control is not on the screen."""
    picture, frame = grey(moment, name), places(moment, name).get(control)
    if frame is None:
        return None
    top, foot = round(frame["y"]), round(frame["y"] + frame["height"])
    middle = range(round(frame["x"] + frame["width"] * 0.25), round(frame["x"] + frame["width"] * 0.75))
    parts = []
    for paper, line in ((top - 6, range(top - 3, top)), (foot + 5, range(foot, foot + 3))):
        parts.append(sum(any(picture[paper * WIDTH + x] - picture[y * WIDTH + x] > 40 for y in line) for x in middle) / len(middle))
    return round(min(parts), 2)


def blocks(library):
    with sqlite3.connect(f"file:{library}?mode=ro", uri=True) as opened:
        return opened.execute("SELECT note_row, order_key, text FROM blocks ORDER BY note_row, order_key").fetchall()


def settings(moment):
    with open(os.path.join(out, moment, "settings.txt")) as file:
        return dict(line.split("|") for line in file.read().splitlines())


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


for name, focused in (("opened", None), ("mode", "Mode"), ("font", "Font"), ("weight", "Weight"), ("font-size", None),
                      ("weight-again", "Weight"), ("mode-again", "Mode")):
    rings = {control: ringed("through", name, control) for control in CONTROLS}
    check(f"in {name} the ring is around {focused or 'none of the three'}",
          all(part is not None and (part > 0.9 if control == focused else part < 0.1) for control, part in rings.items()), rings)
check("Right chose Light in Mode", settings("through").get("appearance_mode") == "light", settings("through"))
check("Left chose Semilight in Weight", settings("through").get("font_weight") == "350", settings("through"))
check("Font is as it was", "font" not in settings("through"), settings("through"))
check("a letter typed in the field is saved", settings("field").get("note_date_format") == "d.M.yyd", settings("field"))
space_below = ringed("field", "space-below", "Space below")
check("Tab goes on to Space below", space_below is not None and space_below > 0.9, space_below)
check("where Right chooses 2", settings("field").get("note_date_space_below") == "2", settings("field"))
shown = {name: [control for control in CONTROLS if control in places("closing", name)] for name in ("open", "closed")}
check("Escape closed the sheet, which was open", shown == {"open": list(CONTROLS), "closed": []}, shown)
given, saved = blocks(os.environ["SCENARIO_LIBRARY"]), blocks(os.path.join(out, "closing", "saved.sqlite"))
check("Return while the sheet slides away changes no note", saved == given, f"{len(given)} blocks before, {len(saved)} after")
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
