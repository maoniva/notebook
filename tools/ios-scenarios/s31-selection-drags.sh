#!/bin/bash
# A finger that drags a selection handle does nothing else: no pane moves, the notebook does not scroll and the keyboard
# stays. Only the app runs it, on a library made by `generate-library --text long-note.txt`. Each handle of a word
# selected on line 5 is dragged sideways and downwards, taken by its knob, and by its reach beside the line
# (docs/research/ios-selection-handles.md). Then the start's handle is taken above the note's first line and beside the
# list marker typed there, and the caret and the loupe of a long press are dragged too. A finger on the paper away from
# both handles still scrolls the notebook and still moves the panes. Between the two, the end's handle is dragged to the
# keyboard's edge and held there, which scrolls the notebook though its own pan was let go of. For each drag the
# selection, how far the notebook is scrolled, what lies down the middle of the screen and the keys on it are read
# before and after. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s31-selection-drags"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
line=$((4 * 81))
start=$((line + 19))
end=$((line + 23))
word=("placeat:$((line + 2 * 81 + 60)):tap" sleep:1 "placeat:$((line + 21)):dtap" sleep:1.2)
bash "$here/drive.sh" "$out" app show:start sleep:1 \
  "${word[@]}" "handledrag:end-sideways:$end:0,16:0.1,0.35,0.1:60,0" \
  "${word[@]}" "handledrag:end-sideways-quick:$end:14,0:0.02,0.1,0:150,0" \
  "${word[@]}" "handledrag:end-down:$end:0,16:0.1,0.35,0.1:0,80" shot:end-down \
  "handledrag:start-down:$start:0,-16:0.1,0.35,0.1:0,90" \
  "${word[@]}" "handledrag:start-sideways:$start:0,-16:0.1,0.35,0.1:-60,0" \
  "placeat:0:tap" sleep:1 "soft:- " sleep:1 "placeat:6:dtap" sleep:1.2 \
  "handledrag:start-above-the-first-line:5:0,-22:0.1,0.35,0.1:-30,0" shot:first-line \
  "handledrag:start-beside-the-list-marker:0:-14,0:0.1,0.35,0.1:30,0" \
  "placeat:$((line + 21)):tap" sleep:1 "handledrag:caret-sideways:$((line + 21)):0,0:0.1,0.5,0.1:60,0" \
  "handledrag:long-press-sideways:$((line + 40)):0,0:0.8,0.35,0.1:-150,0" \
  "handledrag:long-press-down:$((line + 21)):0,0:0.8,0.35,0.1:0,80" \
  "${word[@]}" \
  "handledrag:paper-up:$end:100,60:0.02,0.2,0.1:0,-120" \
  show:start sleep:1 "${word[@]}" scrolled:edge-before "dragtoy:$end:600:0.3,0.5,3" sleep:2 scrolled:edge-after \
  show:start sleep:1 "${word[@]}" \
  "handledrag:paper-sideways:$end:100,60:0.02,0.2,0.1:-150,0" >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def read(name):
    return open(os.path.join(out, name)).read()
def stand(drag, when):
    state = json.loads(read(f"app-{drag}-{when}.json"))
    selection = state["selection"]
    selected = state["text"].encode("utf-16-le")[selection[0] * 2:selection[1] * 2].decode("utf-16-le")
    scrolled = float(read(f"app-scrolled-{drag}-{when}.txt").split(",")[0])
    kinds = [line.split(",")[0] for line in read(f"app-kinds-{drag}-{when}.txt").split()]
    return selection, scrolled, set(kinds) == {"Control"}, selected
def keyboard_up(drag):
    return len(json.loads(read(f"app-keys-{drag}.txt"))) > 20
ok = True
def check(drag, what, good, seen):
    global ok
    ok &= good
    print(f"{'pass' if good else 'FAIL'}: {drag}: {what} ({seen})")
dragged = {"end-sideways": 1, "end-sideways-quick": 1, "end-down": 1, "start-down": 0, "start-sideways": 0,
           "start-above-the-first-line": 0, "start-beside-the-list-marker": 0}
for drag, moved_end in dragged.items():
    (before, scrolled, _, _), (after, scrolled_to, pane_moved, _) = stand(drag, "before"), stand(drag, "after")
    kept_end = 1 - moved_end
    check(drag, "the handle's end moved and the other stayed",
          before[moved_end] != after[moved_end] and before[kept_end] == after[kept_end], f"{before} to {after}")
    check(drag, "nothing scrolled, no pane moved and the keyboard stayed",
          scrolled == scrolled_to and not pane_moved and keyboard_up(drag), f"{scrolled} to {scrolled_to}")
for drag in ("caret-sideways", "long-press-sideways", "long-press-down"):
    (before, scrolled, _, _), (after, scrolled_to, pane_moved, _) = stand(drag, "before"), stand(drag, "after")
    check(drag, "the selection moved", before != after, f"{before} to {after}")
    check(drag, "nothing scrolled, no pane moved and the keyboard stayed",
          scrolled == scrolled_to and not pane_moved and keyboard_up(drag), f"{scrolled} to {scrolled_to}")
(_, scrolled, _, before), (_, scrolled_to, _, after) = stand("paper-up", "before"), stand("paper-up", "after")
check("paper-up", "the notebook scrolled and the selection stayed", scrolled_to > scrolled + 50 and before == after,
      f"{scrolled} to {scrolled_to}, {before!r} to {after!r}")
scrolled, scrolled_to = (float(read(f"app-scrolled-edge-{when}.txt").split(",")[0]) for when in ("before", "after"))
check("end-to-the-edge", "the notebook scrolled", scrolled_to > scrolled + 50, f"{scrolled} to {scrolled_to}")
check("paper-sideways", "the info sidebar came in", not keyboard_up("paper-sideways"), "keys on the screen")
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
