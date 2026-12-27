#!/bin/bash
# A finger's scroll of the note list during a search lowers the keyboard (#957). With search text the search goes on, so
# a tap in the middle of the notes sidebar's foot is on the search field, still holding its text, and raises the keyboard
# again. With an empty field the scroll leaves search, so the same tap is on the notebook switcher and raises none. The
# places are those of an iPhone 17 Pro, with the drags above the keyboard. Only the app runs it, on a library whose notes
# are more than the list shows and hold the word "lorem": one made by `generate-library` with `--text note.txt` given 40
# times, 40 notes. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s40-note-list-scroll-lowers-the-keyboard"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
scroll="drag:0.05,0.4,0.2,200,200,200,400"
foot="tap:200,803"
steps=("drag:0.05,0.4,0.2,10,450,330,450" sleep:2 "tap:39,803" sleep:1.5 "soft:lorem" sleep:1.5)
then_look() {
  local moment="$1"
  shift
  steps+=("$@" sleep:1.5 "dump:$moment" "shot:$moment" "keyson:$moment")
}
then_look typed
then_look scrolled-with-text "$scroll"
then_look tapped-with-text "$foot"
then_look emptied "soft:⌫" "soft:⌫" "soft:⌫" "soft:⌫" "soft:⌫"
then_look scrolled-empty "$scroll"
then_look tapped-empty "$foot"
SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 "${steps[@]}" >/dev/null
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, sys
out = sys.argv[1]
def read(name):
    return open(os.path.join(out, name)).read()
ok = True
def check(moment, keyboard, field_text=None):
    global ok
    up = len(json.loads(read(f"app-keys-{moment}.txt"))) > 20
    text = json.loads(read(f"app-{moment}.json"))["text"] if field_text is not None else None
    good = up == keyboard and text == field_text
    ok &= good
    print(f"{'pass' if good else 'FAIL'}: {moment}: keyboard {up}, field {text!r}")
check("typed", True, "lorem")
check("scrolled-with-text", False)
check("tapped-with-text", True, "lorem")
check("emptied", True, "")
check("scrolled-empty", False)
check("tapped-empty", False)
print("ALL AS EXPECTED" if ok else "NOT AS EXPECTED")
PY
