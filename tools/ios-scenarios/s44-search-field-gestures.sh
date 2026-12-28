#!/bin/bash
# In the search field a tap places the caret, a double tap selects a word, a drag of a selection handle moves that end
# alone, the clear button empties it, Close Search ends the search and a tap on the second row goes to its note, with
# the notebook at its top and with it scrolled to its middle (#1010). A search is also ended with its hits scrolled. The
# places are those of an iPhone 17 Pro: Search at 39,803, the clear button at 312,531 and Close Search at 364,532 over
# the keyboard and 364,803 without it. Only the app runs it, on a library whose notes are more than the list shows and
# hold "Rust Proto": one made by `generate-library` with `--text note.txt` given 40 times, 40 notes. The last line says
# whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s44-search-field-gestures"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
search=("tap:39,803" sleep:1.5)
word=("placeat:2:dtap" sleep:1.5)
use_the_field() {
  local open_sidebar="drag:0.05,0.4,0.2,10,450,330,450"
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$1" app sleep:1 "show:$2" sleep:1 \
    "$open_sidebar" sleep:2 scrolled:opened \
    "${search[@]}" "soft:rust pro" sleep:1.5 dump:typed shot:typed \
    "placeat:1:tap" sleep:1.5 dump:tapped \
    "${word[@]}" dump:word shot:word \
    "handledrag:end:4:0,16:0.1,0.35,0.1:-14,0" shot:end \
    "placeat:7:tap" sleep:1.5 "${word[@]}" \
    "handledrag:start:0:0,-16:0.1,0.35,0.1:14,0" shot:start \
    "tap:312,531" sleep:1.5 dump:cleared \
    keyson:searching "tap:364,532" sleep:2 keyson:closed kinds:closed shot:closed \
    "${search[@]}" "soft:rust" sleep:1.5 "timeddrag:0.1,1,0.5,200,450,200,200" sleep:1.5 scrolled:hits shot:hits \
    "tap:364,803" sleep:2 scrolled:closed-hits shot:closed-hits \
    "${search[@]}" "soft:rust" sleep:1.5 scrolled:before-row "tap:200,220" sleep:2.5 scrolled:row kinds:row shot:row \
    "$open_sidebar" sleep:2 "${search[@]}" >/dev/null
}
use_the_field top start
use_the_field scrolled middle
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, re, sys
KEYS_OF_NO_KEYBOARD = 20
out = sys.argv[1]
ok = True


def read(run, name):
    return open(os.path.join(out, run, f"app-{name}")).read()


def field(run, moment):
    state = json.loads(read(run, f"{moment}.json"))
    return state["text"], state["selection"]


def notebook_offset(run, moment):
    return float(read(run, f"scrolled-{moment}.txt").split(",")[0])


def note_list_offset(run, moment):
    reading = read(run, f"scrolled-{moment}.txt")
    note_list = re.search(r"note list=(-?[0-9.]+)", reading)
    if note_list is None:
        sys.exit(f"{run}: no note list in the scrollers read at {moment}: {reading}")
    return float(note_list.group(1))


def kinds(run, moment):
    return {line.split(",")[0] for line in read(run, f"kinds-{moment}.txt").split()}


def keyboard_up(run, moment):
    return len(json.loads(read(run, f"keys-{moment}.txt"))) > KEYS_OF_NO_KEYBOARD


def check(run, what, good, seen):
    global ok
    ok &= good
    print(f"{'pass' if good else 'FAIL'}: {run}: {what} ({seen})")


for run in ("top", "scrolled"):
    notebook, note_list = notebook_offset(run, "opened"), note_list_offset(run, "opened")
    check(run, "the notebook is where the run wants it", (notebook > 1000) == (run == "scrolled"), notebook)
    for moment, what, expected in (
        ("typed", "the typed text is the field's, the caret after it", [8, 8]),
        ("tapped", "a tap in the first word moves the caret to its start", [0, 0]),
        ("word", "a double tap selects the word", [0, 4]),
        ("end-after", "the end's handle moves the end alone", [0, 2]),
        ("start-before", "a double tap selects the word again", [0, 4]),
        ("start-after", "the start's handle moves the start alone", [2, 4]),
    ):
        check(run, what, field(run, moment) == ("rust pro", expected), field(run, moment))
    check(run, "the clear button empties the field", field(run, "cleared") == ("", [0, 0]), field(run, "cleared"))
    drags = [f"{end}-{when}" for end in ("end", "start") for when in ("before", "after")]
    still = [(notebook_offset(run, moment), note_list_offset(run, moment)) for moment in drags]
    check(run, "no drag of a handle scrolls the notebook or the note list", len(set(still)) == 1, still)
    keys = keyboard_up(run, "searching"), keyboard_up(run, "closed")
    check(run, "Close Search lowers the keyboard", keys == (True, False), keys)
    searched = kinds(run, "end-before"), kinds(run, "closed")
    check(run, "Close Search takes the search field away", "Text" in searched[0] and searched[1] == {"Control"}, searched)
    hits, closed = note_list_offset(run, "hits"), note_list_offset(run, "closed-hits")
    check(run, "Close Search over scrolled hits puts the note list back", hits != note_list == closed,
          f"{note_list} to {hits} to {closed}")
    before, after = notebook_offset(run, "before-row"), notebook_offset(run, "row")
    shown = kinds(run, "row")
    check(run, "a tap on a row goes to its note", before != after and "Text" in shown and "Control" not in shown,
          f"{before} to {after}, {shown}")
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
