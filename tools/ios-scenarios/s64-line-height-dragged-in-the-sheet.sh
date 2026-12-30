#!/bin/bash
# How many refreshes go without a frame while a finger drags the line height back and forth in the settings pane's
# sheet for four seconds, with the notebook laid out anew behind it (#1202). Three drags are measured, each in a launch
# of its own, and then a known bad case: the same drag with the whole app stopped for 35 ms at a time, longer than
# two refreshes. refreshes_without_a_frame.py counts them, and says which had a touch in time. Each stop has to
# leave such a refresh. A stop is 35 ms and not 50 to keep it near the least the count has to see, so where a run
# fails on the stops alone, look at their length first. The finger goes at least 2.6 points in a refresh, further than
# a step of the slider, so each move wants a frame, but near the default, which holds the slider: the drag begins
# there, is counted from 0.2 s on, and comes no nearer than 40 points again. Only the app runs it, on any generated
# library, in the simulator of an iPhone 17 Pro. The Mac's load before and after is printed. The last line says whether
# the drags were as expected and the stops were seen, not whether the drags were fast enough. dragged.png is for
# looking at: the settings lie in the sheet with the line height at 1.70.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s64-line-height-dragged-in-the-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
to_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5"
open_settings="tap:315,803 sleep:2"
drag_back_and_forth="timeddrag:0.1,4,0.2,100,845,300,845,140,845,300,845,140,845 sleep:0.5"
tick="tap:366,573 sleep:1.5"
app_data() {
  xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data
}
drag_line_height() {
  bash "$here/drive.sh" "$out/$1" app sleep:1 $to_info_sidebar $open_settings \
    touchtiming:start scrolled:about-to-drag $drag_back_and_forth \
    touchtiming:end shot:dragged away:1 $tick >/dev/null
  sqlite3 "$(app_data)/Documents/scenario.sqlite" \
    "SELECT value FROM synced_settings WHERE setting = 'line_height'" > "$out/$1/line-height.txt"
}
stop_the_app_now_and_then() {
  exec python3 -I - "$SCENARIO_UDID" "$SCENARIO_BUNDLE" "$(app_data)/Documents/scrolled-about-to-drag.txt" "$1" <<'PY'
import os, signal, subprocess, sys, time

udid, bundle, about_to_drag, stops_file = sys.argv[1:]
STOP_S = 0.035
app = None


def end_with_the_app_running(*_):
    if app is not None:
        os.kill(app, signal.SIGCONT)
    sys.exit("ended before its last stop")


signal.signal(signal.SIGTERM, end_with_the_app_running)


def now():
    return time.clock_gettime(time.CLOCK_UPTIME_RAW)


def written_at():
    try:
        return os.path.getmtime(about_to_drag)
    except FileNotFoundError:
        return None


earlier = written_at()
deadline = now() + 90
while written_at() in (None, earlier):
    if now() > deadline:
        sys.exit("the drag never came")
    time.sleep(0.05)
listed = subprocess.run(["xcrun", "simctl", "spawn", udid, "launchctl", "list"], capture_output=True, text=True, check=True)
app = next(int(line.split()[0]) for line in listed.stdout.splitlines() if f"UIKitApplication:{bundle}[" in line)
with open(stops_file, "w") as stops:
    for _ in range(35):
        stopped_at = now()
        try:
            os.kill(app, signal.SIGSTOP)
            time.sleep(STOP_S)
        finally:
            os.kill(app, signal.SIGCONT)
        stops.write(f"{stopped_at:.4f} {now():.4f}\n")
        time.sleep(0.2)
PY
}
echo "load before: $(sysctl -n vm.loadavg)"
for drag in first second third; do
  drag_line_height "$drag"
done
stop_the_app_now_and_then "$out/stops.txt" &
stopping=$!
trap 'kill "$stopping" 2>/dev/null || true' EXIT
drag_line_height stopped
wait "$stopping"
trap - EXIT
echo "load after: $(sysctl -n vm.loadavg)"
python3 -I "$here/refreshes_without_a_frame.py" "$out" | tee "$out/checks.txt"
