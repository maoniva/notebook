"""Checks the probe's samples against the springs it logged: fit.py <log.txt>.

For each show and each dismissal it fits when the spring started, then prints the largest difference between the
sampled scale and opacity and the spring's, and the sampled curve beside the spring's at each frame. The first moving
frame is left out of the fit: its display link time is sometimes a dropped frame away from the frame drawn."""
import math
import re
import sys

SPRINGS = {"present": (522.923, 38.875), "dismiss": (372.889, 32.828)}


def spring(stiffness, damping, t):
    """How far a spring of mass 1 has gone from 0 towards 1 after t seconds, starting still."""
    if t <= 0:
        return 0.0
    natural = math.sqrt(stiffness)
    ratio = damping / (2 * natural)
    damped = natural * math.sqrt(1 - ratio * ratio)
    decay = math.exp(-ratio * natural * t)
    return 1 - decay * (math.cos(damped * t) + ratio * natural / damped * math.sin(damped * t))


def runs(path):
    current = None
    for line in open(path):
        mark = re.match(r"MARK (present|dismiss)", line)
        if mark:
            current = {"kind": mark.group(1), "samples": []}
            yield current
            continue
        frame = re.match(r"frame t=([0-9.]+)", line)
        if frame:
            time = float(frame.group(1))
        sample = re.search(r"  _UIEditMenuListView 0x\S+ alpha=\S+ opacity=([0-9.]+) scale=\(([0-9.]+),", line)
        if sample and current is not None:
            current["samples"].append((time, float(sample.group(1)), float(sample.group(2))))


def expected(kind, x):
    if kind == "present":
        return x, 0.2 + 0.8 * x
    return 1 - x, 1 - 0.8 * x


for run in list(runs(sys.argv[1])):
    kind = run["kind"]
    stiffness, damping = SPRINGS[kind]
    samples = run["samples"]
    moving = [s for s in samples if 0.0005 < s[1] < 0.9995 and 0.2005 < s[2] < 0.9995]
    if not moving:
        continue
    best = None
    for step in range(0, 400):
        start = moving[1][0] - step / 4000.0
        error = 0.0
        for time, opacity, scale in moving[1:]:
            want_opacity, want_scale = expected(kind, spring(stiffness, damping, time - start))
            error = max(error, abs(opacity - want_opacity), abs(scale - want_scale))
        if best is None or error < best[0]:
            best = (error, start)
    error, start = best
    print(f"{kind}: spring started {1000 * (moving[1][0] - start):.1f} ms before the second moving frame; "
          f"largest difference {error:.4f}; frames moving {len(moving)}")
    for time, opacity, scale in samples:
        elapsed = time - start
        if -0.02 < elapsed < 0.5:
            want_opacity, want_scale = expected(kind, spring(stiffness, damping, elapsed))
            print(f"  {1000 * elapsed:6.1f} ms  opacity {opacity:.4f} (spring {want_opacity:.4f})  "
                  f"scale {scale:.4f} (spring {want_scale:.4f})")
