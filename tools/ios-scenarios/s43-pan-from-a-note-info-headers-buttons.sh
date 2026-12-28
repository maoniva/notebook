#!/bin/bash
# In the info sidebar a drag up or down that starts on a note info header's date line or on its Note Actions button
# scrolls the notebook view, switches no dates and opens no menu, and a tap on each still does what it does (#1039).
# Only the app runs it, on a library made by `generate-library` with `--text short-note.txt` given 12 times. The places
# across the window are those of an iPhone 17 Pro. Each drag and each tap is a launch of its own, so that no press undoes
# what another did. The reading of the scroll view during a drag is taken while the finger is still down and compared
# with one taken before it. Whether the dates were switched is read from the library, which holds it once the app was
# left, and whether the menu is open from the picture taken after the drag or tap: only the menu has red letters, in its
# Delete Note. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s43-pan-from-a-note-info-headers-buttons"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128"
note_info_header_to_the_middle="timeddrag:0.2,0.6,0.5,300,600,300,350"
timing="0.2,0.6,4"
run() {
  local moment="$1" data
  shift
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$moment" app sleep:1 show:middle "$to_info_sidebar" sleep:1.5 \
    "$note_info_header_to_the_middle" sleep:1.5 scrolled:before bgscrolled:3,during "$@" sleep:1.5 shot:after away:2 >/dev/null
  data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
  sqlite3 "$data/Documents/scenario.sqlite" \
    "SELECT count(*) FROM saved_choices WHERE dates_read_as_relative = 1" > "$out/$moment/dates-switched.txt"
  sips -s format bmp "$out/$moment/app-after.png" --out "$out/$moment/after.bmp" >/dev/null
}
run date-up "panon:ControlLettingPans:0:-100:$timing"
run date-down "panon:ControlLettingPans:1:100:$timing"
run actions-up "panacross:ControlLettingPans:0:380:-100:$timing"
run actions-down "panacross:ControlLettingPans:0:380:100:$timing"
run date-tap "on:ControlLettingPans:0:tap"
run actions-tap "tapacross:ControlLettingPans:0:380"
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, struct, sys
RED_PIXELS_OF_DELETE_NOTE = 300
out = sys.argv[1]


def offset(moment, reading):
    return float(open(os.path.join(out, moment, f"app-scrolled-{reading}.txt")).read().split(",")[0])


def dates_switched(moment):
    return int(open(os.path.join(out, moment, "dates-switched.txt")).read()) == 1


def red_pixels(moment):
    data = open(os.path.join(out, moment, "after.bmp"), "rb").read()
    start, = struct.unpack_from("<I", data, 10)
    width, height = struct.unpack_from("<ii", data, 18)
    bits, = struct.unpack_from("<H", data, 28)
    step, stride = bits // 8, (width * bits + 31) // 32 * 4
    rows = (data[place:place + width * step] for place in range(start, start + abs(height) * stride, stride))
    pixels = (pixel for row in rows for pixel in zip(row[2::step], row[1::step], row[0::step]))
    return sum(red > 170 and green < 90 and blue < 90 for red, green, blue in pixels)


checks = []
for moment, way in (("date-up", 1), ("date-down", -1), ("actions-up", 1), ("actions-down", -1), ("date-tap", 0), ("actions-tap", 0)):
    before, during = offset(moment, "before"), offset(moment, "during")
    scrolls = 60 < way * (during - before) < 110 if way else before == during
    checks.append((f"{moment} scrolls {'the notebook view' if way else 'nothing'}", scrolls, (before, during)))
    switched, red = dates_switched(moment), red_pixels(moment)
    expected = moment == "date-tap"
    checks.append((f"{moment} switches {'the' if expected else 'no'} dates", switched == expected, switched))
    expected = moment == "actions-tap"
    checks.append((f"{moment} opens {'the' if expected else 'no'} menu", (red > RED_PIXELS_OF_DELETE_NOTE) == expected, f"{red} red pixels"))
for check, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {check} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
