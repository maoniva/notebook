"""Fits one motion to every swipe run.sh kept: how far a paged UIScrollView goes in each refresh of the screen after
the lift, from the step before it and what is left to go. Prints the motion's numbers, the spring they are, and how
far the worst refresh of each swipe is from it.

Usage: fit.py <folder>
"""

import math
import sys
from pathlib import Path

REFRESHES_A_SECOND = 60


def least_squares(rows):
    """The two factors p and q with p * x + q * y nearest z over the (x, y, z) of `rows`."""
    xx = sum(x * x for x, _, _ in rows)
    xy = sum(x * y for x, y, _ in rows)
    yy = sum(y * y for _, y, _ in rows)
    xz = sum(x * z for x, _, z in rows)
    yz = sum(y * z for _, y, z in rows)
    divisor = xx * yy - xy * xy
    return (xz * yy - yz * xy) / divisor, (yz * xx - xz * xy) / divisor


swipes = []
for path in sorted(Path(sys.argv[1]).glob("*-[0-9]*.txt")):
    lines = [line.split() for line in path.read_text().splitlines()]
    release = next(line for line in lines if line[0] == "release")
    lifted, given, target = float(release[1]), float(release[3][6:]) * 1000, float(release[5][7:])
    offsets = [float(line[2]) for line in lines if line[0] == "offset" and float(line[1]) > lifted - 0.02]
    way = 1 if target > offsets[0] else -1
    left = [way * (target - offset) for offset in offsets]
    while left[0] == left[1]:
        left = left[1:]
    swipes.append((path.stem, way * given, left))

later = [(a - b, b, b - c) for _, _, left in swipes for a, b, c in zip(left, left[1:], left[2:-2])]
kept, pulled = least_squares(later)
from_rest, from_speed = least_squares([(left[0], given, left[0] - left[1]) for _, given, left in swipes])
print(f"first step: {from_rest:.4f} of what is left, and {from_speed * 1000:.2f} ms at the speed given")
print(f"each later step: {kept:.4f} of the step before, and {pulled:.4f} of what is left")
fade = -math.log(kept) / 2 * REFRESHES_A_SECOND
turn = math.acos((1 - pulled + kept) / 2 / math.sqrt(kept)) * REFRESHES_A_SECOND
frequency = math.hypot(fade, turn)
print(f"a spring of frequency {frequency:.1f} a second, damped {fade / frequency:.2f} of critically, cut off at its goal")

for name, given, left in swipes:
    at, step, worst = left[0], None, 0.0
    for measured in left[1:]:
        step = from_rest * at + from_speed * given if step is None else kept * step + pulled * at
        at = max(0.0, at - step)
        worst = max(worst, abs(at - measured))
    print(f"{name}: given {given:.0f}, left {left[0]:.0f}, worst refresh {worst:.2f} points off")
