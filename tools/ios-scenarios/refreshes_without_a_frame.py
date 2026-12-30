"""How many refreshes went without a frame while a finger dragged a slider, in the recordings of
s64-line-height-dragged-in-the-sheet.sh, and in how many of them the next touch had come in time.

    python3 -I refreshes_without_a_frame.py <folder of the recordings>

A refresh went without a frame where two frames in a row, or a frame and either end of the drag, came at least a refresh
and a half apart. The next touch had come in time for it when the simulator made it as long before as the touches that
95 in 100 of the drag's frames showed, or 8 ms before where those took longer, as touches made later than that were shown
too. Such a refresh was missed by the app, or by what hands it the touch: where the app was told late, a busy main thread
and a slow simulator look alike. In the others the played finger itself was late, and there was nothing new to draw."""
import os
import statistics
import sys
from dataclasses import dataclass

REFRESH_S = 1 / 60
LEAVES_THE_DEFAULT_S = 0.2
LONGEST_LEAD_NEEDED_S = 0.008
LINE_HEIGHT_AT_THE_END = "17000"
UNSTOPPED = ("first", "second", "third")


@dataclass
class Touch:
    made_at: float
    told_at: float


@dataclass
class Drag:
    """The counted part of a drag: when it began and ended, its touches and its frames."""
    began: float
    ended: float
    touches: list
    frames: list


@dataclass
class Gap:
    """A time between two frames in which refreshes went without one."""
    began: float
    ended: float
    refreshes: int
    refreshes_with_a_touch_in_time: int
    next_touch: Touch


def lines(*path):
    with open(os.path.join(*path)) as file:
        return [line.split() for line in file]


def read_drag(folder):
    """The drag recorded in `folder`, or what shows that it was no drag of the line height."""
    timing = [(kind, float(at)) for kind, at in lines(folder, "app-scrolled-touch-timing.txt")]
    moves = [at for kind, at in timing if kind == "told-move"]
    if not moves:
        return "the app was told of no move"
    began, ended = moves[0] + LEAVES_THE_DEFAULT_S, moves[-1]
    touches = [Touch(float(made), float(told))
               for kind, made, told, *_ in lines(folder, "app-scrolled-touch-timing-fingers.txt")
               if kind == "move" and float(told) >= began]
    frames = [at for kind, at in timing if kind == "drawn" and began <= at <= ended + REFRESH_S]
    saved = [line for line, in lines(folder, "line-height.txt")]
    if not 3.5 < ended - began < 5 or len(touches) < 60 or len(frames) < 60 or saved != [LINE_HEIGHT_AT_THE_END]:
        return f"{ended - began:.2f} s, {len(touches)} touches, {len(frames)} frames, saved {saved}"
    return Drag(began, ended, touches, frames)


def next_touch_after(drag, frame):
    return next((touch for touch in drag.touches if touch.told_at > frame), None)


def lead_needed(drag):
    """How long before a refresh a touch has to be made to be shown in it."""
    leads = []
    for earlier, later in zip(drag.frames, drag.frames[1:]):
        touch = next_touch_after(drag, earlier)
        if touch and touch.told_at <= later and later - earlier < 1.2 * REFRESH_S:
            leads.append(later - touch.made_at)
    if len(leads) < 2:
        return LONGEST_LEAD_NEEDED_S
    return min(statistics.quantiles(leads, n=20)[0], LONGEST_LEAD_NEEDED_S)


def gaps_of(drag):
    needed = lead_needed(drag)
    edges = [drag.began, *drag.frames, max(drag.ended, drag.frames[-1])]
    gaps = []
    for earlier, later in zip(edges, edges[1:]):
        refreshes = round((later - earlier) / REFRESH_S) - 1
        if refreshes < 1:
            continue
        touch = next_touch_after(drag, earlier) or Touch(later, later)
        in_time = sum(touch.made_at <= earlier + number * REFRESH_S - needed for number in range(1, refreshes + 1))
        gaps.append(Gap(earlier, later, refreshes, in_time, touch))
    return gaps


def print_drag(name, drag, gaps):
    missed = sum(gap.refreshes for gap in gaps)
    in_time = sum(gap.refreshes_with_a_touch_in_time for gap in gaps)
    took = [(next(frame for frame in drag.frames if frame >= touch.told_at) - touch.told_at) * 1000
            for touch in drag.touches if touch.told_at <= drag.frames[-1]]
    print(f"{name}: {missed} of {len(drag.frames) + missed} refreshes without a frame, {in_time} of them with a touch in "
          f"time; from the app told of a move to the next frame {statistics.median(took):.1f} ms at the median, 95 in 100 "
          f"within {statistics.quantiles(took, n=20)[-1]:.1f} ms, {max(took):.1f} ms at most")


def print_gap(drag, gap):
    made, told = ((at - gap.began) * 1000 for at in (gap.next_touch.made_at, gap.next_touch.told_at))
    print(f"  gap of {(gap.ended - gap.began) * 1000:.0f} ms at {gap.began - drag.began:.2f} s, the next touch made "
          f"{made:.0f} ms and told {told:.0f} ms into it, in time for {gap.refreshes_with_a_touch_in_time} of "
          f"{gap.refreshes}")


def every_stop_seen(folder, drag, gaps):
    stops = [(float(start), float(end)) for start, end in lines(folder, "stops.txt")]
    stops = [(start, end) for start, end in stops if drag.began <= start and end <= drag.ended]
    seen = sum(any(gap.began < end and start < gap.ended and gap.refreshes_with_a_touch_in_time for gap in gaps)
               for start, end in stops)
    enough = len(stops) > 5 and seen == len(stops)
    print(f"{'pass' if enough else 'FAIL'}: {seen} of {len(stops)} stops of the app in the last drag left a refresh without "
          f"a frame with a touch in time")
    return enough


def main(folder):
    as_expected = True
    for name in (*UNSTOPPED, "stopped"):
        drag = read_drag(os.path.join(folder, name))
        if isinstance(drag, str):
            print(f"FAIL: {name} was no drag of the line height: {drag}")
            as_expected = False
            continue
        gaps = gaps_of(drag)
        print_drag(name, drag, gaps)
        if name == "stopped":
            as_expected = every_stop_seen(folder, drag, gaps) and as_expected
        else:
            for gap in gaps:
                print_gap(drag, gap)
    print("ALL AS EXPECTED" if as_expected else "NOT AS EXPECTED")


if __name__ == "__main__":
    main(sys.argv[1])
