#!/bin/bash
# The notebook's scroll bar follows the notebook view on the strip of sidebars (#1088). A finger scrolls the notebook
# and lifts, and before the bar has faded another pans the strip towards the note list, rests on the way and goes on:
# the bar goes with the notebook view, and lies wholly beside the screen once the note list fills it. The note list
# scrolled shows its own bar and no other, which goes with the list. Back on the notebook view, and with the info
# sidebar open, whichever of the two the finger scrolls, the notebook's bar shows at the screen's right edge. Each
# scroll is held while its picture is taken, so that the bar shows in it. Only the app runs it, on a library longer than
# the note list and in the light appearance, as one made by `generate-library` with `--text note.txt` given 20 times, in
# the simulator of an iPhone 17 Pro. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s57-notebook-scroll-bar"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
held_scroll() {
  echo "bgshot:1.4,$out/app-$1.png drag:0.05,0.4,3,$2,600,$2,400 wait:1.5"
}
# A finger that rests with no touch sent keeps its speed in a simulator, so this one trembles by a third of a point.
scroll_with_no_momentum="glide:0.02,0.3,0.4,0.3,0.05,200,600,200,450"
to_the_note_list="drag:0.02,0.5,0.6,10,450,190,450,190,450,360,450"
back="drag:0.02,0.3,0.05,370,300,60,300"
bash "$here/drive.sh" "$out" app sleep:1 show:middle $(held_scroll notebook 200) record:34 \
  "$scroll_with_no_momentum" wait:0.15 "$to_the_note_list" wait:2.5 $(held_scroll note-list 200) \
  "$back" wait:1.5 $(held_scroll notebook-again 200) \
  "$back" wait:1.5 $(held_scroll over-the-info-sidebar 300) $(held_scroll beside-the-info-sidebar 60) sleep:14 >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, struct, subprocess, sys, tempfile
out = sys.argv[1]
SCREEN_WIDTH, PIXELS_A_POINT = 402, 3
BAR_FROM_EDGE = 5
LEAST_BAR_HEIGHT = 5
MOST_BAR_HEIGHT_CHANGE = 2
LEAST_REFRESHES_WITHOUT_THE_LIST = 60
def column(name, x):
    with tempfile.NamedTemporaryFile(suffix=".bmp") as copy:
        subprocess.run(["sips", "-s", "format", "bmp", os.path.join(out, f"app-{name}.png"), "--out", copy.name],
                       check=True, capture_output=True)
        data = open(copy.name, "rb").read()
    start, = struct.unpack_from("<I", data, 10)
    width, height = struct.unpack_from("<ii", data, 18)
    step = struct.unpack_from("<H", data, 28)[0] // 8
    stride = (width * step * 8 + 31) // 32 * 4
    rows = range(abs(height)) if height < 0 else reversed(range(height))
    return [sum(data[start + row * stride + x * PIXELS_A_POINT * step:][:3]) // 3 for row in rows]
def bar_height(name):
    shades = column(name, SCREEN_WIDTH - BAR_FROM_EDGE)
    paper = max(shades)
    longest = run = 0
    for shade in shades:
        run = run + 1 if paper - shade > 40 else 0
        longest = max(longest, run)
    return longest / PIXELS_A_POINT
refreshes = []
for line in open(os.path.join(out, "app-scrolled-recording.txt")):
    reading = line.rpartition("|")[2]
    lists = re.findall(r"across=(-?[\d.]+)\.\.(-?[\d.]+)", reading)
    bars = [tuple(map(float, bar)) for bar in re.findall(r"bar=(-?[\d.]+)\.\.(-?[\d.]+)@([\d.]+)", reading)]
    if bars:
        refreshes.append((float(lists[0][1]) if lists else None, bars))
rest = refreshes[0][1][0]
def moving(some):
    return [(edge, bars) for edge, bars in some if edge is not None and 20 < edge < SCREEN_WIDTH - 20]
first_filled = next((at for at, (edge, _) in enumerate(refreshes) if edge is not None and edge >= SCREEN_WIDTH - 0.5), 0)
on_the_way, both_ways = moving(refreshes[:first_filled]), moving(refreshes)
apart = [bars[0][0] - rest[0] - edge for edge, bars in both_ways]
from_the_list_s_edge = [edge - bars[1][1] for edge, bars in both_ways if len(bars) > 1]
seen_on_the_way = [bars[0] for _, bars in on_the_way if bars[0][2] > 0.5]
after_the_note_list = refreshes[max((at for at, (edge, _) in enumerate(refreshes) if edge is not None), default=0) + 1:]
filled = [bars[0] for edge, bars in refreshes if edge is not None and edge >= SCREEN_WIDTH - 0.5]
checks = [
    ("the notebook scrolled shows its bar", bar_height("notebook") > LEAST_BAR_HEIGHT, bar_height("notebook")),
    ("the strip was read on its way to the note list", len(on_the_way) > 20, len(on_the_way)),
    ("the bar goes with the notebook view at every refresh", apart and max(map(abs, apart)) < 1,
     apart and (min(apart), max(apart))),
    ("the bar had not faded as the strip set off", len(seen_on_the_way) > 0, len(seen_on_the_way)),
    ("none of it is on the screen once the note list fills it", filled and min(bar[0] for bar in filled) >= SCREEN_WIDTH,
     filled and min(bar[0] for bar in filled)),
    ("the note list scrolled shows its own", bar_height("note-list") > LEAST_BAR_HEIGHT, bar_height("note-list")),
    ("the notebook's comes back with the notebook view", bar_height("notebook-again") > LEAST_BAR_HEIGHT, bar_height("notebook-again")),
    ("as long as it was", abs(bar_height("notebook-again") - bar_height("notebook")) <= MOST_BAR_HEIGHT_CHANGE,
     (bar_height("notebook"), bar_height("notebook-again"))),
    ("its bar stays at the list's own edge as the strip moves",
     from_the_list_s_edge and 0 <= min(from_the_list_s_edge) and max(from_the_list_s_edge) < 5,
     from_the_list_s_edge and (min(from_the_list_s_edge), max(from_the_list_s_edge))),
    ("its scroll view, and so its bar, is there neither before it shows nor after",
     refreshes[0][0] is None and len(after_the_note_list) > LEAST_REFRESHES_WITHOUT_THE_LIST,
     len(after_the_note_list)),
    ("the notebook's shows as a finger scrolls the info sidebar", bar_height("over-the-info-sidebar") > LEAST_BAR_HEIGHT, bar_height("over-the-info-sidebar")),
    ("and the notebook view beside it", bar_height("beside-the-info-sidebar") > LEAST_BAR_HEIGHT, bar_height("beside-the-info-sidebar")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
