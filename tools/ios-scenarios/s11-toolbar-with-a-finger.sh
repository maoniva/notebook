#!/bin/bash
# The toolbar shows and hides with UIKit's own gestures as it does with a finger in the scripts: a first tap that places
# the caret shows nothing, a tap on the caret in place shows the toolbar and another hides it, a double tap on a word
# shows it, a tap elsewhere on the text hides it, and so does typing. A tap on the paper above the note, while the
# keyboard is up, puts the caret at the note's start and counts as a tap on the text there: it hides the toolbar
# shown over a word, and a second such tap, with the caret already at the start, shows it (`docs/design/toolbar.md`). Whether the toolbar is drawn is read from what lies down the middle of the screen, where a
# shown toolbar is a run of its own. Only the app runs it, on a library made by `generate-library --text
# short-note.txt`, whose first line is "The first line of a short note." and whose second starts "A second line" at 32.
# The taps are a second apart, so that none is taken as a double tap. The last line says whether every check is as
# expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s11-toolbar-with-a-finger"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s11-toolbar-with-a-finger \
  show:start sleep:1 \
  "at:10:tap" sleep:1.5 kinds:first-tap dump:first-tap \
  "at:10:tap" sleep:1.5 kinds:tap-on-caret dump:tap-on-caret \
  "at:10:tap" sleep:1.5 kinds:tap-on-caret-again dump:tap-on-caret-again \
  "at:36:dtap" sleep:1.5 kinds:word dump:word \
  "at:20:tap" sleep:1.5 kinds:tap-elsewhere dump:tap-elsewhere \
  "at:36:dtap" sleep:1.5 kinds:word-again \
  "on:Background:0:tap" sleep:1.5 kinds:tap-on-paper dump:tap-on-paper \
  "on:Background:0:tap" sleep:1.5 kinds:tap-on-paper-again dump:tap-on-paper-again \
  "at:36:dtap" sleep:1.5 kinds:word-before-typing \
  "soft:x" sleep:1.5 kinds:typed dump:typed \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def toolbar_shown(name):
    lines = open(os.path.join(out, f"app-kinds-{name}.txt")).read().split()
    return any(line.split(",")[0] == "Toolbar" for line in lines)
def selection(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))["selection"]
def text(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))["text"]
checks = [
    ("a first tap shows no toolbar", not toolbar_shown("first-tap"), selection("first-tap")),
    ("a first tap places a caret", selection("first-tap")[0] == selection("first-tap")[1], selection("first-tap")),
    ("a tap on the caret in place shows the toolbar", toolbar_shown("tap-on-caret"), selection("tap-on-caret")),
    ("another tap on the caret hides it", not toolbar_shown("tap-on-caret-again"), selection("tap-on-caret-again")),
    ("the caret stays in place", selection("tap-on-caret-again") == selection("first-tap"), selection("tap-on-caret-again")),
    ("a double tap selects the word", selection("word") == [34, 40], selection("word")),
    ("a selected word shows the toolbar", toolbar_shown("word"), selection("word")),
    ("a tap elsewhere hides it", not toolbar_shown("tap-elsewhere"), selection("tap-elsewhere")),
    ("the word shows the toolbar again", toolbar_shown("word-again"), None),
    ("a tap on the paper above the note puts the caret at its start", selection("tap-on-paper") == [0, 0], selection("tap-on-paper")),
    ("a tap on the paper above the note that moves the caret hides the toolbar", not toolbar_shown("tap-on-paper"), selection("tap-on-paper")),
    ("another, with the caret at the start, shows it", toolbar_shown("tap-on-paper-again"), selection("tap-on-paper-again")),
    ("the word shows it before typing", toolbar_shown("word-before-typing"), None),
    ("typing hides it", not toolbar_shown("typed"), selection("typed")),
    ("typing replaced the word", "A x line" in text("typed"), text("typed")[:80]),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
