#!/bin/bash
# How the strip of sidebars settles after swipes at several speeds, the swipes the paged UIScrollView of
# docs/research/ios-paged-scroll-view/ was given: each goes from the notebook view towards the notes sidebar. Before it,
# three swipes near the screen's top bring the strip to the notebook view wherever the swipe before left it: two to the
# info sidebar, where the strip ends, and one back. The note list's left and right edges are recorded at each refresh of
# the screen, and every touch with its times. Only the app runs it, on the library of s23.
#
# The table gives for each swipe the finger's speed as it lifted, whether the sidebar opened, and how long after the
# lift the panes had gone 90% of the way that was left and were within half a point of rest. PANE_SETTLE_RUNS makes
# every swipe more than once, in a launch of its own each time, and SWIPE_NAMES makes only those it names.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
probe="$here/../../docs/research/ios-paged-scroll-view"
source "$probe/swipes.sh"
for run in $(seq "${PANE_SETTLE_RUNS:-1}"); do
  out="$SCENARIO_RESULTS/s34-pane-settle-$run"
  rm -rf "$out"
  mkdir -p "$out"
  echo "$swipe_names" > "$out/swipes.txt"
  steps=()
  count="$(echo "$swipe_names" | wc -w)"
  for name in $swipe_names; do
    steps+=("drag:0.02,0.15,0,330,128,30,128" wait:1.2 "drag:0.02,0.15,0,330,128,30,128" wait:1.2)
    steps+=("drag:0.02,0.15,0,30,128,330,128" wait:1.2 "$(swipe_drag "$name" 500 right)" wait:1.5)
  done
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 "record:$((count * 9 + 5))" "${steps[@]}" shot:after "sleep:$((count * 4 + 8))" >/dev/null
done
python3 -I "$probe/settle.py" app "$SCENARIO_RESULTS" | tee "$SCENARIO_RESULTS/s34-pane-settle.md"
