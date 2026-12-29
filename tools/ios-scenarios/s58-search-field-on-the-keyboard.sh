#!/bin/bash
# The search field stays on the keyboard's top as it rises and sinks (#1090). The first rise after a launch, Close
# Search, a second rise, the emoji keyboard and back, which change its height while it is up, a scroll of the note list,
# which lowers it, a third rise and the opening of a hit, which lowers it as the sidebar slides away, are recorded. In
# no frame is the field covered at a tenth of the speed; at full speed the check of that fails, since the rising
# keyboard covers part of it in some frames of the simulator (#1144). At a tenth of UIKit's speed its foot is as far
# above the keyboard's top as at rest, within a point, in the middle one of the distances from where the keyboard
# reaches it, and at most 10 points off in the others. The same again with Reduce Motion. At full speed it is at most 60
# points off: the simulator shows the keyboard up to twice between two frames of the app's, and in one refresh the
# keyboard goes up to 45 points. The app's frame log says that it is told of the keyboard soon after a move is announced
# and at each refresh of it, but for a few on a busy Mac, and at full speed that a frame begins within each move the
# keyboard slides in but the last two, and that no frame from one move's announcement to the next one's takes over 50 ms
# to draw. The foot is measured down the middle of Close Search, which stands level with the field, and where New Note
# stands once the search is closed; as a hit opens it slides out from under the measure, so that move is recorded for
# looking at and only its frame log is checked: the app draws the opened note before the keyboard sinks. The owner
# accepted these distances on 29 December 2026. The app readies the graphics card as the one shipped does. Full speed is
# recorded first, so install the app afresh before each run: the first opening after an install is the one that has most
# to ready (#1121). The list is scrolled to its end before the last search, so that the tap on a hit lands on a row and
# not between two. The last tap, on the opened note's text, gives the app a text input for its final state, and brings
# the keyboard up once more, with no search field to measure and no frame of the app's in it, since iOS draws the caret.
# Only the app runs it, on a library made by `generate-library` with `--text note.txt` given 40 times, in the simulator
# of an iPhone 17 Pro, whose places the touches and the measuring go by. It needs `ffmpeg`. The last line says whether
# every check is as expected. The pictures are for looking at: the list's last rows above the field, and a hit opened.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
name="s58-search-field-on-the-keyboard"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
export SCENARIO_KEYBOARD_DOWN=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1 SIMCTL_CHILD_NOTEBOOK_FIRST_USE=warm-up
errors="$HOME/Library/Caches/notebook-ios-scenarios-$name"
export SCENARIO_STDERR="$errors"
set_slow_motion() {
  local state=com.apple.UIKit.SimulatorSlowMotionAnimationState
  xcrun simctl spawn "$SCENARIO_UDID" notifyutil -s "$state" "$1" -p "$state" >/dev/null
}
set_reduce_motion() {
  xcrun simctl spawn "$SCENARIO_UDID" defaults write com.apple.Accessibility ReduceMotionEnabled -bool "$1"
  xcrun simctl spawn "$SCENARIO_UDID" notifyutil -p com.apple.accessibility.cache.reduce.motion >/dev/null
}
video=""
put_back() {
  [ -z "$video" ] || kill -INT "$video" 2>/dev/null || true
  rm -f "$errors-app.txt"
  set_slow_motion 0
  set_reduce_motion false
}
trap put_back EXIT
search="39,803" close_search="363,531" next_keyboard="42,840"
start_recording() {
  local said="$1/recording.txt"
  for _ in 1 2 3; do
    xcrun simctl io "$SCENARIO_UDID" recordVideo --codec h264 --force "$1/moves.mp4" >"$said" 2>&1 &
    video=$!
    for _ in $(seq 40); do
      grep -q "Recording started" "$said" && return
      kill -0 "$video" 2>/dev/null || break
      sleep 0.25
    done
    kill -INT "$video" 2>/dev/null || true
    wait "$video" || true
  done
  video=""
  echo "The simulator did not start recording:" >&2
  cat "$said" >&2
  return 1
}
record() {
  local pass="$1" rest="$2"
  mkdir -p "$out/$pass"
  start_recording "$out/$pass"
  bash "$here/drive.sh" "$out/$pass" app sleep:1 "drag:0.05,0.4,0.2,10,450,330,450" sleep:2 \
    "tap:$search" "sleep:$rest" shot:risen "tap:$close_search" "sleep:$rest" shot:closed "tap:$search" "sleep:$rest" \
    "tap:$next_keyboard" "sleep:$rest" shot:emoji "tap:$next_keyboard" "sleep:$rest" "soft:rust" "sleep:$rest" \
    "drag:0.05,0.4,0.2,200,300,200,450" "sleep:$rest" shot:scrolled \
    "drag:0.05,0.4,0.2,200,600,200,250" "sleep:$rest" "tap:200,803" "sleep:$rest" \
    "tap:200,330" "sleep:$rest" shot:hit "tap:200,400" "sleep:$rest" >/dev/null
  kill -INT "$video"
  wait "$video" || true
  video=""
  mv "$errors-app.txt" "$out/$pass/log.txt"
}
set_reduce_motion false
set_slow_motion 0
record full-speed 2
set_slow_motion 1
record slowed 6
set_reduce_motion true
record slowed-reduced-motion 6
python3 -I - "$out" <<'PY' | tee "$out/checks.txt"
import os, re, subprocess, sys

