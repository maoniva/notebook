#!/bin/bash
# Set Written Date opens iOS's own calendar in a small sheet with Cancel and Done (#1152), on the day the note was
# created, or the day set before, with the keyboard down. A day tapped is not set until Done: Cancel, a drag down and a
# press outside the sheet leave the note as it was, and keys of a hardware keyboard under it write nothing. A swipe and
# iOS's own wheels change the month, a month of six weeks fits, or scrolls with the iPhone on its side, and with the
# app set to dark while iOS is in light the sheet is dark. The day tapped is the day set in zones 25 hours apart, one
# of which is always in another day than UTC, and on the day whose midnight the clocks skip in Santiago. In a German
# region the week starts on Monday. Another app in front for 2 seconds leaves the sheet as it was, and for 301 seconds
# closes it, after which the app opens at a new note that takes typing, with the keys on the screen, so it takes over five minutes;
# SCENARIO_LEAVE_OUT_AWAY leaves that part out. A day only opened on shows that no zone shifts it; that Done sets a day, the tapped
# days show.
# Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, whose last note was
# created on 1 January 2026, in the simulator of an iPhone 17 Pro, where the days lie under its touches. The last line says
# whether every check is as expected; the pictures are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s63-platform-day-picker"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
days_written() {
  local data
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" \
    "SELECT date(written * 86400, 'unixepoch') FROM notes WHERE written IS NOT NULL" > "$out/written-$1.txt"
}
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128"
open_picker=("tap:380,96" sleep:1.5 "label:Set Written Date" sleep:2)
cancel="tap:64,457"
done="tap:343,457"
under_the_picker="tap:200,250"
month_and_year="tap:93,521"
next_month="drag:0.05,0.2,0.1,330,697,60,697"
wheel_up="drag:0.05,0.3,0.2,120,729,120,649"
last_day_of_six_weeks="tap:100,803"
last_day_on_its_side="tap:325,349"
day() {
  python3 -I -c 'import sys; week, column = map(int, sys.argv[1:]); print(f"tap:{49 + 50.6 * column:.0f},{596 + 50.6 * week:.0f}")' "$1" "$2"
}
picker_on() {
  local written="$1" name="$2"
  shift 2
  local library="$out/$name.sqlite"
  cp "$SCENARIO_LIBRARY" "$library"
  sqlite3 "$library" "UPDATE notes SET written = unixepoch('$written') / 86400"
  SCENARIO_LIBRARY="$library" bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" "$@" away:2 >/dev/null
  days_written "$name"
}
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 dump:before keyson:before "${open_picker[@]}" \
  everylabel:open keyson:open shot:open "$(day 1 4)" sleep:0.5 "hw:jam" sleep:0.5 away:2 everylabel:back shot:back "$cancel" sleep:1.5 \
  everylabel:cancelled dump:cancelled keyson:cancelled \
  "${open_picker[@]}" "$(day 1 4)" sleep:0.5 "drag:0.05,0.2,0.05,200,434,200,860" sleep:1.5 everylabel:dragged \
  "${open_picker[@]}" "$(day 1 4)" sleep:0.5 "$under_the_picker" sleep:1.5 everylabel:pressed-outside dump:pressed-outside away:2 >/dev/null
days_written cancelled
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" "$(day 1 4)" sleep:0.5 shot:tapped \
  "$done" sleep:1.5 everylabel:set shot:set keyson:set "${open_picker[@]}" shot:opened-on-the-set-day "$done" sleep:1.5 away:2 >/dev/null
days_written set
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" "$next_month" sleep:1 shot:swiped \
  "$(day 0 0)" sleep:0.5 "$done" sleep:1.5 away:2 >/dev/null
days_written swiped
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" "$month_and_year" sleep:1 shot:wheels \
  "$wheel_up" sleep:1.5 "$month_and_year" sleep:1 shot:wheeled "$done" sleep:1.5 away:2 >/dev/null
