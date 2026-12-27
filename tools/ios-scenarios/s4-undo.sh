#!/bin/bash
# Undo and redo of text typed on the software keyboard, with a word the keyboard corrects. The app's undo steps have
# been shorter than UITextView's since #690 ("Undo step" in GLOSSARY.md; docs/research/undo-steps-in-uitextview.md), so
# only the app runs it and its text is checked against what the glossary says: the space typed after the corrected word,
# the correction and the word as typed are a step each. It runs on a library made by `generate-library --text note.txt`.
# The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s4-undo \
  select:983 "soft: one two three" sleep:1 dump:typed \
  undo dump:undo-typing redo dump:redo-typing \
  "soft: teh " sleep:1 dump:corrected \
  undo dump:undo-1 undo dump:undo-2 undo dump:undo-3 \
  redo dump:redo-1 redo dump:redo-2 \
  >/dev/null
python3 -I - "$SCENARIO_RESULTS/s4-undo" <<'PY' | tee "$SCENARIO_RESULTS/s4-undo/checks.txt"
import json, os, sys
out = sys.argv[1]
before, after = "as if it own", "ed the place."
checks = [
    ("typed", " one two three"),
    ("undo-typing", ""),
    ("redo-typing", " one two three"),
    ("corrected", " one two three the "),
    ("undo-1", " one two three the"),
    ("undo-2", " one two three teh"),
    ("undo-3", " one two three"),
    ("redo-1", " one two three teh"),
    ("redo-2", " one two three the"),
]
ok = True
for moment, typed in checks:
    seen = json.load(open(os.path.join(out, f"app-{moment}.json")))
    text = seen["text"]
    start, end = text.find(before), text.find(after)
    between = text[start + len(before):end] if 0 <= start < end else None
    caret = len(text[:end].encode("utf-16-le")) // 2 if end >= 0 else None
    good = between == typed and seen["selection"] == [caret, caret]
    ok &= good
    print(f"{'pass' if good else 'FAIL'}: {moment}: {between!r}, selection {seen['selection']}")
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
