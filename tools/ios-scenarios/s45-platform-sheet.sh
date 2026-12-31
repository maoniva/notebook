#!/bin/bash
# A platform sheet over the notebook holds a button and a slider of the app's own (#971): the button takes a tap, the
# slider keeps a finger that goes across and then down, the notebook behind scrolls, and a drag down from the sheet's top
# closes it while the app draws nothing. The sheet opens again after the person dismissed it and after its own button
# closed it.
# Only the app runs it, on a library long enough to scroll, such as one made by `generate-library --text note.txt`, with
# the sheet that NOTEBOOK_SCENARIO_SHEET puts over the notebook. The places are those of an iPhone 17 Pro. Each move is a
# launch of its own, and the checks read what the app wrote to standard error, its frame log among it. The last line says
# whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s45-platform-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
errors="$HOME/Library/Caches/notebook-ios-scenarios-$name"
trap 'rm -f "$errors-app.txt"' EXIT
export SIMCTL_CHILD_NOTEBOOK_SCENARIO_SHEET=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1
run() {
  local moment="$1"
  shift
  rm -f "$errors-app.txt"
  SCENARIO_STDERR="$errors" SCENARIO_KEYBOARD_DOWN=1 bash "$here/drive.sh" "$out/$moment" app sleep:1 "$@" >/dev/null
  cp "$errors-app.txt" "$out/$moment/log.txt"
}
run button tap:75,686 sleep:1 shot:after
run slider timeddrag:0.2,0.8,0.5,100,751,200,751,200,865 sleep:1 shot:after
run notebook scrolled:before timeddrag:0.1,0.5,0.5,200,300,200,500 sleep:1 scrolled:after shot:after
run dismissed timeddrag:0.1,0.4,0,320,665,320,865 sleep:1.5 shot:after away:2 sleep:1 shot:again
run closed tap:190,686 sleep:1.5 shot:after away:2 sleep:1 shot:again
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, sys

out = sys.argv[1]
SHEET = "sheet page has 402 by 234, 34 of them unsafe at its foot"
MILLISECONDS_OF_THE_DRAG = 1000


def log(moment):
    return open(os.path.join(out, moment, "log.txt")).read().splitlines()


def page_lines(moment):
    return [line for line in log(moment) if line.startswith("sheet page") and "scrolled to" not in line]


def amounts(moment):
    return [int(value) for line in page_lines(moment) for value in re.findall(r"AmountSet.*?value: (-?\d+)", line)]


def moments(lines, pattern):
    found = [re.match(pattern + r": since_start_ms=([\d.]+)", line) for line in lines]
    return [float(match[1]) for match in found if match]


def scrolled(reading):
    return float(open(os.path.join(out, "notebook", f"app-scrolled-{reading}.txt")).read().split(",")[0])


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


pressed = sum("FirstPressed" in line for line in page_lines("button"))
check("a tap presses the sheet's button once", pressed == 1, pressed)
for moment in ("button", "slider", "notebook"):
    told = [line for line in page_lines(moment) if " did " not in line]
    check(f"the sheet stays as it was told once in {moment}", told == [SHEET], told)
moved = amounts("slider")
check("the slider follows the finger across", bool(moved) and moved[-1] > 65, moved)
before, after = scrolled("before"), scrolled("after")
check("the notebook behind scrolls", 100 < before - after < 1000, (before, after))
drawn = len(moments(log("notebook"), "sheet drawn"))
check("the sheet is drawn once while the notebook scrolls", drawn == 1, drawn)
lines = log("dismissed")
dismissals = moments(lines, "sheet dismissed")
check("a drag down dismisses the sheet once", len(dismissals) == 1 and "sheet page was dismissed" in lines, dismissals)
frames = moments(lines, "sheet drawn") + moments(lines, r"frame \d+ presented")
during = [at for at in frames if dismissals and 0 <= dismissals[0] - at < MILLISECONDS_OF_THE_DRAG]
check("the app draws nothing while the platform moves the sheet away", bool(dismissals) and not during, during)
for moment in ("dismissed", "closed"):
    told = [line for line in page_lines(moment) if " did " not in line and "dismissed" not in line]
    check(f"the sheet opens again after it was {moment}", told == [SHEET, "sheet page has no sheet", SHEET], told)
check("a sheet its own button closed was not dismissed", "sheet page was dismissed" not in log("closed"), "")
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