days_written wheeled
picker_on 2026-07-01 swiped-to-six-weeks "$next_month" sleep:1 shot:swiped-to-six-weeks "$last_day_of_six_weeks" sleep:0.5 "$done" sleep:1.5
picker_on 2026-08-01 six-weeks shot:six-weeks "$last_day_of_six_weeks" sleep:0.5 "$done" sleep:1.5
upright="$out/upright.app"
on_its_side="$out/on-its-side.app"
upright_app_was_replaced=
put_the_upright_app_back() {
  if [ -n "$upright_app_was_replaced" ]; then
    bash "$here/scenario.sh" install "$upright"
    upright_app_was_replaced=
  fi
  rm -rf "$upright" "$on_its_side"
}
region_was_set=
put_the_region_back() {
  if [ -n "$region_was_set" ]; then
    xcrun simctl spawn "$SCENARIO_UDID" defaults delete "$SCENARIO_BUNDLE" AppleLocale
    region_was_set=
  fi
}
trap 'put_the_region_back || true; put_the_upright_app_back' EXIT
cp -R "$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" app)" "$upright"
cp -R "$upright" "$on_its_side"
plutil -replace UISupportedInterfaceOrientations -json '["UIInterfaceOrientationLandscapeRight"]' "$on_its_side/Info.plist"
codesign --force --sign - "$on_its_side"
upright_app_was_replaced=yes
bash "$here/scenario.sh" install "$on_its_side"
SCENARIO_LIBRARY="$out/six-weeks.sqlite" bash "$here/drive.sh" "$out" app sleep:1 "timeddrag:0.02,0.15,0,700,274,200,274" sleep:2 \
  "tap:852,34" sleep:1.5 "label:Set Written Date" sleep:2 shot:on-its-side "timeddrag:0.05,0.3,0.1,437,330,437,130" sleep:1.5 \
  shot:on-its-side-scrolled "$last_day_on_its_side" sleep:0.5 shot:on-its-side-tapped "tap:737,40" sleep:1.5 away:2 >/dev/null
