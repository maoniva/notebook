#!/bin/bash
# The note list pulled past its start and let go, then past its end and let go, bounces back in its own scroll view
# and eases into its resting place at each of the app's ends, with no jump at the end of the bounce (#512). The notes
# sidebar is opened with a pan from the left edge, with the keyboard down; two flicks down take the list to its start
# before the first pull, and two flicks up take it to its end before the second. Where the note list's scroll view is
# scrolled to is recorded at each refresh of the screen through all of it, after the reading's "|" as
# "note list=<offset>", into app-scrolled-recording.txt. Only the app runs it, on a library longer than the list:
# one made by `generate-library` with `--text note.txt` given 16 times, 16 notes.
#
# The list is at rest where its offset holds for 6 refreshes. For each move between two rests the last lines give
# where it came to rest, how far past that rest it went, and the largest of its last 3 steps into the rest. The last
# line says whether the list rested at its start, 0, after going past it, and at its end, the greatest rest recorded,
# after going past that, and whether every move's last 3 steps into its rest were a point or less each.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s23-note-list-bounce"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 \
  "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 shot:opened record:24 \
  "drag:0.02,0.1,0,200,300,200,700" sleep:2.5 "drag:0.02,0.1,0,200,300,200,700" sleep:3 \
  "drag:0.05,0.3,0,200,350,200,550" sleep:3 shot:after-pull-down \
  "drag:0.02,0.1,0,200,700,200,300" sleep:2.5 "drag:0.02,0.1,0,200,700,200,300" sleep:3 \
  "drag:0.05,0.3,0,200,550,200,350" sleep:7 shot:after-pull-up >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, sys
REST_REFRESHES = 6
LAST_STEPS = 3
out = sys.argv[1]
offsets = []
for line in open(os.path.join(out, "app-scrolled-recording.txt")).read().splitlines():
    found = re.search(r"note list=(-?[0-9.]+)", line.rpartition("|")[2])
    if found:
        offsets.append(float(found.group(1)))
if not offsets:
    raise SystemExit("no offset of the note list was recorded: was the notes sidebar open?")
at_rest = [
    index >= REST_REFRESHES - 1 and len(set(offsets[index - REST_REFRESHES + 1 : index + 1])) == 1
    for index in range(len(offsets))
]
moves = []
moving_from = None
for index, rested in enumerate(at_rest):
    if not rested and moving_from is None and index > 0 and at_rest[index - 1]:
        moving_from = index
    if rested and moving_from is not None:
        start_of_rest = index - REST_REFRESHES + 1
        moves.append(offsets[moving_from - 1 : start_of_rest + 1])
        moving_from = None
end_offset = max((move[-1] for move in moves), default=0.0)
bounced_at_start = bounced_at_end = False
small_last_steps = True
for move in moves:
    rest = move[-1]
    came_back_down = max(move) > move[0]
    past = min(move) - rest if rest == 0.0 else (max(move) - rest if came_back_down else 0.0)
    last_step = max(abs(after - before) for before, after in zip(move[-LAST_STEPS - 1 :], move[-LAST_STEPS:]))
    small_last_steps &= last_step <= 1.0
    bounced_at_start |= rest == 0.0 and past < 0.0
    bounced_at_end |= rest == end_offset > 0.0 and past > 0.0
    print(f"rests at {rest:.3f}, {past:+.3f} past it; largest of the last steps {last_step:.3f}")
expected = bounced_at_start and bounced_at_end and small_last_steps
print("ALL AS EXPECTED" if expected else "NOT AS EXPECTED")
PY
