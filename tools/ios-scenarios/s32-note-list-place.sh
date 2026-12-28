#!/bin/bash
# The note list opens at the current note's row, with no scroll from the top (#943). The notes sidebar is opened with
# a pan from the left edge, with the keyboard down, three times: at first, when the current note is the last; after
# the list was dragged part of the way to its start and a row in the middle of the screen was tapped, which goes to
# its note and closes the sidebar; and after the list was flicked to its start, which takes that row out of view. The
# finger of the first drag rests before it lifts, moving by half a point as a resting finger does, so the list stops
# with a row under the tap: lifted after no moves at all, it lets the list glide on, not always as far. Where the note
# list's scroll view is scrolled to is recorded at each refresh of the screen through all of it, after the reading's "|"
# as "note list=<offset>", into app-scrolled-recording.txt. Only the app runs it, on a library longer than the list
# whose current note is its last: one made by `generate-library` with `--text note.txt` given 40 times, 40 notes.
#
# Each opening's line gives the offset at its first refresh, the offsets it had after that through its first second,
# before anything touches the list, and the offset the list had as the sidebar closed. The last line says whether each
# opening kept one offset: the second the one the list was left at, and the third another, which centres the row.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s32-note-list-place"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
open="drag:0.05,0.4,0.2,10,450,330,450"
close="drag:0.05,0.4,0.2,370,450,50,450"
part_way="glide:0.05,0.4,0.5,0.5,0.05,200,300,200,700"
to_start="drag:0.02,0.1,0,200,300,200,700"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 record:45 \
  "$open" sleep:2.5 shot:first "$part_way" sleep:3 shot:part-way tap:200,410 sleep:3 \
  "$open" sleep:2.5 shot:second "$to_start" sleep:2 "$to_start" sleep:2 "$to_start" sleep:3 "$close" sleep:2 \
  "$open" sleep:2.5 shot:third sleep:20 >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, sys
out = sys.argv[1]
openings = []
shown = False
for line in open(os.path.join(out, "app-scrolled-recording.txt")).read().splitlines():
    found = re.search(r"note list=(-?[0-9.]+)", line.rpartition("|")[2])
    if found:
        if not shown:
            openings.append([])
        openings[-1].append((float(line.split()[0]), float(found.group(1))))
    shown = bool(found)
expected = len(openings) == 3
left_at = None
for number, opening in enumerate(openings, 1):
    start = opening[0][0]
    offsets = []
    for at, offset in opening:
        if at - start <= 1.0 and (not offsets or offsets[-1] != offset):
            offsets.append(offset)
    kept = len(offsets) == 1
    where_left = number == 1 or (offsets[0] == left_at) == (number == 2)
    expected &= kept and where_left and offsets[0] > 0.0
    left_at = opening[-1][1]
    print(f"opening {number}: first at {offsets[0]:.3f}, then {offsets[1:]}, left at {left_at:.3f}")
print("ALL AS EXPECTED" if expected else "NOT AS EXPECTED")
PY