out = sys.argv[1]
PIXELS_A_POINT = 3
ACROSS, FIRST_ROW, ROWS = 1089, 1300, 1322
FOOT_AT_REST, ABOVE_KEYBOARD, CONTROL_HEIGHT = 826, 12, 46
MOVES = ["the first rise", "Close Search", "the second rise", "the emoji keyboard", "the letters again", "a scroll of the list",
         "the rise before a hit", "opening a hit", "the tap on the opened note"]
TOP_OF_LETTERS, TOP_OF_EMOJI, LEAST_TOP_WHEN_GONE = 566, 486, 850
ENDS_OF_MOVES = ["letters", "gone", "letters", "emoji", "letters", "gone", "letters", "gone", "letters"]
MOVES_WITH_NO_FIELD_IN_SIGHT = MOVES[-2:]
STILL_BETWEEN_MOVES_IN_SECONDS = 1
FARTHEST_OFF = {"full-speed": 60, "slowed": 10, "slowed-reduced-motion": 10}
REFRESH_IN_MS, MISSED_ALLOWED_IN_A_MOVE, MISSED_ALLOWED_SHARE = 1000 / 60, 2, 0.05
LONGEST_UNTOLD_IN_MS, LONGEST_DRAWING_IN_MS = 100, 50
TIMES_AS_LONG = {"full-speed": 1, "slowed": 10, "slowed-reduced-motion": 10}
TYPING = "the typing of a search"
ANNOUNCED = MOVES[:5] + [TYPING] + MOVES[5:]
AT_ONCE = ["the emoji keyboard", "the letters again", TYPING]


def output_of(*command):
    return subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout


def columns(video):
    times = output_of("ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "frame=pts_time", "-of",
                      "csv=p=0", video).decode().split()
    # Two pixels across, as the smallest crop of a recording's halved colours.
    pixels = output_of("ffmpeg", "-v", "fatal", "-i", video, "-fps_mode", "passthrough", "-vf",
                       f"crop=2:{ROWS}:{ACROSS}:{FIRST_ROW}", "-pix_fmt", "gray", "-f", "rawvideo", "-")
    for number, time in enumerate(times):
        yield float(time.strip(",")), pixels[number * 2 * ROWS:(number + 1) * 2 * ROWS:2]


def keyboard_top(column):
    for row in range(8, ROWS - 20):
        if max(column[row - 6:row]) >= 238 and all(222 <= grey <= 231 for grey in column[row:row + 20]):
            return row - 3
    return None


