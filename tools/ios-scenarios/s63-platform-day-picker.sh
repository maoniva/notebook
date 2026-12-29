#!/bin/bash
# Set Written Date opens iOS's own calendar in a small sheet with Cancel and Done (#1152), on the day the note was
# created, or the day set before, with the keyboard down. A day tapped is not set until Done: Cancel, a drag down and a
# press outside the sheet leave the note as it was, and keys of a hardware keyboard under it write nothing. A swipe and
# iOS's own wheels change the month, a month of six weeks fits, and with the app set to dark while iOS is in light the
# sheet is dark. The day tapped is the day set in zones 25 hours apart, one of which is always in another day than UTC,
# and on the day whose midnight the clocks skip in Santiago. In a German region the week starts on Monday. Another app
# in front for 2 seconds leaves the sheet as it was, and for 301 seconds closes it, after which the app opens at a new
# note that takes typing, so it takes over five minutes; SCENARIO_LEAVE_OUT_AWAY leaves that part out.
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
cancel="tap:64,408"
done="tap:343,408"
under_the_picker="tap:200,250"
month_and_year="tap:93,472"
next_month="drag:0.05,0.2,0.1,330,650,60,650"
wheel_up="drag:0.05,0.3,0.2,120,680,120,600"
last_day_of_six_weeks="tap:100,754"
day() {
  python3 -I -c 'import sys; week, column = map(int, sys.argv[1:]); print(f"tap:{49 + 50.6 * column:.0f},{547 + 50.6 * week:.0f}")' "$1" "$2"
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
  "${open_picker[@]}" "$(day 1 4)" sleep:0.5 "drag:0.05,0.2,0.05,200,385,200,840" sleep:1.5 everylabel:dragged \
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
picker_on 2026-08-01 six-weeks shot:six-weeks "$last_day_of_six_weeks" sleep:0.5 "$done" sleep:1.5
for zone in Pacific/Kiritimati Pacific/Pago_Pago; do
  export SIMCTL_CHILD_TZ="$zone"
  picker_on "$(TZ="$zone" date +%Y-%m-01)" "today-in-${zone#*/}" shot:"today-in-${zone#*/}" "$done" sleep:1.5
  picker_on 2026-01-15 "tapped-in-${zone#*/}" "$(day 1 4)" sleep:0.5 "$done" sleep:1.5
done
export SIMCTL_CHILD_TZ=America/Santiago
picker_on 2026-09-06 clocks-change-kept "$done" sleep:1.5
picker_on 2026-09-10 clocks-change-tapped "$(day 1 0)" sleep:0.5 "$done" sleep:1.5
unset SIMCTL_CHILD_TZ
xcrun simctl spawn "$SCENARIO_UDID" defaults write "$SCENARIO_BUNDLE" AppleLocale de_DE
picker_on 2026-01-15 german-region shot:german-region "$(day 1 0)" sleep:0.5 "$done" sleep:1.5
xcrun simctl spawn "$SCENARIO_UDID" defaults delete "$SCENARIO_BUNDLE" AppleLocale
bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "tap:315,803" sleep:2 "tap:335,660" sleep:1 "tap:366,573" sleep:1.5 \
  "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" shot:dark "$cancel" sleep:1.5 away:1 >/dev/null
if [ -z "${SCENARIO_LEAVE_OUT_AWAY:-}" ]; then
  bash "$here/drive.sh" "$out" app sleep:1 "$to_info_sidebar" sleep:1.5 "${open_picker[@]}" everylabel:left away:301 sleep:1 \
    everylabel:away shot:away "soft:jam" sleep:1 dump:away >/dev/null
  days_written away
fi
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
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
    ("a day opened on is the day set in Kiritimati", len(written("today-in-Kiritimati")) == 1, written("today-in-Kiritimati")),
    ("and in Pago Pago", len(written("today-in-Pago_Pago")) == 1, written("today-in-Pago_Pago")),
    ("a day tapped is the day set in Kiritimati", "2026-01-08" in written("tapped-in-Kiritimati"), written("tapped-in-Kiritimati")),
    ("and in Pago Pago", "2026-01-08" in written("tapped-in-Pago_Pago"), written("tapped-in-Pago_Pago")),
    ("so is a day whose midnight the clocks skip, opened on", written("clocks-change-kept") == ["2026-09-06"], written("clocks-change-kept")),
    ("and tapped", "2026-09-06" in written("clocks-change-tapped"), written("clocks-change-tapped")),
    ("the week starts on Monday in a German region", "2026-01-05" in written("german-region"), written("german-region")),
]
if os.path.exists(os.path.join(out, "app-every-label-away.txt")):
    typed = state("away")["text"]
    checks += [
        ("five minutes away close it and set nothing", shows("left") and not shows("away") and written("away") == [], written("away")),
        ("and a new note takes typing", typed.lower().endswith("jam"), typed[-20:]),
    ]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
