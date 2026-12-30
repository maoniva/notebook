#!/bin/bash
# Five minutes or more after the app was left it opens at a new note with the keyboard up, with no tap on the text, on a
# launch and on a return to the running app, and letters typed go into the new note. Only the app runs it, with the
# keyboard down at launch, on a library made by `generate-library --text short-note.txt`, of which it opens a copy that
# says it was last in use ten minutes ago. It then puts another app in front while the app's clock moves on by 301
# seconds. The last line says whether the keys were there to type on and the typed text is all each new note holds.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s38-opening-to-a-new-note-after-five-minutes-away"
out="$SCENARIO_RESULTS/$name"
mkdir -p "$SCENARIO_RESULTS"
left_library="$SCENARIO_RESULTS/$name.sqlite"
rm -f "$left_library"*
sqlite3 "$SCENARIO_LIBRARY" ".backup '$left_library'"
sqlite3 "$left_library" "INSERT OR REPLACE INTO saved_last_in_use (only_row, last_in_use) VALUES (1, (strftime('%s', 'now') - 600) * 1000)"
SCENARIO_LIBRARY="$left_library" SCENARIO_MODES=app SCENARIO_KEYBOARD_DOWN=1 bash "$here/run-scenario.sh" "$name" \
  shot:launched dump:launched \
  "soft:Eggs" sleep:1 shot:typed dump:typed \
  awayfor:301 shot:returned dump:returned \
  "soft:Jam" sleep:1 shot:typed-again dump:typed-again \
  >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def state(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
def holds(name, text):
    seen = state(name)
    at = seen["selection"][0]
    return seen["selection"] == [at, at] and at >= len(text) and seen["text"][:at].split("\n")[-1] == text and seen["text"][at:] == ""
checks = [
    ("the launch leaves the caret in a note with no text", holds("launched", ""), state("launched")),
    ("the typed letters are all of the new note's text", holds("typed", "Eggs"), state("typed")),
    ("the return leaves the caret in another note with no text", holds("returned", ""), state("returned")),
    ("the typed letters are all of that note's text", holds("typed-again", "Jam"), state("typed-again")),
]
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
