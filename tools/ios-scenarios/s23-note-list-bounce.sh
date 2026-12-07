#!/bin/bash
# The note list pulled past its start and let go, then past its end and let go, bounces back in its own scroll view
# and eases into its resting place there, at the app's ends, with no jump at the end of the bounce (#512). The notes
# sidebar is opened with a pan from the left edge, with the keyboard down. Where the note list's scroll view is
# scrolled to is recorded at each refresh of the screen from just before the first pull, after the reading's "|" as
# "note list=<offset>", into app-scrolled-recording.txt. Only the app runs it, on a library made by
# `generate-library --text note.txt`, whose one note is shorter than the list, so both pulls rest at its start, 0.
# For each pull the last lines give where the scroll view went once let go, the largest step of the last half second
# of its way back, and where it came to rest; the last line says whether both rested at 0 with no step of the last
# half second larger than a point.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s23-note-list-bounce"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 \
  "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 shot:opened \
  record:8 "drag:0.05,0.3,0,200,350,200,550" sleep:4 shot:after-pull-down \
  "drag:0.05,0.3,0,200,550,200,350" sleep:4.5 shot:after-pull-up >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, sys
out = sys.argv[1]
frames = []
for line in open(os.path.join(out, "app-scrolled-recording.txt")).read().splitlines():
    found = re.search(r"note list=(-?[0-9.]+)", line.rpartition("|")[2])
    if found:
        frames.append((float(line.split()[0]), float(found.group(1))))
if not frames:
    raise SystemExit("no offset of the note list was recorded: was the notes sidebar open?")
pulls = []
start = 0
while start < len(frames):
    moving = next((index for index in range(start, len(frames)) if frames[index][1] != 0.0), None)
    if moving is None:
        break
    rest = next((index for index in range(moving, len(frames)) if frames[index][1] == 0.0), len(frames) - 1)
    pulls.append(frames[moving - 1 : rest + 1])
    start = rest + 1
results = []
for number, pull in enumerate(pulls, 1):
    offsets = [offset for _, offset in pull]
    farthest = max(offsets, key=abs)
    let_go = offsets.index(farthest)
    ending = pull[-1][0]
    tail = [abs(after - before) for (at, after), (_, before) in zip(pull[1:], pull) if at > ending - 0.5]
    largest = max(tail, default=0.0)
    results.append(pull[-1][1] == 0.0 and largest <= 1.0)
    print(f"pull {number}: farthest {farthest:.3f}; way back "
          + " ".join(f"{offset:.3f}" for offset in offsets[let_go:])
          + f"; largest step of the last half second {largest:.3f}; rests at {pull[-1][1]:.3f}")
print("as expected" if len(results) == 2 and all(results) else "NOT as expected")
PY
