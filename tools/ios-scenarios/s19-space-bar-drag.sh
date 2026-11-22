#!/bin/bash
# The keyboard's space bar pressed, held a second and dragged 120 points right over two seconds and 40 down, in
# UITextView and in the app, with the caret at the start of note.txt (docs/research/ios-space-bar-caret.md). Every
# caret view on screen is recorded at each refresh of the screen from just before the press, with its place in the
# window and its opacity, into <mode>-scrolled-recording.txt. The last line gives, for each mode, how many places the
# caret that shows (opacity over a half) took while the finger moved, the largest step it made between two refreshes,
# and how many caret views showed at once at most. A caret that moves under the finger takes many places in small
# steps; one that jumps between characters takes few, in steps as wide as a character. Before the drag a tap on the
# caret shows the edit menu, or the app's toolbar, in <mode>-menu.png, and <mode>-moving.png shows whether it hid
# while the finger moved. It also gives the colour the caret left in the text was filled with while it showed as a
# ghost, opaque beside the floating caret, as red/green/blue/alpha, and how long that ghost took to fade in from
# faded to opaque.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s19-space-bar-drag"
out="$SCENARIO_RESULTS/$name"
bash "$here/run-scenario.sh" "$name" \
  select:0 sleep:1 shot:before dump:before placeat:0:tap sleep:1.5 shot:menu "bgshot:3.5,$out/{mode}-moving.png" \
  record:9 "spacedrag:1.0,2,0.6,120,0,120,40" sleep:1 shot:after dump:after \
  >/dev/null || true
python3 -I - "$out" <<'PY'
import os, sys
out = sys.argv[1]
for mode in ("ref", "app"):
    path = os.path.join(out, f"{mode}-scrolled-recording.txt")
    if not os.path.exists(path):
        print(f"{mode}: no recording", end="; ")
        continue
    shown_x, most_at_once, usual_fill, ghost_fills = [], 0, None, set()
    faded_at, fade_took, faded_before = None, None, False
    for line in open(path).read().splitlines():
        fields = line.split()
        if len(fields) < 6 or fields[5] == "-":
            continue
        at_s = float(fields[0])
        views = [caret.split(",") for caret in fields[5].split(";")]
        carets = [tuple(map(float, view[:4])) for view in views]
        shown = [caret for caret in carets if caret[3] > 0.5]
        most_at_once = max(most_at_once, len(carets))
        if shown:
            shown_x.append(max(caret[0] for caret in shown))
        if len(views) == 1 and usual_fill is None:
            usual_fill = views[0][5]
        if len(views) != 2:
            continue
        lower = min(float(view[3]) for view in views)
        if lower <= 0.02:
            faded_before, faded_at = True, at_s
        elif faded_before and lower > 0.99 and fade_took is None:
            fade_took = at_s - faded_at
        if lower > 0.99:
            ghost_fills.update(view[5] for view in views if view[5] not in (usual_fill, "none"))
    steps = [abs(b - a) for a, b in zip(shown_x, shown_x[1:]) if b != a]
    largest = max(steps, default=0.0)
    fade = f"{fade_took:.2f} s" if fade_took is not None else "none"
    print(f"{mode}: {len(steps) + 1} places, largest step {largest:.1f}, at most {most_at_once} caret views, "
          f"ghost {'/'.join(sorted(ghost_fills)) or 'none'} faded in over {fade}", end="; ")
print()
PY
