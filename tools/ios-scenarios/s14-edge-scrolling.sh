#!/bin/bash
# A selection handle dragged to a height near the top or the bottom of the screen and held there, in UITextView and
# in the app, to compare how fast each scrolls (docs/research/edge-scrolling.md, "Finger depths at both edges").
#
# S14_EDGE=bottom drags the end handle of the first word, "Line", from the start of the note straight down to S14_Y
# points from the top of the screen; S14_EDGE=top first shows the text 24,219 code units in, line 300 in UITextView,
# with its caret 450 points down, selects the word there and drags the start handle straight up to S14_Y. Either
# reaches S14_Y in half a second and holds there S14_HOLD seconds, still, or with S14_JITTER set, moving that many
# points down and back every S14_PERIOD seconds as a resting finger does. Each refresh of the screen is recorded with
# its time, the offset, the selection and the text shown 120 points down (scenario_hooks.rs), into
# <mode>-scrolled-recording.txt. It runs on a library made by `generate-library --text long-note.txt`, with
# SCENARIO_NOTE set to long-note.txt for the reference, whose lines are 81 code units each. The last line gives, for
# each mode, how far its view moved each half second from the first refresh at which it moved, in points and in lines
# of the note, then its speed over the hold in lines a second. The lines are read only for UITextView: the app's text
# input holds a stretch of the notebook, so its count stays near 0. With SCENARIO_REFERENCE_ABOVE_KEYBOARD set,
# UITextView ends at the top of the keyboard rather than under it.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
edge="${S14_EDGE:-bottom}"
y="${S14_Y:-870}"
hold="${S14_HOLD:-5}"
name="s14-edge-scrolling-$edge-$y${S14_RUN:+-$S14_RUN}"
out="$SCENARIO_RESULTS/$name"
hold_step="holdaty:4:$y:0.5:$hold:${S14_JITTER:-0}:${S14_PERIOD:-0.1}"
if [ "$edge" = top ]; then
  line_start=$((299 * 81))
  setup=("showat:$line_start,450" "placeat:$((line_start + 2)):dtap" sleep:1.5 shot:word)
  hold_step="holdaty:$line_start:$y:0.5:$hold:${S14_JITTER:-0}:${S14_PERIOD:-0.1}"
else
  setup=(show:start sleep:1 "at:2:dtap" sleep:1.5 shot:word)
fi
bash "$here/run-scenario.sh" "$name" \
  "${setup[@]}" "bgshot:3,$out/held.png" "record:$((${hold%.*} + 3))" "$hold_step" sleep:2 dump:let-go \
  >/dev/null || true
python3 -I - "$out" "$hold" <<'PY'
import os, sys
out, hold = sys.argv[1], float(sys.argv[2])
LINE_UNITS = 81
for mode in ("ref", "app"):
    path = os.path.join(out, f"{mode}-scrolled-recording.txt")
    if not os.path.exists(path):
        print(f"{mode}: no recording", end="; ")
        continue
    frames = []
    for line in open(path).read().splitlines():
        fields = line.split()
        if len(fields) >= 5 and fields[4] != "-":
            frames.append((float(fields[0]), float(fields[1]), int(fields[4]) // LINE_UNITS))
    if not frames:
        print(f"{mode}: nothing read", end="; ")
        continue
    start_offset, start_line = frames[0][1], frames[0][2]
    moving = [frame for frame in frames if frame[1] != start_offset]
    if not moving:
        print(f"{mode}: never moved", end="; ")
        continue
    began = moving[0][0]
    marks = []
    for at, offset, line in frames:
        if at >= began + len(marks) * 0.5 - 1e-9:
            marks.append(f"{at - began:.1f}s/{offset - start_offset:+.0f}pt/{line - start_line:+d}ln")
    last_at, _, last_line = frames[-1]
    held = min(last_at - began, hold)
    within = [frame for frame in frames if frame[0] <= began + held]
    speed = abs(within[-1][2] - start_line) / held if held > 0 else 0
    print(f"{mode}: " + " ".join(marks) + f" ({speed:.1f} lines a second over {held:.1f}s)", end="; ")
print()
PY
