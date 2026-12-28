#!/bin/bash
# At the end of the search hits the note list stays under the finger that drags it as the keyboard goes, though the
# notebook behind it comes to its own new end and the list gets taller at the same time (#1035). "down" drags the hits
# away from their end, 260 points in 2 s. "up" holds them past their end, 320 points in 2 s and then 1 s at rest, and
# after it the list eases to its own end. The list's offset is recorded at each refresh, after the reading's "|" as
# "note list=<offset>", into app-scrolled-recording.txt. The places are those of an iPhone 17 Pro. Only the app runs it,
# on a library whose notes are more than the list shows, hold the word "rust" and end with the current note: one made by
# `generate-library` with `--text note.txt` given 40 times, 40 notes.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s42-search-hits-held-past-their-end"
rm -rf "$SCENARIO_RESULTS/$name"
drag_the_hits() {
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$SCENARIO_RESULTS/$name/$1" app sleep:1 \
    "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 "tap:39,803" sleep:1.5 "soft:rust" sleep:1.5 shot:typed \
    record:10 sleep:1 "timeddrag:0.1,2,1,$2" sleep:2 shot:lifted keyson:lifted sleep:5 >/dev/null
}
drag_the_hits down 200,200,200,460
drag_the_hits up 200,470,200,150
python3 -I - "$SCENARIO_RESULTS/$name" <<'PY' | tee "$SCENARIO_RESULTS/$name/checks.txt"
import json, os, re, sys
FINGER_MOVES_UNTIL = 1.8
LARGEST_STEP = 8.0
FURTHEST_STEP_BACK = 2.0
results = sys.argv[1]


def list_offsets(drag):
    readings = []
    for line in open(os.path.join(results, drag, "app-scrolled-recording.txt")).read().splitlines():
        found = re.search(r"note list=(-?[0-9.]+)", line.rpartition("|")[2])
        if found:
            readings.append((float(line.split()[0]), float(found.group(1))))
    start = next(at for (at, offset), (_, before) in zip(readings[1:], readings) if offset != before)
    under_finger = [offset for at, offset in readings if 0 <= at - start < FINGER_MOVES_UNTIL]
    return under_finger, readings[-1][1]


def keyboard_down(drag):
    return len(json.load(open(os.path.join(results, drag, "app-keys-lifted.txt")))) <= 20


def steps(offsets):
    return [after - before for before, after in zip(offsets, offsets[1:])]


down, _ = list_offsets("down")
up, rest = list_offsets("up")
largest = max(abs(step) for step in steps(down))
back = max(-step for step in steps(up))
print(f"down: from {down[0]:.1f} to {down[-1]:.1f}, largest step {largest:.1f}, keyboard down {keyboard_down('down')}")
print(f"up: from {up[0]:.1f} to {up[-1]:.1f}, furthest step back {back:.1f}, at rest {rest:.1f}, keyboard down {keyboard_down('up')}")
followed = down[-1] < down[0] - 200 and largest <= LARGEST_STEP
held = back <= FURTHEST_STEP_BACK and up[-1] > up[0] > rest
expected = keyboard_down("down") and keyboard_down("up") and followed and held
print("ALL AS EXPECTED" if expected else "NOT AS EXPECTED")
PY
