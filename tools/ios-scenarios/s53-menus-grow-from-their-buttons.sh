#!/bin/bash
# Each of iOS's own menus grows from the button or the row that was pressed, whichever menu was open before it (#1086).
# The screen is filmed as each menu opens: the switcher's after the filter's, the filter's after the switcher's, a held
# row's after the switcher's, the switcher's and the filter's after a held row's, Note Actions' after the filter's, the
# date format's in the settings pane's sheet after Note Actions', and the switcher's and the filter's while the other is
# still closing. In every frame, all that differs from the first frame lies near where the menu ends up or near its
# button, or, over a menu still closing, near that one: a menu that flies in from elsewhere changes the screen between.
# Near is 72 points, since a menu of iOS's swings past its place as it settles. For the date format's only what lies
# above the sheet counts, since iOS makes the whole sheet a little larger under a finger.
# Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 20 times, in the simulator of
# an iPhone 17 Pro, where the buttons lie under its touches. It needs `ffmpeg`. The last line says whether every check is
# as expected; the films are for looking at.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s53-menus-grow-from-their-buttons"
rm -rf "$out"
mkdir -p "$out"
filter="tap:368,96"
switcher="tap:200,803"
hold_a_row="hold:150,320,0.8"
outside_filter="tap:150,560"
outside_switcher="tap:150,300"
notes_sidebar_from_note="drag:0.05,0.4,0.2,10,450,330,450"
info_sidebar_from_note="timeddrag:0.02,0.15,0,330,128,30,128"
to_the_settings_end="drag:0.05,0.4,0.2,90,830,90,570"
steps() {
  bash "$here/hid.sh" "$@" >/dev/null
}
launch() {
  bash "$here/scenario.sh" launch app
  steps maybe:Continue wait:1
}
film() {
  local name="$1" log
  shift
  log="$out/$name.log"
  xcrun simctl io "$SCENARIO_UDID" recordVideo --codec h264 --force "$out/$name.mp4" >/dev/null 2>"$log" &
  local video=$!
  until grep -q "Recording started" "$log"; do sleep 0.1; done
  steps wait:0.7 "$@" wait:1.5
  kill -INT "$video"
  wait "$video" || true
}
written="$out/note-dates-shown.sqlite"
cp "$SCENARIO_LIBRARY" "$written"
sqlite3 "$written" "INSERT INTO synced_settings (notebook_row, setting, platform, value, changed)
  VALUES (NULL, 'note_date_shown', '', 'written', 1)"
export SCENARIO_LIBRARY="$written"
bash "$here/scenario.sh" keyboards "en_US@sw=QWERTY;hw=Automatic" "emoji@sw=Emoji"
launch
steps "$notes_sidebar_from_note" wait:1.5 "$filter" wait:1.5 "$outside_filter" wait:1.5
film switcher-after-filter "$switcher"
steps "$outside_switcher" wait:1.5
film filter-after-switcher "$filter"
steps "$outside_filter" wait:1.5 "$switcher" wait:1.5 "$outside_switcher" wait:1.5
film row-after-switcher "$hold_a_row"
steps "tap:30,700" wait:1.5
film switcher-after-row "$switcher"
steps "$outside_switcher" wait:1.5 "$hold_a_row" wait:1.5 "tap:30,700" wait:1.5
film filter-after-row "$filter"
steps "$outside_filter" wait:1.5 "$filter" wait:1.5
film switcher-while-filter-closes "$outside_filter" wait:0.1 "$switcher"
film filter-while-switcher-closes "$outside_switcher" wait:0.1 "$filter"
steps "$outside_filter" wait:1.5 "drag:0.05,0.4,0.2,390,450,60,450" wait:1.5 "$info_sidebar_from_note" wait:1.5
film actions-after-filter "tap:380,96"
steps "tap:200,560" wait:1.5 "tap:315,803" wait:2 "$to_the_settings_end" wait:1.5 "$to_the_settings_end" wait:1.5 "$to_the_settings_end" wait:3
film format-after-actions "tap:270,583"
xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
python3 -I - "$here" "$out" <<'PY' | tee "$out/checks.txt"
import os, sys
here, out = sys.argv[1:]
sys.path.insert(0, here)
from film_frames import HEIGHT, changed_places, frames
CELL, NEAR, DIFFERS_BY = 6, 72, 16
FILTER, SWITCHER, ACTIONS, FORMAT = (346, 74, 390, 118), (74, 781, 328, 825), (366, 83, 394, 109), (219, 565, 382, 601)
HELD_ROW = (148, 318, 152, 322)
SHEET_TOP = 540
def changed(frame, before, down_to):
    return {(x // CELL, y // CELL) for x, y in changed_places(frame, before, DIFFERS_BY) if y < down_to}
def around(rects):
    return (min(r[0] for r in rects), min(r[1] for r in rects), max(r[2] for r in rects), max(r[3] for r in rects))
def rect_of(cells):
    return around([(x * CELL, y * CELL, (x + 1) * CELL, (y + 1) * CELL) for x, y in cells])
def near(cell, rect):
    x, y = (cell[0] + 0.5) * CELL, (cell[1] + 0.5) * CELL
    return rect[0] - NEAR <= x <= rect[2] + NEAR and rect[1] - NEAR <= y <= rect[3] + NEAR
def check(name, opened_from, closing=None, down_to=HEIGHT):
    film = [frame for _, frame in frames(os.path.join(out, f"{name}.mp4"))]
    before, last = film[0], film[-1]
    if closing is None:
        menu, settled = around([rect_of(changed(last, before, down_to)), opened_from]), []
    else:
        half = HEIGHT // 2 // CELL
        own_half = [cell for cell in changed(last, before, down_to) if (cell[1] >= half) == (opened_from[1] >= half * CELL)]
        other_half = [cell for cell in changed(last, before, down_to) if cell not in own_half]
        menu, settled = around([rect_of(own_half), opened_from]), [around([rect_of(other_half), closing])]
    stray = [(number, rect_of(far)) for number, frame in enumerate(film)
             if (far := [cell for cell in changed(frame, before, down_to) if not any(near(cell, rect) for rect in [menu, *settled])])]
    opened = menu[2] - menu[0] > 150 and menu[3] - menu[1] > 80
    passed = opened and not stray
    print(f"{'pass' if passed else 'FAIL'}: {name} (its menu within {menu}, {len(film)} frames, changed elsewhere {stray[:4]})")
    return passed
results = [
    check("switcher-after-filter", SWITCHER),
    check("filter-after-switcher", FILTER),
    check("row-after-switcher", HELD_ROW),
    check("switcher-after-row", SWITCHER),
    check("filter-after-row", FILTER),
    check("switcher-while-filter-closes", SWITCHER, closing=FILTER),
    check("filter-while-switcher-closes", FILTER, closing=SWITCHER),
    check("actions-after-filter", ACTIONS),
    check("format-after-actions", FORMAT, down_to=SHEET_TOP),
]
print("ALL AS EXPECTED" if all(results) else "NOT AS EXPECTED")
PY
