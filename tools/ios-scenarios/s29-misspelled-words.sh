#!/bin/bash
# Misspelled words are underlined by the app, which offers their suggestions: a tap on one selects it and opens the app's
# bar of choices, and no menu of iOS's. A choice in it, a space typed after it and a word the keyboard corrects are each
# undone by themselves. The app is launched for a person who prefers English, English and German, and English and
# Hebrew, since a word is underlined only when it is misspelled in each language that the checker knows. No link or mail address is underlined,
# and no word twice. Only the app runs it, on a library made by `generate-library --text misspelled-note.txt`. The last
# line says whether every check is as expected. The pictures *.png are for looking at: tapped.png shows the bar,
# unknown-tapped.png what it offers for a word with no suggestion, and address-tapped.png and german-tapped.png iOS's own
# menu for a word of an address and a German word, which the app does not underline.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s29-misspelled-words"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_NOTE="$here/misspelled-note.txt"
within() {
  python3 -I -c '
import sys
note, word = open(sys.argv[1], encoding="utf-8").read(), sys.argv[2]
print(note.index(word) + len(word) // 2)' "$SCENARIO_NOTE" "$1"
}
note_end() {
  python3 -I -c 'import sys; print(len(open(sys.argv[1], encoding="utf-8").read().rstrip("\n")))' "$SCENARIO_NOTE"
}
SCENARIO_LANGUAGES="en-US" bash "$here/drive.sh" "$out" app sleep:1 shot:opened \
  "at:$(within recieve):tap" sleep:2 shot:tapped dump:tapped \
  tapacross:Toolbar:0:57 sleep:1.5 shot:chosen dump:chosen \
  "soft: " sleep:1 dump:space \
  undo sleep:1 dump:space-undone undo sleep:1.5 shot:choice-undone dump:choice-undone \
  "select:$(note_end)" "soft: teh " sleep:1.5 shot:corrected dump:corrected \
  undo sleep:1 dump:corrected-space-undone undo sleep:1 dump:correction-undone undo sleep:1.5 shot:all-undone dump:all-undone \
  "at:$(within plain):tap" sleep:2 shot:right-word-tapped dump:right-word-tapped \
  "at:$(within xqzvk):tap" sleep:2 shot:unknown-tapped tapacross:Toolbar:0:87 sleep:1 dump:nothing-chosen \
  "at:$(within "are right"):tap" sleep:2 "at:$(within exampel):tap" sleep:2 shot:address-tapped dump:address-tapped >/dev/null
SCENARIO_LANGUAGES="en-US de-DE" bash "$here/drive.sh" "$out" app sleep:1 shot:with-german \
  "at:$(within gelesen):tap" sleep:2 shot:german-tapped labels:german-tapped >/dev/null
SCENARIO_LANGUAGES="en-US he-IL" bash "$here/drive.sh" "$out" app sleep:1 shot:with-hebrew >/dev/null
for picture in opened chosen choice-undone all-undone with-german with-hebrew; do
  echo "$picture: $(python3 -I "$here/underlined-words.py" "$out/app-$picture.png")"
done >"$out/underlined.txt"
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def dumped(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
def text(name):
    return dumped(name)["text"]
def line(name, number):
    return text(name).split("\n")[number]
def selected(name):
    dump = dumped(name)
    start, end = sorted(dump["selection"])
    return dump["text"][start:end]
underlined = dict(entry.rstrip("\n").split(": ") for entry in open(os.path.join(out, "underlined.txt")))
checks = [
    ("three words and four of German are underlined, each once", underlined["opened"], "7 underlined, 0 uneven"),
    ("a tap selects the misspelled word", selected("tapped"), "recieve"),
    ("a choice in the bar replaces the word", line("chosen", 1), "We receive a letter today."),
    ("the word chosen is not underlined", underlined["chosen"], "6 underlined, 0 uneven"),
    ("a space goes in after it", line("space", 1), "We receive  a letter today."),
    ("one Undo takes back the space", line("space-undone", 1), "We receive a letter today."),
    ("one Undo takes back the choice", line("choice-undone", 1), "We recieve a letter today."),
    ("the word, selected again, is underlined again", underlined["choice-undone"], "7 underlined, 0 uneven"),
    ("the keyboard corrects a word", line("corrected", 7), "All of these words are right. The "),
    ("one Undo takes back its space", line("corrected-space-undone", 7), "All of these words are right. The"),
    ("one Undo takes back the correction", line("correction-undone", 7), "All of these words are right. Teh"),
    ("one Undo takes back the word", line("all-undone", 7), "All of these words are right."),
    ("the underlines are as at the start", underlined["all-undone"], "7 underlined, 0 uneven"),
    ("the choice that offers nothing changes nothing", text("nothing-chosen"), text("tapped")),
    ("iOS's tap on a word of an address selects it", selected("address-tapped"), "exampel"),
    ("a tap on a right word selects nothing", selected("right-word-tapped"), ""),
    ("German words are right for who prefers it too", underlined["with-german"], "4 underlined, 0 uneven"),
    ("iOS's own menu opens on one, which says it has none for it", "No Replacements Found" in open(os.path.join(out, "app-labels-german-tapped.txt")).read(), True),
    ("Hebrew, whose checker marks no word, has no say", underlined["with-hebrew"], "7 underlined, 0 uneven"),
]
for check, found, expected in checks:
    print(f"{'pass' if found == expected else 'FAIL'}: {check} ({found!r})")
print("ALL AS EXPECTED" if all(found == expected for _, found, expected in checks) else "NOT AS EXPECTED")
PY
