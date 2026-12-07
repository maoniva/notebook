#!/bin/bash
# The note list pulled past its start and let go, then past its end and let go, bounces back in its own scroll view
# and eases into its resting place there, at the app's ends, with no jump at the end of the bounce (#512). The notes
# sidebar is opened with a pan from the left edge, with the keyboard down. Where the note list's scroll view is
# scrolled to is recorded at each refresh of the screen from just before the first pull, after the reading's "|" as
# "note list=<offset>", into app-scrolled-recording.txt. Only the app runs it, on a library made by
# `generate-library --text note.txt`, whose one note is shorter than the list, so both pulls rest at its start, 0.
# For each pull the last lines give where the scroll view went once let go, refresh by refresh, and its last step into
# its rest; the last line says whether both came back to 0 without once moving away from it, the last step no larger
# than a point. Before #512's fix each eased to the safe area's inset past the start, 62.667 on an iPhone 17 Pro, and
# then jumped the whole inset back to 0 in one step.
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
    way_back = offsets[let_go:]
    toward_rest = all(abs(after) <= abs(before) for before, after in zip(way_back, way_back[1:]))
    last_step = abs(way_back[-1] - way_back[-2]) if len(way_back) > 1 else 0.0
    results.append(way_back[-1] == 0.0 and toward_rest and last_step <= 1.0)
    print(f"pull {number}: farthest {farthest:.3f}; way back "
          + " ".join(f"{offset:.3f}" for offset in way_back)
          + f"; last step {last_step:.3f}; rests at {way_back[-1]:.3f}")
print("as expected" if len(results) == 2 and all(results) else "NOT as expected")
PY
