#!/bin/bash
# Ignore in the bar of choices a tap on a misspelled word opens takes the word's underline away, while the keyboard goes
# on correcting another word. iOS's own menu never shows for a word the app underlines: not at a tap, at a double tap, at a
# tap on a word selected by the one before, or at a tap with the keyboard down, where the app's bar comes once the
# keyboard is up. A finger held on such a word still moves the caret, as on any text. A tap has the keyboard make the
# correction it holds back for the word before the caret, and then selects the word tapped, also where the finger went
# down on that word and lifted on the text just under it. Only the app runs it, on a library made by `generate-library
# --text misspelled-note.txt`. The choices lie in a bar that is the toolbar's to the host, so it is told from the toolbar
# by its width: with the few choices of these words it covers the window's middle but not its trailing end, which the
# toolbar reaches. The last line says whether every check is as expected; the pictures *.png show what is open.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s41-ignoring-a-misspelled-word"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_NOTE="$here/misspelled-note.txt" SCENARIO_LANGUAGES="en-US"
within() {
  python3 -I -c '
import sys
note, word = open(sys.argv[1], encoding="utf-8").read(), sys.argv[2]
print(note.index(word) + len(word) // 2)' "$SCENARIO_NOTE" "$1"
}
note_end() {
  python3 -I -c 'import sys; print(len(open(sys.argv[1], encoding="utf-8").read().rstrip("\n")))' "$SCENARIO_NOTE"
}
ignore_across=214
toolbar_across=380
bash "$here/drive.sh" "$out" app sleep:1 shot:opened \
  "at:$(within recieve):tap" sleep:1.5 shot:tapped dump:tapped kinds:tapped "kinds:tapped-toolbar:$toolbar_across" \
  "tapacross:Toolbar:0:$ignore_across" sleep:1.5 shot:ignored dump:ignored kinds:ignored "kinds:ignored-toolbar:$toolbar_across" \
  "select:$(note_end)" "soft: teh " sleep:1.5 dump:corrected \
  "at:$(within xqzvk):tap" sleep:1.5 kinds:other-tapped "kinds:other-tapped-toolbar:$toolbar_across" "at:$(within xqzvk):tap" sleep:1.5 dump:closed kinds:closed "kinds:closed-toolbar:$toolbar_across" \
  "at:$(within xqzvk):tap" sleep:1.5 shot:selected-tapped dump:selected-tapped >/dev/null
line_end="$(python3 -I -c 'import sys; note = open(sys.argv[1], encoding="utf-8").read(); print(note.index("at all.") + 7)' "$SCENARIO_NOTE")"
bash "$here/drive.sh" "$out" app sleep:1 "select:$line_end" "soft: teh" sleep:1 dump:held-back \
  "at:$(within xqzvk):tap" sleep:1.5 shot:corrected-by-tap dump:corrected-by-tap kinds:corrected-by-tap "kinds:corrected-by-tap-toolbar:$toolbar_across" >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "select:$line_end" "soft: teh" sleep:1 \
  "at:$(within recieve):tap" sleep:1.5 dump:corrected-elsewhere kinds:corrected-elsewhere "kinds:corrected-elsewhere-toolbar:$toolbar_across" >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "select:$line_end" "soft: teh" sleep:1 show:start sleep:1 \
  dump:held-back-before-drift "drift:off-the-word:$(within xqzvk):6:14" sleep:1.5 \
  dump:corrected-by-drift kinds:corrected-by-drift "kinds:corrected-by-drift-toolbar:$toolbar_across" labels:corrected-by-drift >/dev/null
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 "at:$(within recieve):hold:1" sleep:2 \
  dump:held-keyboard-down kinds:held-keyboard-down "kinds:held-keyboard-down-toolbar:$toolbar_across" >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "at:$(within recieve):hold:0.4" sleep:1.5 dump:rested kinds:rested "kinds:rested-toolbar:$toolbar_across" >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "at:$(within recieve):dtap" sleep:2 shot:double-tapped dump:double-tapped >/dev/null
bash "$here/drive.sh" "$out" app sleep:1 "at:$(within recieve):hold:1" sleep:1.5 shot:held dump:held kinds:held "kinds:held-toolbar:$toolbar_across" >/dev/null
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 "at:$(within xqzvk):tap" sleep:2.5 \
  shot:keyboard-down-tapped labels:keyboard-down-tapped dump:keyboard-down-tapped kinds:keyboard-down-tapped "kinds:keyboard-down-tapped-toolbar:$toolbar_across" >/dev/null
for picture in opened ignored; do
  echo "$picture: $(python3 -I "$here/underlined-words.py" "$out/app-$picture.png")"
done >"$out/underlined.txt"
python3 -I -B - "$out" "$here" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
sys.path.insert(0, sys.argv[2])
from hit_kinds import kind_at
def dumped(name):
    return json.load(open(os.path.join(out, f"app-{name}.json")))
def selected(name):
    dump = dumped(name)
    start, end = sorted(dump["selection"])
    return dump["text"][start:end]
def line(name, number):
    return dumped(name)["text"].split("\n")[number]
def platform_menu_open(name):
    return "No Replacements Found" in open(os.path.join(out, f"app-labels-{name}.txt")).read()
def bar_open(name):
    return bar_down_the_line(name) and not bar_down_the_line(f"{name}-toolbar")
def bar_down_the_line(name):
    kinds = open(os.path.join(out, f"app-kinds-{name}.txt")).read().split()
    return any(line.startswith("Toolbar,") for line in kinds)
def kinds_drifted_over(name):
    places = open(os.path.join(out, f"app-drift-{name}.txt")).read().split()
    return [kind_at(os.path.join(out, f"app-kinds-{name}.txt"), float(place.split(",")[1])) for place in places]
underlined = dict(entry.rstrip("\n").split(": ") for entry in open(os.path.join(out, "underlined.txt")))
checks = [
    ("three words and four of German are underlined", underlined["opened"], "7 underlined, 0 uneven"),
    ("a tap selects the misspelled word", selected("tapped"), "recieve"),
    ("the app's bar of choices is open", bar_open("tapped"), True),
    ("Ignore closes it", bar_open("ignored"), False),
    ("Ignore changes no text", dumped("ignored")["text"], dumped("tapped")["text"]),
    ("the ignored word is underlined no more", underlined["ignored"], "6 underlined, 0 uneven"),
    ("the keyboard still corrects a word", dumped("corrected")["text"].split("\n")[7], "All of these words are right. The "),
    ("a tap on another word opens the bar", bar_open("other-tapped"), True),
    ("a tap on it again closes the bar", bar_open("closed"), False),
    ("and leaves the word selected", selected("closed"), "xqzvk"),
    ("a tap on the selected word leaves it selected", selected("selected-tapped"), "xqzvk"),
    ("the keyboard holds the correction of a word with no space after it", line("held-back", 4), "An xqzvk is no word at all. Teh"),
    ("a tap has the keyboard correct that word", line("corrected-by-tap", 4), "An xqzvk is no word at all. The"),
    ("and selects the word tapped, in the same block", selected("corrected-by-tap"), "xqzvk"),
    ("and opens the bar", bar_open("corrected-by-tap"), True),
    ("the same with a word of another block", line("corrected-elsewhere", 4), "An xqzvk is no word at all. The"),
    ("whose word is selected", selected("corrected-elsewhere"), "recieve"),
    ("and has its bar", bar_open("corrected-elsewhere"), True),
    ("the correction is still held back before a finger drifts", line("held-back-before-drift", 4), "An xqzvk is no word at all. Teh"),
    ("the finger goes down on a word that takes taps and lifts on text", kinds_drifted_over("off-the-word"), ["TextTakingTaps", "Text"]),
    ("which has the keyboard correct the word too", line("corrected-by-drift", 4), "An xqzvk is no word at all. The"),
    ("whose word is selected too", selected("corrected-by-drift"), "xqzvk"),
    ("and has its bar too", bar_open("corrected-by-drift"), True),
    ("and not iOS's", platform_menu_open("corrected-by-drift"), False),
    ("a finger that rests less than the loupe asks taps", selected("rested"), "recieve"),
    ("and opens the bar", bar_open("rested"), True),
    ("a double tap selects the word", selected("double-tapped"), "recieve"),
    ("a held finger puts the caret in the word", selected("held"), ""),
    ("and opens no bar", bar_open("held"), False),
    ("a finger held with the keyboard down puts the caret in the word", selected("held-keyboard-down"), ""),
    ("and opens no bar either", bar_open("held-keyboard-down"), False),
    ("with the keyboard down a tap selects the word", selected("keyboard-down-tapped"), "xqzvk"),
    ("and the app's bar opens", bar_open("keyboard-down-tapped"), True),
    ("and iOS's does not", platform_menu_open("keyboard-down-tapped"), False),
]
for check, found, expected in checks:
    print(f"{'pass' if found == expected else 'FAIL'}: {check} ({found!r})")
print("ALL AS EXPECTED" if all(found == expected for _, found, expected in checks) else "NOT AS EXPECTED")
PY
