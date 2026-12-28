#!/bin/bash
# The capitals switch on the iPhone, with iOS's own Auto-Capitalization switch on and then off (#959). Untouched, the
# info sidebar's Auto-Caps button shows what iOS's switch says and leaves capitals to iOS, also once that switch was
# changed while the app was away (#1036); turned off, the keyboard gives none; turned on by a press, the start of a
# sentence gets one whatever iOS's switch says. With iOS's switch off the capital is the app's, an undo step of its
# own, and a word undone to lower case, or typed again in lower case, stays so. Each of the six runs is a launch on a
# new copy of the library, so the button starts untouched. iOS's switch is pressed in the Settings app and put back at
# the end. Only the app runs it, on a library made by `generate-library --text short-note.txt`. readings.txt holds what
# the app read of iOS's switch at each launch, and preferences.txt what the switch changed in the simulator's own
# preferences. An app on a real iPhone may read less than one in the simulator. The button is pressed where it lies on
# an iPhone 17 Pro, since the app's own controls have no accessibility labels there. The pictures show the button and
# its label, and whether it is filled is read from them, against the Appearance button beside it, never filled. The
# last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s39-auto-caps"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_NOTE="$here/short-note.txt"
end="$(python3 -I -c 'import sys; print(len(open(sys.argv[1], encoding="utf-8").read().rstrip("\n")))' "$SCENARIO_NOTE")"
preferences_folder="$HOME/Library/Developer/CoreSimulator/Devices/$SCENARIO_UDID/data/Library/Preferences"
preferences() {
  for file in "$preferences_folder"/*eyboard*.plist "$preferences_folder"/com.apple.Preferences.plist "$preferences_folder"/.GlobalPreferences.plist; do
    [ -e "$file" ] || continue
    echo "# $(basename "$file")"
    plutil -p "$file"
  done
}
in_settings() {
  local found
  for _ in 1 2 3 4 5; do
    found="$(idb ui describe-all --udid "$SCENARIO_UDID" --json | python3 -I -c '
import json, sys
for element in json.load(sys.stdin):
    frame = element["frame"]
    if (element.get("AXLabel") or "") == sys.argv[1] and 100 < frame["y"] < 760:
        x, y = frame["x"] + frame["width"] - 32, frame["y"] + frame["height"] / 2
        value = element.get("AXValue")
        print(f"{x:.0f},{y:.0f},{value}")
        break' "$1")"
    [ -z "$found" ] || break
    bash "$here/hid.sh" drag:0.1,0.5,0.3,200,700,200,400
    sleep 1
  done
  [ -n "$found" ] || { echo "the Settings app shows no $1" >&2; return 1; }
  echo "$found"
}
set_ios_switch() {
  local wanted="$1" row value
  xcrun simctl terminate "$SCENARIO_UDID" com.apple.Preferences 2>/dev/null || true
  xcrun simctl launch "$SCENARIO_UDID" com.apple.Preferences >/dev/null
  sleep 3
  for page in General Keyboard; do
    row="$(in_settings "$page")"
    bash "$here/hid.sh" "tap:$(echo "$row" | cut -d, -f1,2)"
    sleep 2
  done
  row="$(in_settings "Auto-Capitalization")"
  if [ "$(echo "$row" | cut -d, -f3)" != "$wanted" ]; then
    bash "$here/hid.sh" "tap:$(echo "$row" | cut -d, -f1,2)"
    sleep 2
    row="$(in_settings "Auto-Capitalization")"
  fi
  value="$(echo "$row" | cut -d, -f3)"
  [ "$value" = "$wanted" ] || { echo "iOS's switch reads $value, not $wanted" >&2; return 1; }
  xcrun simctl terminate "$SCENARIO_UDID" com.apple.Preferences 2>/dev/null || true
}
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128"
auto_caps_button="tap:257,803"
to_notebook="timeddrag:0.02,0.15,0,72,128,372,128"
typed=("placeat:$end:tap" sleep:1.5 "select:$end" "soft: one two. three " sleep:1.5 dump:typed)
taken_back=(undo sleep:1 dump:undone "soft:end. four " sleep:1.5 dump:next \
  "soft:⌫⌫⌫⌫⌫four " sleep:1.5 dump:typed-again)
run() {
  local moment="$1" presses="$2"
  shift 2
  local steps=(sleep:1)
  steps+=("$to_info_sidebar" sleep:1.5 shot:before-press)
  for _ in $(seq 1 "$presses"); do steps+=("$auto_caps_button" sleep:0.5); done
  steps+=(shot:pressed "$to_notebook" sleep:1.5)
  bash "$here/drive.sh" "$out/$moment" app "${steps[@]}" "$@" >/dev/null
  local reading
  reading="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)/Documents/capitals-switch.txt"
  [ -s "$reading" ] || { echo "the app wrote down nothing of iOS's switch at $moment" >&2; exit 1; }
  echo "$moment: $(tr '\n' ';' <"$reading")" >>"$out/readings.txt"
}
trap 'set_ios_switch 1' EXIT
set_ios_switch 1
preferences >"$out/preferences-on.txt"
run on-untouched 0 "${typed[@]}"
run on-off 1 "${typed[@]}"
run on-chosen 2 "${typed[@]}"
set_ios_switch 0
preferences >"$out/preferences-off.txt"
diff "$out/preferences-on.txt" "$out/preferences-off.txt" >"$out/preferences.txt" || true
run off-untouched 0 "${typed[@]}"
run off-off 2 "${typed[@]}"
run off-chosen 1 "${typed[@]}" "${taken_back[@]}"
mkdir -p "$out/changed-while-away"
bash "$here/scenario.sh" launch app
bash "$here/hid.sh" "$to_info_sidebar"
sleep 1.5
bash "$here/scenario.sh" shot "$out/changed-while-away/app-before.png"
set_ios_switch 1
xcrun simctl launch "$SCENARIO_UDID" "$SCENARIO_BUNDLE" >/dev/null
sleep 1.5
bash "$here/scenario.sh" shot "$out/changed-while-away/app-after.png"
for picture in "$out"/*/app-{before-press,pressed,before,after}.png; do
  [ ! -e "$picture" ] || sips -s format bmp "$picture" --out "${picture%.png}.bmp" >/dev/null
done
cat "$out/readings.txt"
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, struct, sys
out = sys.argv[1]
def last_line(moment, name):
    return json.load(open(os.path.join(out, moment, f"app-{name}.json")))["text"].rstrip("\n").split("\n")[-1]
start = "And a third, which ends the note."
checks = [
    ("iOS on, untouched: the keyboard gives capitals", "on-untouched", "typed", " One two. Three "),
    ("iOS on, turned off: none", "on-off", "typed", " one two. three "),
    ("iOS on, turned on: capitals", "on-chosen", "typed", " One two. Three "),
    ("iOS off, untouched: none", "off-untouched", "typed", " one two. three "),
    ("iOS off, turned off: none", "off-off", "typed", " one two. three "),
    ("iOS off, turned on: the app gives capitals", "off-chosen", "typed", " One two. Three "),
    ("one Undo takes back the capital alone", "off-chosen", "undone", " One two. three "),
    ("the word undone stays, and the next sentence gets its capital", "off-chosen", "next", " One two. three end. Four "),
    ("a word typed again in lower case stays", "off-chosen", "typed-again", " One two. three end. four "),
]
SCREEN_WIDTH_IN_POINTS = 402
SAME_FILL_WITHIN = 8
BUTTON_FILL_SPOTS = {"Auto-Caps": (257, 787), "Appearance": (315, 787)}
def fill(moment, name, button):
    picture = open(os.path.join(out, moment, f"app-{name}.bmp"), "rb").read()
    pixels_at, _, width, height, _, bits = struct.unpack_from("<IIiiHH", picture, 10)
    scale = width / SCREEN_WIDTH_IN_POINTS
    x, y = (round(value * scale) for value in BUTTON_FILL_SPOTS[button])
    row = y if height < 0 else height - 1 - y
    at = pixels_at + row * ((width * bits // 8 + 3) // 4 * 4) + x * bits // 8
    return picture[at:at + 3]
def shows_on(moment, name):
    return max(abs(a - b) for a, b in zip(fill(moment, name, "Auto-Caps"), fill(moment, name, "Appearance"))) > SAME_FILL_WITHIN
shown = [
    ("iOS on, untouched", "on-untouched", "before-press", True),
    ("iOS on, pressed once", "on-off", "pressed", False),
    ("iOS on, pressed twice", "on-chosen", "pressed", True),
    ("iOS off, untouched", "off-untouched", "before-press", False),
    ("iOS off, pressed twice", "off-off", "pressed", False),
    ("iOS off, pressed once", "off-chosen", "pressed", True),
    ("iOS off, before the app was left", "changed-while-away", "before", False),
    ("iOS turned on meanwhile", "changed-while-away", "after", True),
]
ok = True
for what, moment, name, expected in shown:
    found = shows_on(moment, name)
    ok &= found == expected
    print(f"{'pass' if found == expected else 'FAIL'}: {what}: the button shows {'on' if found else 'off'}")
for what, moment, name, expected in checks:
    found = last_line(moment, name)
    good = found == start + expected
    ok &= good
    print(f"{'pass' if good else 'FAIL'}: {what} ({found!r})")
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
