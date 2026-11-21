#!/bin/bash
# A selection handle dragged to the bottom of the text shown above the keyboard and held there, in UITextView and in
# the app, to see who scrolls and how fast (docs/research/edge-scrolling.md). A double tap selects the first word,
# "Line", and its end handle is dragged from the end of the word, offset 4, straight down to S13_TO_Y points from the
# top of the screen in half a second, and held there for S13_HOLD seconds. Where the view was scrolled to is recorded
# at each refresh of the screen from just before the drag, each with its time, into <mode>-scrolled-recording.txt. It
# runs on a library made by `generate-library --text long-note.txt`, with SCENARIO_NOTE set to long-note.txt for the
# reference, and the last line gives, for each mode, how far the view had scrolled each half second from the first
# refresh at which it moved.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s13-handle-at-the-edge${S13_RUN:+-$S13_RUN}"
out="$SCENARIO_RESULTS/$name"
hold="${S13_HOLD:-6}"
bash "$here/run-scenario.sh" "$name" \
  show:start sleep:1 "at:2:dtap" sleep:1.5 shot:word dump:word \
  "bgshot:4,$out/held.png" \
  "record:$((${hold%.*} + 4))" "dragtoy:4:${S13_TO_Y:-560}:0.3,0.5,$hold" sleep:3 shot:let-go dump:let-go \
  >/dev/null || true
python3 -I - "$out" <<'PY'
import os, sys
out = sys.argv[1]
for mode in ("ref", "app"):
    path = os.path.join(out, f"{mode}-scrolled-recording.txt")
    if not os.path.exists(path):
        print(f"{mode}: no recording", end="; ")
        continue
    frames = [tuple(map(float, line.split())) for line in open(path).read().splitlines() if line]
    start_offset = frames[0][1]
    moving = [frame for frame in frames if frame[1] != start_offset]
    if not moving:
        print(f"{mode}: never moved", end="; ")
        continue
    began = moving[0][0]
    marks = []
    for at, offset in frames:
        if at >= began + len(marks) * 0.5 - 1e-9:
            marks.append(f"{at - began:.1f}s/{offset - start_offset:.0f}")
    print(mode + ": " + " ".join(marks), end="; ")
print()
PY
