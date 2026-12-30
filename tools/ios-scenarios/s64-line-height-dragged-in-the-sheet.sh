#!/bin/bash
# How many refreshes go without a frame while a finger drags the line height back and forth in the settings pane's
# sheet for four seconds, with the notebook laid out anew behind it (#1202). Three drags are measured, each in a launch
# of its own, and then a known bad case: the same drag with the whole app stopped for 50 ms at a time, which has to
# count at least two refreshes more for each stop. A refresh went without a frame when two frames in a row came more
# than a refresh apart while the finger moved, by the host's touch timing. The finger goes at least 2.6 points in a
# refresh, further than a step of the slider, so each refresh wants a frame, but near the default, which holds the
# slider: the drag begins there, is counted from 0.2 s on, and comes no nearer than 40 points again. Only the app runs
# it, on any generated library, in the simulator of an iPhone 17 Pro. Nothing else may run on the Mac meanwhile: its
# load before and after is printed. The last line says whether the drags were as expected and the stops were seen, not
# whether the drags were fast enough. dragged.png is for looking at: the settings lie in the sheet with the line height
# at the least it was dragged to.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s64-line-height-dragged-in-the-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
app_data() {
  xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data
}
drag_line_height() {
  bash "$here/drive.sh" "$out/$1" app sleep:1 timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5 tap:315,803 sleep:2 \
    touchtiming:start scrolled:about-to-drag timeddrag:0.1,4,0.2,100,845,300,845,140,845,300,845,140,845 sleep:0.5 \
    touchtiming:end shot:dragged away:1 tap:366,573 sleep:1.5 >/dev/null
  sqlite3 "$(app_data)/Documents/scenario.sqlite" \
    "SELECT value FROM synced_settings WHERE setting = 'line_height'" > "$out/$1/line-height.txt"
}
stop_the_app_now_and_then() {
  python3 -I - "$SCENARIO_UDID" "$SCENARIO_BUNDLE" "$(app_data)/Documents/scrolled-about-to-drag.txt" "$1" <<'PY'
import os, signal, subprocess, sys, time

udid, bundle, about_to_drag, stops_file = sys.argv[1:]
earlier = os.path.getmtime(about_to_drag) if os.path.exists(about_to_drag) else None
deadline = time.clock_gettime(time.CLOCK_UPTIME_RAW) + 90
while not os.path.exists(about_to_drag) or os.path.getmtime(about_to_drag) == earlier:
    if time.clock_gettime(time.CLOCK_UPTIME_RAW) > deadline:
        sys.exit("the drag never came")
    time.sleep(0.05)
listed = subprocess.run(["xcrun", "simctl", "spawn", udid, "launchctl", "list"], capture_output=True, text=True, check=True)
app = next(int(line.split()[0]) for line in listed.stdout.splitlines() if f"UIKitApplication:{bundle}[" in line)
with open(stops_file, "w") as stops:
    for _ in range(35):
        os.kill(app, signal.SIGSTOP)
        stopped_at = time.clock_gettime(time.CLOCK_UPTIME_RAW)
        try:
            time.sleep(0.05)
        finally:
            os.kill(app, signal.SIGCONT)
        stops.write(f"{stopped_at:.4f} {time.clock_gettime(time.CLOCK_UPTIME_RAW):.4f}\n")
        time.sleep(0.2)
PY
}
echo "load before: $(sysctl -n vm.loadavg)"
for drag in first second third; do
  drag_line_height "$drag"
done
stop_the_app_now_and_then "$out/stops.txt" &
stopping=$!
drag_line_height stopped
wait "$stopping"
echo "load after: $(sysctl -n vm.loadavg)"
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, statistics, sys

REFRESH_S = 1 / 60
LEAVES_THE_DEFAULT_S = 0.2
out = sys.argv[1]


def lines(*path):
    return [line.split() for line in open(os.path.join(out, *path))]


def dragged(drag):
    timing = [(kind, float(at)) for kind, at in lines(drag, "app-scrolled-touch-timing.txt")]
    moves = [at for kind, at in timing if kind == "told-move"]
    began, ended = moves[0] + LEAVES_THE_DEFAULT_S, moves[-1]
    moves = [at for at in moves if at >= began]
    frames = [at for kind, at in timing if kind == "drawn" and began <= at <= ended + REFRESH_S]
    apart = [later - earlier for earlier, later in zip(frames, frames[1:])]
    missed = sum(max(0, round(gap / REFRESH_S) - 1) for gap in apart)
    took = []
    for at, following in zip(moves, moves[1:] + [ended + 1]):
        drawn = next((frame for frame in frames if at <= frame < following), None)
        if drawn is not None:
            took.append((drawn - at) * 1000)
    print(f"{drag}: {missed} of {len(frames) + missed} refreshes without a frame, the longest between two frames "
          f"{max(apart) * 1000:.1f} ms; from the app told of a move to its frame {statistics.median(took):.1f} ms at the "
          f"median, 95 in 100 within {statistics.quantiles(took, n=20)[-1]:.1f} ms, {max(took):.1f} ms at most")
    return began, ended, len(frames), missed


ok = True
missed_unstopped = []
for drag in ("first", "second", "third", "stopped"):
    began, ended, frames, missed = dragged(drag)
    saved = lines(drag, "line-height.txt")
    if not (3.5 < ended - began < 5 and frames > 60 and saved):
        print(f"FAIL: {drag} was no drag of the line height: {ended - began:.2f} s, {frames} frames, saved {saved}")
        ok = False
    if drag != "stopped":
        missed_unstopped.append(missed)
stops = [start for start, _ in lines("stops.txt") if began <= float(start) and float(start) + 0.05 <= ended]
seen = len(stops) > 5 and missed >= max(missed_unstopped) + 2 * len(stops)
print(f"{'pass' if seen else 'FAIL'}: {len(stops)} stops of 50 ms in the last drag count {missed} refreshes without a "
      f"frame, against {missed_unstopped}")
print("ALL AS EXPECTED" if ok and seen else "NOT AS EXPECTED")
PY
