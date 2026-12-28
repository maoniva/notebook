#!/bin/bash
# The on-screen keyboard for a field in a platform sheet over the notebook (#1062): the app hears of it in the sheet
# area alone, the field stays above it, and the notebook behind neither moves nor hears of a keyboard over it. The
# space bar held and dragged down leaves the caret in the field's text, and scrolls the sheet, which a drag brings
# back. After the sheet's own button closed it with the keyboard still up, the app hears of a keyboard over the app
# area.
# Only the app runs it, on a library made by `generate-library --text short-note.txt`, with the sheet that
# NOTEBOOK_SCENARIO_SHEET puts over the notebook. The first tap's place is that of an iPhone 17 Pro, and the later ones
# are counted from the field's first character, 126 points under the sheet's buttons. The keyboard's top is reckoned from
# that phone's screen height, 874, at whose foot the sheet ends. The last line says whether every check is as expected.
# risen.png is for looking at: the field stands above the keyboard. held.png too: the floating caret is down over the
# keyboard, and the caret in the text shows in the field.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s48-keyboard-over-the-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
errors="$HOME/Library/Caches/notebook-ios-scenarios-$name"
trap 'rm -f "$errors-app.txt"' EXIT
rm -f "$errors-app.txt"
export SIMCTL_CHILD_NOTEBOOK_SCENARIO_SHEET=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1
SCENARIO_STDERR="$errors" SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out" app sleep:1 scrolled:before \
  tap:100,810 sleep:1.5 maybe:Continue scrolled:risen keyson:risen placeat:0:tap sleep:1 "soft:lorem" sleep:1 shot:risen \
  "bgshot:1.8,$out/held.png" spacedrag:0.8,0.5,1.5,0,80 sleep:1 dump:floated scrolled:floated \
  timeddrag:0.1,0.4,0.5,380,360,380,620 sleep:1.5 near:0:160:-126:tap sleep:1.5 keyson:closed >/dev/null
cp "$errors-app.txt" "$out/log.txt"
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import json, os, re, sys

SCREEN_HEIGHT = 874
out = sys.argv[1]


def read(name):
    return open(os.path.join(out, name)).read()


def key_heights(name):
    keys = json.loads(read(f"app-keys-{name}.txt"))
    return [place[1] for label, place in keys if len(label) == 1] if len(keys) > 20 else []


def notebook_offset(name):
    return read(f"app-scrolled-{name}.txt").split(",")[0]


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


lines = read("log.txt").splitlines()
closed = max((at for at, line in enumerate(lines) if line == "sheet page has no sheet"), default=len(lines))
areas = [re.match(r"sheet page has ([\d.]+) by ([\d.]+), ([\d.]+) of them unsafe", line) for line in lines[:closed]]
areas = [tuple(map(float, area.groups())) for area in areas if area]
behind = [(at, line) for at, line in enumerate(lines) if line.startswith("app behind has")]
check("the sheet starts with only the home indicator's part unsafe", bool(areas) and areas[0][2] == 34, areas[:1])
check("the keyboard covers more of its foot", bool(areas) and areas[-1][2] > 200, areas[-1:])
check("the sheet is taller under the keyboard", bool(areas) and areas[-1][1] > areas[0][1], areas[-1:])
over_sheet = [line for at, line in behind if at < closed and "no keyboard" not in line]
check("the app hears of no keyboard over the app area while the sheet shows", not over_sheet, over_sheet)
field = [line for line in read("app-points.txt").splitlines() if line.startswith("0: ")][0]
middle, height = map(float, field[3:].split(",")[1:3])
keyboard_top = SCREEN_HEIGHT - max((area[2] for area in areas), default=SCREEN_HEIGHT)
check("the field stands above the keyboard", middle + height / 2 < keyboard_top, (field, keyboard_top))
offsets = [notebook_offset(name) for name in ("before", "risen", "floated")]
check("the notebook behind does not move", len(set(offsets)) == 1, offsets)
floated = json.loads(read("app-floated.json"))
start, end = floated["selection"]
check("the space bar's drag leaves the caret in the field's text", floated["text"].lower() == "lorem" and 0 <= start == end <= 5, floated)
after = [line for at, line in behind if at > closed]
check("the keyboard is up once the sheet closed", bool(key_heights("closed")), len(key_heights("closed")))
check("the app then hears of it over the app area", bool(after) and "no keyboard" not in after[-1], after)
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
