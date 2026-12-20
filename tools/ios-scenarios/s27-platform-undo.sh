#!/bin/bash
# The platform's own ways to undo reach the app's undo steps. Two words are typed as two steps; Command-Z takes back
# one step and Shift-Command-Z makes it again; a shake asks, and its Undo takes back the last step. Only the app runs
# it, on a library made by `generate-library --text short-note.txt`. The last line says whether every check is as
# expected. asked.png, the question a shake asks, is for looking at. The simulator's SpringBoard starts afresh first:
# after an earlier run of this scenario the simulator delivers no key pressed with Command, not to UITextView either.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s27-platform-undo"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
xcrun simctl spawn "$SCENARIO_UDID" launchctl kickstart -k user/foreground/com.apple.SpringBoard
sleep 15
bash "$here/drive.sh" "$out" app select:0 shake shot:nothing-to-undo \
  "hw:alpha " sleep:1 "hw:beta " sleep:1 dump:typed \
  chord:cmd+z sleep:1 dump:command-z \
  chord:shift+cmd+z sleep:1 dump:shift-command-z \
  shake shot:asked button:Undo sleep:1.5 shot:shaken dump:shaken \
  chord:cmd+z sleep:1 dump:all-undone >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def start(name):
    text = json.load(open(os.path.join(out, f"app-{name}.json")))["text"]
    return text[:text.index("he first line") - 1].lower()
expected = [
    ("both words are typed", "typed", "alpha beta "),
    ("one Command-Z takes back one step", "command-z", "alpha "),
    ("Shift-Command-Z makes it again", "shift-command-z", "alpha beta "),
    ("a shake's Undo takes back the last step", "shaken", "alpha "),
    ("Command-Z takes back the first step", "all-undone", ""),
]
passed = [start(name) == text for _, name, text in expected]
for (check, name, _), good in zip(expected, passed):
    print(f"{'pass' if good else 'FAIL'}: {check} ({start(name)!r})")
print("ALL AS EXPECTED" if all(passed) else "NOT AS EXPECTED")
PY
