#!/bin/bash
# A finger at the top of a notebook drags the text down past its start and the keyboard away with it, and lets go. The
# note is short and had a line typed at its end with the keyboard up, so its margins were held and are given up once the
# keyboard is gone: the text stays under the finger while it drags, then eases to its new place as the scroll view
# bounces back, with no jump (#949). Only the app runs it, on a
# library made by `generate-library --text short-note.txt`.
#
# Where the note's first character is in the notebook view, its place on screen and how far the scroll view is scrolled
# together, is recorded at each refresh. It holds still until the finger lets go, which is when the scroll view no
# longer goes further past its start. The last line says whether the keyboard went, whether the place held still until
# then, whether it moved up after, whether no step of that move was more than the easing's largest at 60 refreshes a
# second, 19 parts in 100 of it, and a pixel for rounding, and whether the scroll view's last 3 steps back to its start
# were a point or less each: a change of its content's size must not end its bounce at once.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s30-keyboard-swiped-away-at-the-top"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
bash "$here/drive.sh" "$out" app "at:103:tap" sleep:1 "soft:\nmore" sleep:1 shot:typed \
  record:9 "drag:0.1,1.2,0.2,300,250,300,840" sleep:3 shot:let-go sleep:6 >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, sys
out = sys.argv[1]
places, offsets = [], []
for line in open(os.path.join(out, "app-scrolled-recording.txt")).read().splitlines():
    found = re.search(r"first character=(-?[0-9.]+)", line.rpartition("|")[2])
    if found:
        offsets.append(float(line.split()[1]))
        places.append(float(found.group(1)) + offsets[-1])
furthest = min(offsets)
let_go = max(index for index, offset in enumerate(offsets) if offset == furthest)
held = places[: let_go + 1]
moved = places[0] - places[-1]
steps = [before - after for before, after in zip(places, places[1:])]
largest = max(steps, key=abs)
back = [after - before for before, after in zip(offsets[let_go:], offsets[let_go + 1 :]) if after != before]
last_step = max(back[-3:])
print(f"pulled {-furthest:.1f} past the start; held from {min(held):.3f} to {max(held):.3f}; "
      f"moved up {moved:.3f}; largest step {largest:.3f}; largest of the last steps back {last_step:.3f}")
expected = (furthest < -20 and max(held) - min(held) < 0.5 and moved > 1 and offsets[-1] == 0 and last_step <= 1
            and all(-0.5 <= step <= moved * 0.19 + 1 for step in steps))
print("ALL AS EXPECTED" if expected else "NOT AS EXPECTED")
PY