def button_foot(column, above):
    # The control has no edge line: its light fill ends at a shadow that grows lighter slowly.
    for row in range(above - 4, 3, -1):
        if min(column[row - 3:row - 1]) >= 248 and all(236 <= grey <= 243 for grey in column[row:row + 4]):
            return row
    # With the shadow under it behind the keyboard, its top is as far above its foot as it is high.
    for row in range(above - 2, 3, -1):
        if all(244 <= grey <= 249 for grey in column[row - 4:row]) and min(column[row + 1:row + 3]) >= 252:
            return row + CONTROL_HEIGHT * PIXELS_A_POINT
    return None


def moves_of_keyboard(video):
    moves, last_top, last_moved = [], None, None
    for time, column in columns(video):
        if len(column) < ROWS:
            break
        top = keyboard_top(column)
        if top == last_top:
            continue
        if last_moved is None or time - last_moved > STILL_BETWEEN_MOVES_IN_SECONDS:
            moves.append([])
        last_top, last_moved = top, time
        if top is not None:
            foot = button_foot(column, top)
            in_points = lambda row: round((row + FIRST_ROW) / PIXELS_A_POINT, 1)
            moves[-1].append((round(time, 3), in_points(top), foot and in_points(foot)))
    return whole_moves(moves)


def whole_moves(moves):
    # Close Search is as grey as the keyboard while it is pressed, and reads as a top between the two keyboards'.
    of_keyboard = [[frame for frame in move if not TOP_OF_EMOJI + 1 < frame[1] < TOP_OF_LETTERS - 1] for move in moves]
    whole, left_out, end_before = [], [], "gone"
    for move in filter(None, of_keyboard):
        if end_of(move) not in (None, end_before):
            whole.append(move)
            end_before = end_of(move)
        else:
            left_out.append(move)
    return whole, left_out


def end_of(move):
    top = move[-1][1]
    if top > LEAST_TOP_WHEN_GONE:
        return "gone"
    return next((what for what, place in (("letters", TOP_OF_LETTERS), ("emoji", TOP_OF_EMOJI)) if abs(top - place) <= 1), None)


class Announced:
    def __init__(self, at, seconds):
        self.at_once = seconds is None
        self.at, self.told_last, self.ends = at, at, at + (seconds or 0) * 1000
        self.told = self.missed = 0
        self.longest_untold = 0.0
        self.drawings = []

    def untold_until(self, at):
        untold = at - self.told_last
        if self.told > 0:
            self.missed += max(0, round(untold / REFRESH_IN_MS) - 1)
        self.longest_untold = max(self.longest_untold, untold)
        self.told_last = max(self.told_last, at)

    def tell(self, at):
        self.untold_until(at)
        self.told += 1

    def followed(self):
        return (self.told > 0 and self.longest_untold <= LONGEST_UNTOLD_IN_MS
                and self.missed <= max(MISSED_ALLOWED_IN_A_MOVE, MISSED_ALLOWED_SHARE * self.told))

    def draw(self, presented_at, app_ms, draw_ms):
        self.drawings.append((draw_ms, presented_at - draw_ms - app_ms - self.at))

    def drawn_in_the_move(self):
        lasts = self.ends - self.at
        return sum(self.at_once or began <= lasts for _, began in self.drawings)

    def said_of_drawings(self):
        if not self.drawings:
            return "0 frames"
        longest, began = max(self.drawings)
        return (f"{len(self.drawings)} frames, {self.drawn_in_the_move()} of them in the move's {self.ends - self.at:.0f} ms, "
                f"at most {longest:.1f} ms, begun {began:.0f} ms after the announcement")

    def __repr__(self):
        return f"told {self.told} times, {self.missed} refreshes missed, at most {self.longest_untold:.0f} ms apart"


