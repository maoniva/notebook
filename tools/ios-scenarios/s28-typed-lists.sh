#!/bin/bash
# A list marker typed on the on-screen keyboard at the start of a paragraph starts a list, and the platform's keyboard
# goes on typing in the list item: the marker and its space leave the text, letters typed next go in the item, and
# undoing gives the marker back as text. A dash and a numbered item are each tried. Only the app runs it, on a library
# made by `generate-library --text short-note.txt`. The last line says whether every check is as expected. The checks
# read the text alone, in small letters: dash.png and numbered.png are for seeing the list items and the capital.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s28-typed-lists"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
bash "$here/drive.sh" "$out" app select:0 \
  "soft:- " sleep:1 dump:dash "soft:eggs" sleep:1 shot:dash dump:dash-typed \
  undo undo sleep:1 dump:dash-undone undo sleep:1 select:0 \
  "soft:1. " sleep:1 dump:numbered "soft:eggs" sleep:1 shot:numbered dump:numbered-typed \
  undo undo sleep:1 dump:numbered-undone >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def start(name):
    text = json.load(open(os.path.join(out, f"app-{name}.json")))["text"]
    return text[:text.index("he first line") - 1].lower()
expected = [
    ("a dash and a space leave no marker in the text", "dash", ""),
    ("letters typed next go in the list item", "dash-typed", "eggs"),
    ("undoing gives the dash back as text", "dash-undone", "- "),
    ("1. and a space leave no marker in the text", "numbered", ""),
    ("letters typed next go in the numbered item", "numbered-typed", "eggs"),
    ("undoing gives the number back as text", "numbered-undone", "1. "),
]
passed = [start(name) == text for _, name, text in expected]
for (check, name, _), good in zip(expected, passed):
    print(f"{'pass' if good else 'FAIL'}: {check} ({start(name)!r})")
print("ALL AS EXPECTED" if all(passed) else "NOT AS EXPECTED")
PY
