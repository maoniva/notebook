#!/bin/bash
# A flick up the note, in UITextView and in the app, left to slow down to a stop, to compare how the text moves as
# the momentum slows (docs/research/iphone-scroll-smoothness.md). Where the view was scrolled to is recorded at each
# refresh of the screen from just before the flick, each with its time, into <mode>-scrolled-recording.txt, and the
# simulator's screen is recorded to <mode>.mp4 beside it. It runs on a library made by `generate-library --text
# long-note.txt`, with SCENARIO_NOTE set to long-note.txt for the reference. S15_FLICK gives the flick as hid.sh's
# drag: the seconds held before it moves, the seconds it moves for, the seconds held after, and where it goes from and
# to. The last lines give, for each mode, how far the view moved at each refresh through the last second it moved.
# With SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1 and SCENARIO_STDERR set, the app's frame log is kept too.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s15-momentum-tail${S15_RUN:+-$S15_RUN}"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
for mode in ${SCENARIO_MODES:-ref app}; do
  xcrun simctl io "$SCENARIO_UDID" recordVideo --codec h264 --force "$out/$mode.mp4" >/dev/null 2>&1 &
  video=$!
  sleep 1
  bash "$here/drive.sh" "$out" "$mode" show:start sleep:1 record:7 \
    "drag:${S15_FLICK:-0.05,0.08,0,200,330,200,130}" sleep:7 shot:stopped >/dev/null || true
  kill -INT "$video"
  wait "$video" || true
done
python3 -I - "$out" <<'PY'
import os, sys
out = sys.argv[1]
for mode in ("ref", "app"):
    path = os.path.join(out, f"{mode}-scrolled-recording.txt")
    if not os.path.exists(path):
        print(f"{mode}: no recording")
        continue
    frames = [tuple(map(float, line.split()[:2])) for line in open(path).read().splitlines() if line]
    steps = [(at, offset - before) for (_, before), (at, offset) in zip(frames, frames[1:])]
    moving = [index for index, (_, step) in enumerate(steps) if step != 0]
    if not moving:
        print(f"{mode}: never moved")
        continue
    last = steps[moving[-1]][0]
    tail = [step for at, step in steps[: moving[-1] + 1] if at > last - 1.0]
    print(f"{mode}: moved {frames[-1][1] - frames[0][1]:.3f} points; the last second, per refresh: "
          + " ".join(f"{step:.3f}" for step in tail))
PY
