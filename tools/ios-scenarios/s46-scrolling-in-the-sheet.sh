#!/bin/bash
# What a platform sheet over the notebook holds scrolls by the platform's own scroll view (#972): it follows a finger, goes
# on after a flick, bounces past its end and comes back. A drag down scrolls it back while it can, and closes the sheet from
# its top. A finger that goes across its slider, by far or by a few points, and then down neither scrolls nor closes.
# Only the app runs it, on any generated library, with the sheet that NOTEBOOK_SCENARIO_SHEET puts over the notebook. The
# places are those of an iPhone 17 Pro, and the drags of plain content pass beside the platform's paste control, over which
# no drag scrolls. The sheet has 234 points for 420 points of content, whose end comes above the 34 points of the home
# indicator, so its end is at 220. Each move is a launch of its own, and the checks read what the app wrote to standard
# error. The last line says whether every check is as expected.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s46-scrolling-in-the-sheet"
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
run followed scrolled:before timeddrag:0.1,0.5,0.5,380,820,380,720 sleep:1 scrolled:after shot:after
run flicked timeddrag:0,0.1,0,380,820,380,760 sleep:2 shot:after
run bounced timeddrag:0.1,0.5,0.5,320,860,320,560 sleep:1.5 shot:after
run back timeddrag:0.1,0.5,0.5,380,820,380,660 sleep:1 timeddrag:0.1,0.5,0.5,380,700,380,760 sleep:1 shot:after
run returned timeddrag:0.1,0.5,0.5,380,820,380,720 sleep:1 timeddrag:0.1,0.4,0.5,380,660,380,860 sleep:1.5 shot:after
run closed timeddrag:0.1,0.5,0.5,380,820,380,720 sleep:1 timeddrag:0.1,0.4,0.5,380,660,380,860 sleep:1 \
  timeddrag:0.1,0.4,0,380,665,380,865 sleep:1.5 shot:after
run slider timeddrag:0.2,0.8,0.5,100,751,200,751,200,865 sleep:1 shot:after
run turned timeddrag:0.2,0.6,0.5,100,751,107,755,108,865 sleep:1 shot:after
run drifted timeddrag:0.2,0.6,0.5,380,820,387,816,388,716 sleep:1 shot:after
run button timeddrag:0.1,0.5,0.5,75,686,75,656 sleep:1 shot:after
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, sys

out = sys.argv[1]
END = 220.0


def log(moment):
    return open(os.path.join(out, moment, "log.txt")).read().splitlines()


def moves(moment):
    found = [re.match(r"sheet page scrolled to (-?[\d.]+) (\w+)", line) for line in log(moment)]
    return [(float(match[1]), match[2]) for match in found if match]


def notebook_scrolled(reading):
    return float(open(os.path.join(out, "followed", f"app-scrolled-{reading}.txt")).read().split(",")[0])


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


def last(moment):
    return moves(moment)[-1] if moves(moment) else (None, None)


def dismissals(moment):
    return sum(line == "sheet page was dismissed" for line in log(moment))


offset, motion = last("followed")
check("what the sheet holds follows the finger", offset is not None and 80 <= offset <= 105, (offset, motion))
before, after = notebook_scrolled("before"), notebook_scrolled("after")
check("the notebook behind stays where it was", abs(before - after) < 1, (before, after))
offset, motion = last("flicked")
decelerated = [at for at, how in moves("flicked") if how == "Decelerating"]
check("a flick goes on after the finger lifts", bool(decelerated) and offset > 60, (len(decelerated), offset))
farthest = max((at for at, _ in moves("bounced")), default=0)
offset, motion = last("bounced")
check("it goes past its end and comes back", farthest > END + 10 and offset is not None and abs(offset - END) < 1, (farthest, offset))
farthest = max((at for at, _ in moves("back")), default=0)
offset, motion = last("back")
check("a drag down scrolls it back while it can", farthest > 120 and offset is not None and 60 < offset < farthest - 40, (farthest, offset))
for moment in ("slider", "turned"):
    moved = [at for at, _ in moves(moment) if abs(at) > 0.5]
    check(f"a finger across the slider and then down scrolls nothing in {moment}", not moved, moved)
offset, motion = last("drifted")
check("a finger that drifts across plain content and then goes up scrolls it", offset is not None and offset > 50, (offset, motion))
pressed = sum("FirstPressed" in line for line in log("button"))
offset, motion = last("button")
check("a drag from the button scrolls and presses nothing", pressed == 0 and offset is not None and offset > 10, (pressed, offset))
for moment in ("followed", "flicked", "bounced", "back", "returned", "slider", "turned", "drifted", "button"):
    check(f"the sheet stays in {moment}", dismissals(moment) == 0, dismissals(moment))
farthest = max((at for at, _ in moves("returned")), default=0)
offset, motion = last("returned")
check("a longer drag down brings it to its top", farthest > 50 and offset is not None and abs(offset) < 1, (farthest, offset))
check("a drag down from its top closes the sheet once", dismissals("closed") == 1, dismissals("closed"))
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
