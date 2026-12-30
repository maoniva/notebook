"""How many refreshes went without a frame while a finger dragged a slider, in the recordings of
s64-line-height-dragged-in-the-sheet.sh, and in how many of them the next touch had come in time.

    python3 -I refreshes_without_a_frame.py <folder of the recordings>

A refresh went without a frame where two frames in a row, or a frame and either end of the drag, came at least a refresh
and a half apart. The next touch had come in time for it when the simulator made it as long before as the touches that
95 in 100 of the drag's frames showed, or 8 ms before where those took longer, as touches made later than that were shown
too. Such a refresh was missed by the app, or by what hands it the touch: where the app was told late, a busy main thread
and a slow simulator look alike. In the others the played finger itself was late, and there was nothing new to draw.
The first frame after the drag's last move counts as that move's, however late it came: the finger goes further than a
step of the slider in each refresh, so its last move wants a frame like the others."""
from __future__ import annotations

import os
import statistics
import sys
from dataclasses import dataclass

REFRESH_S = 1 / 60
LEAVES_THE_DEFAULT_S = 0.2
LONGEST_LEAD_NEEDED_S = 0.008
LONGEST_BETWEEN_FRAMES_OF_REFRESHES_IN_A_ROW_S = 1.2 * REFRESH_S
SHORTEST_DRAG_S, LONGEST_DRAG_S = 3.5, 5
FEWEST_TOUCHES = FEWEST_FRAMES = 60
FEWEST_STOPS = 6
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
    """A time between two frames in which refreshes went without one, and the touch that came next, if any did."""
    began: float
    ended: float
    refreshes_without_a_frame: int
    refreshes_with_a_touch_in_time: int
    next_touch: Touch | None


class NoDrag(Exception):
    """What shows that a recording holds no drag of the line height."""


def fields_of_each_line(*path):
    with open(os.path.join(*path)) as file:
        return [line.split() for line in file]


def read_drag(folder):
    timing = [(kind, float(at)) for kind, at in fields_of_each_line(folder, "app-scrolled-touch-timing.txt")]
    moves = [at for kind, at in timing if kind == "told-move"]
    if not moves:
        raise NoDrag("the app was told of no move")
    began, ended = moves[0] + LEAVES_THE_DEFAULT_S, moves[-1]
    frames = [at for kind, at in timing if kind == "drawn" and began <= at <= ended]
    frame_of_the_last_move = next((at for kind, at in timing if kind == "drawn" and at > ended), None)
    if frame_of_the_last_move is not None:
        frames.append(frame_of_the_last_move)
    touches = [Touch(float(made), float(told))
               for kind, made, told, *_ in fields_of_each_line(folder, "app-scrolled-touch-timing-fingers.txt")
               if kind == "move" and float(told) >= began]
    before_the_last_frame = sum(touch.told_at <= frames[-1] for touch in touches) if frames else 0
    saved = fields_of_each_line(folder, "line-height.txt")
    if (not SHORTEST_DRAG_S < ended - began < LONGEST_DRAG_S or before_the_last_frame < FEWEST_TOUCHES
            or len(frames) < FEWEST_FRAMES or saved != [[LINE_HEIGHT_AT_THE_END]]):
        raise NoDrag(f"{ended - began:.2f} s, {before_the_last_frame} touches before the last frame, {len(frames)} "
                     f"frames, saved {saved}")
    return Drag(began, ended, touches, frames)


def next_touch_after(drag, frame):
    return next((touch for touch in drag.touches if touch.told_at > frame), None)


def lead_needed(drag):
    """How long before a refresh a touch has to be made to be shown in it."""
    leads = []
    for earlier, later in zip(drag.frames, drag.frames[1:]):
        touch = next_touch_after(drag, earlier)
        if touch and touch.told_at <= later and later - earlier < LONGEST_BETWEEN_FRAMES_OF_REFRESHES_IN_A_ROW_S:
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
        touch = next_touch_after(drag, earlier)
        in_time = sum(touch.made_at <= earlier + number * REFRESH_S - needed
                      for number in range(1, refreshes + 1)) if touch else 0
        gaps.append(Gap(earlier, later, refreshes, in_time, touch))
    return gaps


def print_drag(name, drag, gaps):
    without_a_frame = sum(gap.refreshes_without_a_frame for gap in gaps)
    in_time = sum(gap.refreshes_with_a_touch_in_time for gap in gaps)
    took = [(next(frame for frame in drag.frames if frame >= touch.told_at) - touch.told_at) * 1000
            for touch in drag.touches if touch.told_at <= drag.frames[-1]]
    print(f"{name}: {without_a_frame} of {len(drag.frames) + without_a_frame} refreshes without a frame, {in_time} of "
          f"them with a touch in time; from the app told of a move to the next frame {statistics.median(took):.1f} ms "
          f"at the median, 95 in 100 within {statistics.quantiles(took, n=20)[-1]:.1f} ms, {max(took):.1f} ms at most")


def print_gap(drag, gap):
    if gap.next_touch:
        made, told = ((at - gap.began) * 1000 for at in (gap.next_touch.made_at, gap.next_touch.told_at))
        next_touch = f"the next touch made {made:.0f} ms and told {told:.0f} ms into it"
    else:
        next_touch = "no touch after it"
    print(f"  gap of {(gap.ended - gap.began) * 1000:.0f} ms at {gap.began - drag.began:.2f} s, {next_touch}, in time "
          f"for {gap.refreshes_with_a_touch_in_time} of {gap.refreshes_without_a_frame}")


def every_stop_seen(folder, drag, gaps):
    stops = [(float(start), float(end)) for start, end in fields_of_each_line(folder, "stops.txt")]
    stops = [(start, end) for start, end in stops if drag.began <= start and end <= drag.ended]
    seen = sum(any(gap.began < end and start < gap.ended and gap.refreshes_with_a_touch_in_time for gap in gaps)
               for start, end in stops)
    enough = len(stops) >= FEWEST_STOPS and seen == len(stops)
    print(f"{'pass' if enough else 'FAIL'}: {seen} of {len(stops)} stops of the app in the last drag left a refresh without "
          f"a frame with a touch in time")
    return enough


def main(folder):
    as_expected = True
    for name in (*UNSTOPPED, "stopped"):
        try:
            drag = read_drag(os.path.join(folder, name))
        except NoDrag as shown:
            print(f"FAIL: {name} was no drag of the line height: {shown}")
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
