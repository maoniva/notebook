#!/bin/bash
# The keyboard's space bar held and dragged so that the floating caret comes near the bottom of the text shown, above
# the keyboard, and then the top, below the status bar, and held there for S20_HOLD seconds with a finger that is never
# still: it moves a point down and back every 0.1 s, as a resting finger on a phone does. It runs in UITextView and in
# the app, in the middle of long-note.txt, with the caret placed by a tap 480 points from the top of the screen, or
# 150 (docs/research/ios-space-bar-caret.md, "At the edges"). Run it on a library made by
# `generate-library --text long-note.txt`, with SCENARIO_NOTE set to long-note.txt and
# SCENARIO_REFERENCE_ABOVE_KEYBOARD=1. Every refresh is recorded into <mode>-scrolled-recording.txt in each edge's
# folder. The last line gives, for each edge and mode, how far the text scrolled in the first second and in all, and
# how far from the top of the screen the caret was left at the last refresh, after the finger lifted: on screen,
# between the status bar and the keyboard, when the selection stayed where the person took it.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
hold="${S20_HOLD:-4}"
for edge in bottom top; do
  if [ "$edge" = bottom ]; then at=480; path="0,80"; else at=150; path="0,-110"; fi
  bash "$here/run-scenario.sh" "s20-space-bar-edges-$edge" \
    show:middle sleep:1 "tap:30,$at" sleep:1 shot:before \
    "bgshot:$(python3 -I -c "print(2.8 + $hold / 2)"),$SCENARIO_RESULTS/s20-space-bar-edges-$edge/{mode}-held.png" \
    "record:$((${hold%.*} + 5))" "spaceglide:1.0,0.8,$hold,1,0.1,$path" sleep:1.5 shot:after dump:after \
    >/dev/null || true
done
python3 -I - "$SCENARIO_RESULTS" <<'PY'
import os, sys
results = sys.argv[1]
for edge in ("bottom", "top"):
    out = os.path.join(results, f"s20-space-bar-edges-{edge}")
    for mode in ("ref", "app"):
        path = os.path.join(out, f"{mode}-scrolled-recording.txt")
        if not os.path.exists(path):
            print(f"{edge} {mode}: no recording", end="; ")
            continue
        frames = [line.split() for line in open(path).read().splitlines() if line]
        times = [float(fields[0]) for fields in frames]
        offsets = [float(fields[1]) for fields in frames]
        moved = [index for index, offset in enumerate(offsets) if abs(offset - offsets[0]) > 0.4]
        first_second = 0.0
        if moved:
            start = times[moved[0]]
            within = [offsets[index] for index in range(len(frames)) if times[index] <= start + 1.0]
            first_second = abs(within[-1] - offsets[0])
        last = frames[-1][5] if len(frames[-1]) > 5 else "-"
        carets = [tuple(map(float, caret.split(",")[:4])) for caret in last.split(";")] if last != "-" else []
        shown = [caret for caret in carets if caret[3] > 0.5]
        place = f"{shown[0][1]:.0f}" if shown else "nowhere"
        print(f"{edge} {mode}: scrolled {first_second:.0f} in the first second, {abs(offsets[-1] - offsets[0]):.0f} "
              f"in all, caret left at y {place}", end="; ")
print()
PY
