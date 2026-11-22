#!/bin/bash
# A tap on the paper above a note's first block or below its last, with the keyboard down as at launch, leaves that
# note being edited: the keyboard rises and letters typed on it go in at the note's start or its end. A tap on the
# note separator between two notes goes to the note above it. Each tap is a launch of its own, so the keyboard is
# down before it. Only the app runs it, on a library made by
# `generate-library --text short-note.txt --text second-short-note.txt`, as `s10-blank-paper` does: each short note's
# margins make it as tall as the screen, so the notebook's end shows the second note's top and bottom margins, and its
# middle, shown at the middle of the screen, is the separator. The last line says whether the typed letters are where
# each tap put the caret, whatever case the keyboard gave them: after a full stop with no space it types them in
# lower case. Each launch leaves the keyboard down (SCENARIO_KEYBOARD_DOWN), since the tap that launching otherwise
# makes on the top of the screen is itself a tap beside a note.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
for place in "above:show:end:on:Background:0:tap" "below:show:end:on:Background:-1:tap" \
  "separator:show:middle:on:Middle:0:tap"; do
  IFS=: read -r name show at on kind index gesture <<<"$place"
  SCENARIO_KEYBOARD_DOWN=1 SCENARIO_MODES=app bash "$here/run-scenario.sh" "s17-tap-beside-a-note-$name" \
    "$show:$at" sleep:1 shot:before dump:before \
    "$on:$kind:$index:$gesture" sleep:1.5 shot:tapped dump:tapped \
    "soft:Eggs" sleep:1 shot:typed dump:typed \
    >/dev/null
done
python3 -I - "$SCENARIO_RESULTS" <<'PY' | tee "$SCENARIO_RESULTS/s17-tap-beside-a-note-checks.txt"
import json, os, sys
results = sys.argv[1]
def state(name, step):
    return json.load(open(os.path.join(results, f"s17-tap-beside-a-note-{name}", f"app-{step}.json")))
checks = []
for name, before_word, after_word in (
    ("above", "", "A second note"),
    ("below", "It has two lines.", ""),
    ("separator", "ends the note.", ""),
):
    typed = state(name, "typed")
    head = typed["selection"][1]
    text = typed["text"]
    before, after = text[:head], text[head:]
    before, after = before.lower(), after.lower()
    starts_a_line = before == "eggs" or before.endswith("\neggs")
    ends_a_line = after == "" or after.startswith("\n")
    if before_word:
        in_place = before.endswith(before_word.lower() + "eggs") and ends_a_line
    else:
        in_place = starts_a_line and after.startswith(after_word.lower())
    checks.append((f"a tap {name} the note raises the keyboard and the letters go there", in_place, typed))
for name, passed, seen in checks:
    print(f"{'pass' if passed else 'FAIL'}: {name} ({seen})")
print("ALL AS EXPECTED" if all(passed for _, passed, _ in checks) else "NOT AS EXPECTED")
PY
