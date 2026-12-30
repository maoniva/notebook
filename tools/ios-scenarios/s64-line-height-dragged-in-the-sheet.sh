#!/bin/bash
# How many refreshes go without a frame while a finger drags the line height back and forth in the settings pane's
# sheet for four seconds, with the notebook laid out anew behind it (#1202). Three drags are measured, each in a launch
# of its own, and then a known bad case: the same drag with the whole app stopped for 50 ms at a time. By the host's
# touch timing, a refresh went without a frame where two frames in a row, or a frame and either end of the drag, came at
# least a refresh and a half apart. Those with a touch waiting are the app's: the simulator had made the next touch and
# no frame showed it. In the others the played finger itself was late, as on a busy Mac, and there was nothing to draw.
# The app being told late does not tell the two apart, since a busy main thread is told late too. Each stop has to
# leave a touch waiting for a refresh at least. The finger goes at least 2.6 points in a refresh, further than a step of
# the slider, so each move wants a frame, but near the default, which holds the slider: the drag begins there, is
# counted from 0.2 s on, and comes no nearer than 40 points again. Only the app runs it, on any generated library, in
# the simulator of an iPhone 17 Pro. The Mac's load before and after is printed. The last line says whether the drags were
# as expected and the stops were seen, not whether the drags were fast enough. dragged.png is for looking at: the
# settings lie in the sheet with the line height at 1.70.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s64-line-height-dragged-in-the-sheet"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1
export STOP_SECONDS=0.05
open_info_sidebar="timeddrag:0.02,0.15,0,330,128,30,128 sleep:1.5"
open_settings="tap:315,803 sleep:2"
drag_back_and_forth="timeddrag:0.1,4,0.2,100,845,300,845,140,845,300,845,140,845 sleep:0.5"
tick="tap:366,573 sleep:1.5"
app_data() {
  xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data
}
drag_line_height() {
  bash "$here/drive.sh" "$out/$1" app sleep:1 $open_info_sidebar $open_settings \
    touchtiming:start scrolled:about-to-drag $drag_back_and_forth \
    touchtiming:end shot:dragged away:1 $tick >/dev/null
  sqlite3 "$(app_data)/Documents/scenario.sqlite" \
    "SELECT value FROM synced_settings WHERE setting = 'line_height'" > "$out/$1/line-height.txt"
}
stop_the_app_now_and_then() {
  exec python3 -I - "$SCENARIO_UDID" "$SCENARIO_BUNDLE" "$(app_data)/Documents/scrolled-about-to-drag.txt" "$1" <<'PY'
import os, signal, subprocess, sys, time

udid, bundle, about_to_drag, stops_file = sys.argv[1:]
STOP_S = float(os.environ["STOP_SECONDS"])
signal.signal(signal.SIGTERM, lambda *_: sys.exit("ended before its last stop"))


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
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, statistics, sys

REFRESH_S = 1 / 60
LEAVES_THE_DEFAULT_S = 0.2
LINE_HEIGHT_AT_THE_END = "17000"
STOP_S = float(os.environ["STOP_SECONDS"])
UNSTOPPED = ("first", "second", "third")
out = sys.argv[1]


def lines(*path):
    return [line.split() for line in open(os.path.join(out, *path))]


def dragged(drag):
    """When the counted part of the drag began and ended and the gaps in it a touch waited through, or None where the finger
    did not drag the line height as it should."""
    timing = [(kind, float(at)) for kind, at in lines(drag, "app-scrolled-touch-timing.txt")]
    moves = [at for kind, at in timing if kind == "told-move"]
    began, ended = (moves[0] + LEAVES_THE_DEFAULT_S, moves[-1]) if moves else (0, 0)
    moves = [at for at in moves if at >= began]
    frames = [at for kind, at in timing if kind == "drawn" and began <= at <= ended + REFRESH_S]
    saved = lines(drag, "line-height.txt")
    if not (3.5 < ended - began < 5 and len(frames) > 60 and saved == [[LINE_HEIGHT_AT_THE_END]]):
        print(f"FAIL: {drag} was no drag of the line height: {ended - began:.2f} s, {len(frames)} frames, saved {saved}")
        return None
    fingers = [(float(made), float(came)) for kind, made, came, *_ in lines(drag, "app-scrolled-touch-timing-fingers.txt")
               if kind == "move"]
    missed, waited, waits, gaps, edges = 0, 0, [], [], [began, *frames, max(ended, frames[-1])]
    for earlier, later in zip(edges, edges[1:]):
        without_a_frame = max(0, round((later - earlier) / REFRESH_S) - 1)
        if without_a_frame:
            made = next((made for made, came in fingers if came > earlier), later)
            with_a_touch = min(without_a_frame, max(0, int((later - made) / REFRESH_S) - 1))
            waited += with_a_touch
            if with_a_touch:
                waits.append((earlier, later))
            gaps.append(f"{(later - earlier) * 1000:.0f} ms at {earlier - began:.2f} s, the next touch made "
                        f"{(made - earlier) * 1000:.0f} ms into it, {with_a_touch} of {without_a_frame} with it waiting")
        missed += without_a_frame
    took = []
    for at, following in zip(moves, moves[1:] + [ended + 1]):
        drawn = next((frame for frame in frames if at <= frame < following), None)
        if drawn is not None:
            took.append((drawn - at) * 1000)
    print(f"{drag}: {missed} of {len(frames) + missed} refreshes without a frame, {waited} of them with a touch "
          f"waiting; from the app told of a move to its frame {statistics.median(took):.1f} ms at the median, 95 in 100 within {statistics.quantiles(took, n=20)[-1]:.1f} ms, "
          f"{max(took):.1f} ms at most")
    if drag in UNSTOPPED:
        print("".join(f"  gap of {gap}\n" for gap in gaps), end="")
    return began, ended, waits


unstopped = [dragged(drag) for drag in UNSTOPPED]
stopped = dragged("stopped")
passed = stopped is not None and None not in unstopped
if passed:
    began, ended, waits = stopped
    stops = [(float(start), float(end)) for start, end in lines("stops.txt")]
    stops = [(start, end) for start, end in stops if began <= start and end <= ended]
    seen = sum(any(earlier < end and start < later for earlier, later in waits) for start, end in stops)
    passed = len(stops) > 5 and seen == len(stops)
    print(f"{'pass' if passed else 'FAIL'}: {seen} of {len(stops)} stops of {STOP_S * 1000:.0f} ms in the last drag left "
          f"a touch waiting")
print("ALL AS EXPECTED" if passed else "NOT AS EXPECTED")
PY