days_written on-its-side
put_the_upright_app_back
for zone in Pacific/Kiritimati Pacific/Pago_Pago; do
  export SIMCTL_CHILD_TZ="$zone"
  TZ="$zone" date +%Y-%m-01 > "$out/opened-in-${zone#*/}.txt"
  picker_on "$(cat "$out/opened-in-${zone#*/}.txt")" "today-in-${zone#*/}" shot:"today-in-${zone#*/}" "$done" sleep:1.5
  picker_on 2026-01-15 "tapped-in-${zone#*/}" "$(day 1 4)" sleep:0.5 "$done" sleep:1.5
done
export SIMCTL_CHILD_TZ=America/Santiago
picker_on 2026-09-06 clocks-change-kept "$done" sleep:1.5
picker_on 2026-09-10 clocks-change-tapped "$(day 1 0)" sleep:0.5 "$done" sleep:1.5
unset SIMCTL_CHILD_TZ
region_was_set=yes
xcrun simctl spawn "$SCENARIO_UDID" defaults write "$SCENARIO_BUNDLE" AppleLocale de_DE
picker_on 2026-01-15 german-region shot:german-region "$(day 1 0)" sleep:0.5 "$done" sleep:1.5
put_the_region_back
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "tap:315,803" sleep:2 "tap:335,660" sleep:1 "tap:366,573" sleep:1.5 \
  "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" shot:dark "$cancel" sleep:1.5 away:1 >/dev/null
if [ -z "${SCENARIO_LEAVE_OUT_AWAY:-}" ]; then
  before_away="$(date '+%Y-%m-%d %H:%M:%S')"
  bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" everylabel:left away:301 sleep:1 \
    everylabel:away shot:away keyson:away "hw:jam" sleep:1 dump:away >/dev/null
  days_written away
  xcrun simctl spawn "$SCENARIO_UDID" log show --style compact --start "$before_away" --predicate \
    'process == "notebook-ios" AND eventMessage CONTAINS "Setting keyboard minimized = YES"' > "$out/keyboard-minimized.txt"
fi
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, re, sys
out = sys.argv[1]
def read(name):
    return open(os.path.join(out, name)).read().strip()
def shows(name):
    return any(label == "Written Date" and frame["y"] > 400 for label, _, frame in json.loads(read(f"app-every-label-{name}.txt")))
def keys(name):
    return len(json.loads(read(f"app-keys-{name}.txt")))
def written(name):
    return sorted(set(read(f"written-{name}.txt").split()))
def state(name):
    return json.loads(read(f"app-{name}.json"))
checks = [
    ("Set Written Date opens the sheet, with the keyboard down", shows("open") and keys("open") == 0, keys("open")),
    ("it is still there after another app", shows("back"), ""),
    ("Cancel closes it", not shows("cancelled"), ""),
    ("with the text, the caret and the keyboard as they were", state("cancelled") == state("before") and keys("cancelled") == keys("before"), keys("cancelled")),
    ("a drag down closes it", not shows("dragged"), ""),
    ("a press outside closes it and nothing else", not shows("pressed-outside") and state("pressed-outside") == state("before"), ""),
    ("none of them sets the day tapped", written("cancelled") == [], written("cancelled")),
    ("Done closes it and sets the day tapped, and again the day it opens on", not shows("set") and written("set") == ["2026-01-08"], written("set")),
    ("with the keyboard down", keys("set") == 0, keys("set")),
    ("a swipe shows the next month", written("swiped") == ["2026-02-01"], written("swiped")),
    ("the wheels change the month", len(written("wheeled")) == 1 and written("wheeled") != ["2026-01-01"], written("wheeled")),
    ("the last day of a month of six weeks can be tapped", "2026-08-31" in written("six-weeks"), written("six-weeks")),
    ("and after a swipe from a month of five weeks", "2026-08-31" in written("swiped-to-six-weeks"), written("swiped-to-six-weeks")),
    ("and with the iPhone on its side, where the calendar scrolls", "2026-08-31" in written("on-its-side"), written("on-its-side")),
    ("a day opened on is still the day set after Done in Kiritimati", written("today-in-Kiritimati") == [read("opened-in-Kiritimati.txt")], written("today-in-Kiritimati")),
    ("and in Pago Pago", written("today-in-Pago_Pago") == [read("opened-in-Pago_Pago.txt")], written("today-in-Pago_Pago")),
    ("a day tapped is the day set in Kiritimati", "2026-01-08" in written("tapped-in-Kiritimati"), written("tapped-in-Kiritimati")),
    ("and in Pago Pago", "2026-01-08" in written("tapped-in-Pago_Pago"), written("tapped-in-Pago_Pago")),
    ("a day whose midnight the clocks skip is still the day set after Done", written("clocks-change-kept") == ["2026-09-06"], written("clocks-change-kept")),
    ("and is the day set once tapped", "2026-09-06" in written("clocks-change-tapped"), written("clocks-change-tapped")),
    ("the week starts on Monday in a German region", "2026-01-05" in written("german-region"), written("german-region")),
]
if os.path.exists(os.path.join(out, "app-every-label-away.txt")):
    typed = state("away")["text"]
    hardware = bool(re.search(r"^\d{4}-\d\d-\d\d .* notebook-ios\[.*\] .*Setting keyboard minimized = YES$", read("keyboard-minimized.txt"), re.M))
    checks += [
        ("five minutes away close it and set nothing", shows("left") and not shows("away") and written("away") == [], written("away")),
        ("and a new note takes typing", typed.lower().endswith("jam"), typed[-20:]),
        ("with the keys on the screen, unless iOS says a hardware keyboard is attached", keys("away") > 20 or hardware, (keys("away"), hardware)),
    ]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
