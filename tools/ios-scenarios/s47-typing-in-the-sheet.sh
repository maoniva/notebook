#!/bin/bash
# A field in a platform sheet over the notebook takes the on-screen keyboard (#1061): a tap raises it, letters, a Delete
# and a composition go into the field, and nothing of them into the notebook. After the sheet's own button closed it, the
# keyboard types in the notebook at once. A drag down with the keyboard up may close the sheet or, as the prototype saw
# (docs/research/ios-native-sheet.md, "Typing"), only put the keyboard away, so `dismissed` runs again with a second
# drag if the sheet stayed. It taps the note before it types there, and the lines that start with "seen" say what the
# first drag did and whether the keyboard was up before that tap, for #972 to settle. `let-go` drags a little and taps the field again before it types.
# Only the app runs it, on a library made by `generate-library --text short-note.txt`, with the sheet that
# NOTEBOOK_SCENARIO_SHEET puts over the notebook. The first tap's place is that of an iPhone 17 Pro. The sheet moves as
# the keyboard rises, so the later places are counted from the field's first character, 126 points under the sheet's
# buttons. Each move is a launch of its own. The last line says whether every check is as expected.
# typed.png is for looking at: the platform's caret stands in the field, after the word, and none in the notebook.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s47-typing-in-the-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
errors="$HOME/Library/Caches/notebook-ios-scenarios-$name"
trap 'rm -f "$errors-app.txt"' EXIT
export SIMCTL_CHILD_NOTEBOOK_SCENARIO_SHEET=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1
run() {
  local moment="$1"
  shift
  rm -f "$errors-app.txt"
  SCENARIO_STDERR="$errors" SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$moment" app sleep:1 dump:before \
    tap:100,810 sleep:1.5 maybe:Continue dump:focused "$@" >/dev/null
  cp "$errors-app.txt" "$out/$moment/log.txt"
}
run typed "soft:lorem" sleep:1 shot:typed dump:typed "soft:⌫" sleep:1 dump:deleted
run closed "soft:lorem" sleep:1 near:0:160:-126:tap sleep:1.5 dump:back "soft:x" sleep:1 dump:after shot:after
drag_away=("soft:lorem" sleep:1 dragnear:0:250:-126:0.1,0.4,0:300 sleep:2 keyson:dragged)
type_in_the_note=(keyson:back dump:back placeat:0:tap sleep:1.5 "soft:x" sleep:1 dump:after shot:after)
drags=1
run dismissed "${drag_away[@]}" "${type_in_the_note[@]}"
if ! grep -qx "sheet page was dismissed" "$out/dismissed/log.txt"; then
  drags=2
  run dismissed "${drag_away[@]}" timeddrag:0.1,0.4,0,320,665,320,865 sleep:2 "${type_in_the_note[@]}"
fi
run let-go "soft:lorem" sleep:1 dragnear:0:250:-126:0.1,0.6,0.6:30 sleep:1.5 dump:back placeat:0:tap \
  sleep:1.5 "soft:x" sleep:1 dump:after shot:after
SCENARIO_KEYBOARDS="ja_JP-Romaji@sw=QWERTY-Japanese;hw=Automatic" run composed \
  "soft:nihongo" sleep:1 shot:marked dump:marked label:日本語 sleep:1 dump:committed shot:committed
python3 -I - "$out" "$drags" <<'PY' | tee "$out/checks.txt"
import json, os, sys

out = sys.argv[1]


def state(moment, name):
    return json.load(open(os.path.join(out, moment, f"app-{name}.json")))


def dismissals(moment):
    return open(os.path.join(out, moment, "log.txt")).read().splitlines().count("sheet page was dismissed")


def keyboard_is_up(moment, name):
    return len(json.load(open(os.path.join(out, moment, f"app-keys-{name}.txt")))) > 20


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


for moment in ("typed", "closed", "dismissed", "let-go", "composed"):
    before, focused = state(moment, "before"), state(moment, "focused")
    check(f"the note has the text input at first in {moment}", before["text"].startswith("The first line"), before)
    check(f"a tap gives it to the sheet's empty field in {moment}", focused["text"] == "", focused)
typed, deleted = state("typed", "typed"), state("typed", "deleted")
check("the typed word is the field's whole text, the caret after it", typed["text"].lower() == "lorem" and typed["selection"] == [5, 5], typed)
check("a Delete takes the last letter", deleted["text"].lower() == "lore" and deleted["selection"] == [4, 4], deleted)
marked, committed = state("composed", "marked"), state("composed", "committed")
check("the composition is marked in the field", marked["text"] == "にほんご" and marked.get("marked") == [0, 4], marked)
check("the chosen candidate takes its place", committed["text"] == "日本語" and "marked" not in committed, committed)
for moment, count in (("closed", 0), ("dismissed", 1)):
    before, back, after = (state(moment, name) for name in ("before", "back", "after"))
    check(f"the person dismissed the sheet {count} times in {moment}", dismissals(moment) == count, dismissals(moment))
    check(f"the note has the text input again, as it was, once {moment}", back["text"] == before["text"], back)
    check(f"a letter goes into the note once {moment}", len(after["text"]) == len(before["text"]) + 1, after)
print(f"seen: the sheet closed after {sys.argv[2]} drags")
print(f"seen: the keyboard was up after the first drag: {keyboard_is_up('dismissed', 'dragged')}")
print(f"seen: the keyboard was up in the notebook before the tap: {keyboard_is_up('dismissed', 'back')}")
back, after = state("let-go", "back"), state("let-go", "after")
check("a sheet let go stays", dismissals("let-go") == 0, dismissals("let-go"))
check("its field keeps the text input and is typed in after a tap", back["text"].lower() == "lorem" and after["text"].lower() in ("xlorem", "loremx"), (back, after))
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
