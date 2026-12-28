#!/bin/bash
# In the info sidebar a drag up or down that starts on a note header's date line or on its Note Actions button scrolls the
# notebook view, switches no dates and opens no menu, and a tap on each still does what it does (#1039). Only the app runs
# it, on a library made by `generate-library` with `--text short-note.txt` given 12 times. The places across the window
# are those of an iPhone 17 Pro. The drags are one launch and the taps another. Each reading of the scroll view during a
# drag is taken while the finger is still down and compared with one taken before it. Whether the dates were switched is
# read from the library, which holds it once the app was left, and whether the menu is open from the pictures:
# menu-tapped shows it, and after-drags does not. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s43-pan-from-a-note-headers-buttons"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128"
timing="0.2,0.6,4"
header_to_the_middle="timeddrag:0.2,0.6,0.5,300,600,300,350"
dates_switched() {
  local data
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" "SELECT count(*) FROM saved_choices WHERE dates_read_as_relative = 1"
}
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/drags" app sleep:1 show:middle "$to_info_sidebar" sleep:1.5 \
  "$header_to_the_middle" sleep:1.5 \
  kinds:before shot:before-drags \
  scrolled:before-date-up bgscrolled:3,date-up "panon:ControlLettingPans:0:-100:$timing" sleep:1.5 \
  scrolled:before-date-down bgscrolled:3,date-down "panon:ControlLettingPans:1:100:$timing" sleep:1.5 \
  scrolled:before-actions-up bgscrolled:3,actions-up "panacross:ControlLettingPans:0:380:-100:$timing" sleep:1.5 \
  scrolled:before-actions-down bgscrolled:3,actions-down "panacross:ControlLettingPans:0:380:100:$timing" sleep:1.5 \
  shot:after-drags away:2 >/dev/null
dates_switched > "$out/switched-by-drags.txt"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/taps" app sleep:1 show:middle "$to_info_sidebar" sleep:1.5 \
  "$header_to_the_middle" sleep:1.5 \
  "on:ControlLettingPans:0:tap" sleep:1 shot:date-tapped \
  "tapacross:ControlLettingPans:0:380" sleep:1 shot:menu-tapped away:2 >/dev/null
dates_switched > "$out/switched-by-taps.txt"
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, sys
out = sys.argv[1]


def offset(name):
    return float(open(os.path.join(out, "drags", f"app-scrolled-{name}.txt")).read().split(",")[0])


def switched(by):
    return int(open(os.path.join(out, f"switched-by-{by}.txt")).read())


checks = []
for name, way in (("date-up", 1), ("date-down", -1), ("actions-up", 1), ("actions-down", -1)):
    before, during = offset(f"before-{name}"), offset(name)
    checks.append((f"{name} scrolls", 60 < way * (during - before) < 110, (before, during)))
checks.append(("the drags switch no dates", switched("drags") == 0, switched("drags")))
checks.append(("a tap on a date line switches them", switched("taps") == 1, switched("taps")))
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
