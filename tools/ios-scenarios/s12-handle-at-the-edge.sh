#!/bin/bash
# A selection handle dragged to the bottom of the text shown above the keyboard and held there, in UITextView and in
# the app, to see who scrolls and how fast (docs/research/edge-scrolling.md). A double tap selects the first word,
# "Line", and its end handle is dragged from the end of the word, offset 4, straight down to S12_TO_Y points from the
# top of the screen, and held there for S12_HOLD seconds. Where the view was scrolled to is read every half second
# from the start of the drag, each reading with the time it was taken, into <mode>-scrolled-<n>.txt. It runs on a
# library made by `generate-library --text long-note.txt`, with SCENARIO_NOTE set to long-note.txt for the reference,
# and the last line gives each reading as seconds and points scrolled, for each mode.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s12-handle-at-the-edge${S12_RUN:+-$S12_RUN}"
out="$SCENARIO_RESULTS/$name"
hold="${S12_HOLD:-6}"
readings=()
for index in $(seq 0 $((${hold%.*} * 2 + 4))); do
  readings+=("bgscrolled:$(python3 -I -c "print($index * 0.5)"),$index")
done
bash "$here/run-scenario.sh" "$name" \
  show:start sleep:1 "at:2:dtap" sleep:1.5 shot:word dump:word \
  "bgshot:4,$out/held.png" \
  "${readings[@]}" "dragtoy:4:${S12_TO_Y:-560}:0.3,0.5,$hold" sleep:1 shot:let-go dump:let-go \
  >/dev/null || true
python3 -I - "$out" <<'PY'
import glob, os, sys
out = sys.argv[1]
for mode in ("ref", "app"):
    readings = []
    for path in glob.glob(os.path.join(out, f"{mode}-scrolled-*.txt")):
        offset, _, at = open(path).read().split(",")
        readings.append((float(at), float(offset)))
    readings.sort()
    if not readings:
        print(f"{mode}: no readings", end="; ")
        continue
    start_at, start_offset = readings[0]
    print(mode + ": " + " ".join(f"{at - start_at:.2f}s/{offset - start_offset:.0f}" for at, offset in readings), end="; ")
print()
PY
