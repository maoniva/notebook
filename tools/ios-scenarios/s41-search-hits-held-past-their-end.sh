#!/bin/bash
# A finger that drags the note list at its end during a search holds it past the end as the keyboard goes, though the
# notebook behind it comes to its own new end at the same time (#1034). The list is not let go until the finger lifts.
# The list's offset is recorded at each refresh, after the reading's "|" as "note list=<offset>", into
# app-scrolled-recording.txt. The places are those of an iPhone 17 Pro. Only the app runs it, on a library whose notes are
# more than the list shows, hold the word "rust" and end with the current note: one made by `generate-library` with
# `--text note.txt` given 40 times, 40 notes. The finger goes 320 points up in 2 s and then rests 1 s. The last line
# says whether the list, once the keyboard's going has brought it down, went only the finger's way until the finger rested.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s41-search-hits-held-past-their-end"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 \
  "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 "tap:39,803" sleep:1.5 "soft:rust" sleep:1.5 shot:typed \
  record:10 sleep:1 "timeddrag:0.1,2,1,200,470,200,150" sleep:2 shot:lifted keyson:lifted sleep:5 >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, re, sys
KEYBOARD_GOES_WITHIN = 0.34
FINGER_MOVES_UNTIL = 1.8
FURTHEST_STEP_BACK = 2.0
out = sys.argv[1]
readings = []
for line in open(os.path.join(out, "app-scrolled-recording.txt")).read().splitlines():
    found = re.search(r"note list=(-?[0-9.]+)", line.rpartition("|")[2])
    if found:
        readings.append((float(line.split()[0]), float(found.group(1))))
start = next(at for (at, offset), (_, before) in zip(readings[1:], readings) if offset != before)
held = [offset for at, offset in readings if KEYBOARD_GOES_WITHIN < at - start < FINGER_MOVES_UNTIL]
back = max((before - after for before, after in zip(held, held[1:])), default=0.0)
rest = readings[-1][1]
keyboard_down = len(json.load(open(os.path.join(out, "app-keys-lifted.txt")))) <= 20
print(f"held from {held[0]:.1f} to {held[-1]:.1f}, furthest step back {back:.1f}, at rest {rest:.1f}, keyboard down {keyboard_down}")
expected = keyboard_down and back <= FURTHEST_STEP_BACK and held[-1] > held[0] > rest
print("ALL AS EXPECTED" if expected else "NOT AS EXPECTED")
PY