def announced_in(log, times_as_long):
    announced = []
    for line in open(log, errors="replace"):
        since_start = re.search(r"since_start_ms=([\d.]+)", line)
        if line.startswith("keyboard move announced"):
            seconds = re.search(r" seconds=([\d.]+)", line)
            announced.append(Announced(float(since_start[1]), float(seconds[1]) * times_as_long if seconds else None))
        elif line.startswith("keyboard moved") and announced:
            announced[-1].tell(float(since_start[1]))
        elif (drawing := re.search(r"^frame \d+ presented: .* app_ms=([\d.]+) draw_ms=([\d.]+)", line)) and announced:
            announced[-1].draw(float(since_start[1]), float(drawing[1]), float(drawing[2]))
    for move in announced:
        move.untold_until(move.ends)
    return announced


checks = []


def check(what, passed, seen):
    checks.append(passed)
    print(f"{'pass' if passed else 'FAIL'}: {what} ({seen})")


for recording in ("full-speed", "slowed", "slowed-reduced-motion"):
    moves, left_out = moves_of_keyboard(os.path.join(out, recording, "moves.mp4"))
    for move in left_out:
        print(f"left out of {recording}'s moves: {len(move)} frames, {move[0][:2]} to {move[-1][:2]}")
    with open(os.path.join(out, recording, "measured.txt"), "w") as measured:
        for number, move in enumerate(moves):
            for time, top, foot in move:
                print(number, time, top, foot, foot and round(top - foot, 1), file=measured)
    # A recording shows the last tap's move only at times: over the note's text its keyboard's top is seldom read.
    ends = [end_of(move) for move in moves]
    check(f"{recording}: the keyboard makes the moves up to {MOVES[-2]}, and none but {MOVES[-1]}'s after",
          ends in (ENDS_OF_MOVES[:-1], ENDS_OF_MOVES), ends)
    for what, move in zip(MOVES, moves):
        reached = [(top, foot) for _, top, foot in move if top <= FOOT_AT_REST + ABOVE_KEYBOARD]
        gaps = sorted(round(top - foot, 1) for top, foot in reached if foot)
        near = sum(abs(gap - ABOVE_KEYBOARD) <= 1 for gap in gaps)
        seen = f"{near} of {len(reached)} within a point, {gaps[0]} to {gaps[-1]}" if gaps else f"none of {len(reached)}"
        if what in MOVES_WITH_NO_FIELD_IN_SIGHT:
            continue
        check(f"{recording}, {what}: never covered", bool(gaps) and len(gaps) == len(reached) and gaps[0] > 0, seen)
        off = max((abs(gap - ABOVE_KEYBOARD) for gap in gaps), default=0)
        check(f"{recording}, {what}: at most {FARTHEST_OFF[recording]} points off", off <= FARTHEST_OFF[recording], seen)
        if recording == "full-speed":
            continue
        check(f"{recording}, {what}: as far above the keyboard as at rest", bool(gaps) and abs(gaps[len(gaps) // 2] - ABOVE_KEYBOARD) <= 1, seen)
    announced = announced_in(os.path.join(out, recording, "log.txt"), TIMES_AS_LONG[recording])
    at_once = [what for what, move in zip(ANNOUNCED, announced) if move.at_once]
    check(f"{recording}: the app hears of {len(ANNOUNCED)} moves, and of {', '.join(AT_ONCE)} at once",
          len(announced) == len(ANNOUNCED) and at_once == AT_ONCE, f"{len(announced)}, at once {at_once}")
    for what, move in zip(ANNOUNCED, announced):
        if what not in AT_ONCE:
            check(f"{recording}, {what}: the app is told of the keyboard at each refresh, but for a few", move.followed(), move)
        if recording == "full-speed":
            drawn = move.drawn_in_the_move() > 0 or what in MOVES_WITH_NO_FIELD_IN_SIGHT
            quick = all(took <= LONGEST_DRAWING_IN_MS for took, _ in move.drawings)
            check(f"{recording}, {what}: frames are drawn in it, none to the next move taking over {LONGEST_DRAWING_IN_MS} ms",
                  drawn and quick, move.said_of_drawings())
print("ALL AS EXPECTED" if all(checks) else "NOT AS EXPECTED")
PY
