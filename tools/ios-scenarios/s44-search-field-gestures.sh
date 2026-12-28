#!/bin/bash
# In the search field a tap places the caret, a double tap selects a word, a drag of a selection handle moves that end
# alone, Close Search ends the search and a tap on a row goes to its note, with the notebook at its top and with it
# scrolled to its middle (#1010). A search is also ended with its hits scrolled. The places are those of an iPhone 17
# Pro: Search at 39,803, and Close Search at 364,532 over the keyboard and 364,803 without it. Only the app runs it, on
# a library whose notes are more than the list shows and hold "Rust Proto": one made by `generate-library` with
# `--text note.txt` given 40 times, 40 notes. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s44-search-field-gestures"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
search=("tap:39,803" sleep:1.5)
word=("placeat:2:dtap" sleep:1.5)
use_the_field() {
  SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$1" app sleep:1 "show:$2" sleep:1 \
    "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 scrolled:opened \
    "${search[@]}" "soft:rust pro" sleep:1.5 dump:typed shot:typed \
    "placeat:1:tap" sleep:1.5 dump:tapped \
    "${word[@]}" dump:word shot:word \
    "handledrag:end:4:0,16:0.1,0.35,0.1:-14,0" shot:end \
    "placeat:7:tap" sleep:1.5 "${word[@]}" \
    "handledrag:start:0:0,-16:0.1,0.35,0.1:14,0" shot:start \
    keyson:searching "tap:364,532" sleep:2 keyson:closed shot:closed \
    "${search[@]}" "soft:rust" sleep:1.5 "timeddrag:0.1,1,0.5,200,450,200,200" sleep:1.5 scrolled:hits shot:hits \
    "tap:364,803" sleep:2 scrolled:closed-hits shot:closed-hits \
    "${search[@]}" "soft:rust" sleep:1.5 kinds:list "tap:200,300" sleep:2.5 kinds:row shot:row >/dev/null
}
use_the_field top start
use_the_field scrolled middle
