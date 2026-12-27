"""Reads swipes recorded by run.sh (paging.txt pieces) or by tools/ios-scenarios/s34-pane-settle.sh (the app's
recording and its fingers) and prints a row for each: the finger's speed as it lifted, by several measures, where the
page or pane went, and how long after the lift it was 90% of the way there and within half a point of it. A second table gives each
swipe that went less than half the screen, by its speed, and whether it changed the page or pane.

Usage: settle.py probe <folder> | settle.py app <folder of s34-pane-settle-<run> folders>
"""

import re
import statistics
import sys
from pathlib import Path

WIDTH = 402.0
PAN_STARTS_AFTER = 12.0
SWIPES_AT_Y = 500.0
WINDOW = 0.054
RESTS_AFTER = 0.050


def windowed(places, lifted_at, window=WINDOW):
    """The speed the app's `PanesPan` gives: over the places of the last `window`, or the last two, and none once the
    finger has rested that long. The app goes by the touches' own times, and went by when it was told of them until
    #989, which "ours by told time" still gives."""
    down_x = places[0][1]
    started = next((i for i, (_, x) in enumerate(places) if abs(x - down_x) >= PAN_STARTS_AFTER), None)
    if started is None:
        return 0.0
    kept = places[started:]
    last = kept[-1]
    inside = [place for place in kept if place[0] >= last[0] - window]
    if len(inside) < 2:
        inside = kept[-2:]
    seconds = inside[-1][0] - inside[0][0]
    if seconds <= 0 or lifted_at - last[0] > min(window, RESTS_AFTER):
        return 0.0
    return (inside[-1][1] - inside[0][1]) / seconds


def described(fingers, track, pan=None, given=None):
    """`track` is (time, how far the page or pane has gone the way of the swipe's page), 0 at rest before it."""
    up = next(f for f in fingers if f[0] in ("up", "cancel"))
    moves = [f for f in fingers if f[0] in ("down", "move")]
    done = [(f[1], f[3]) for f in moves]
    told = [(f[2], f[3]) for f in moves]
    steps = [abs(b[1] - a[1]) / (b[0] - a[0]) for a, b in zip(done, done[1:]) if b[0] > a[0]]
    lifted = up[2]
    after = [(t, x) for t, x in track if t >= lifted]
    before = [(t, x) for t, x in track if t < lifted]
    at_lift = before[-1][1] if before else after[0][1]
    rest = after[-1][1]
    distance = rest - at_lift
    ninety = at_rest = None
    previous = (lifted, at_lift)
    for t, x in after:
        share = (x - at_lift) / distance if distance else 1.0
        if ninety is None and share >= 0.9:
            earlier = (previous[1] - at_lift) / distance if distance else 1.0
            part = (0.9 - earlier) / (share - earlier) if share > earlier else 1.0
            ninety = previous[0] + (t - previous[0]) * part - lifted
        previous = (t, x)
    for t, x in reversed(after):
        if abs(x - rest) > 0.5:
            break
        at_rest = t - lifted
    return {
        "last step": steps[-1] if steps else 0.0,
        "ours": abs(windowed(done, up[1])),
        "ours by told time": abs(windowed(told, up[2])),
        "ours over 25 ms": abs(windowed(done, up[1], 0.025)),
        "UIKit": abs(pan) if pan is not None else None,
        "given": abs(given) * 1000 if given is not None else None,
        "left at lift": abs(distance),
        "travelled": abs(at_lift),
        "changed": abs(rest) > 1,
        "90%": ninety * 1000 if ninety is not None else None,
        "rest": at_rest * 1000 if at_rest is not None else None,
    }


def probe(path):
    fingers, track, pan, given = [], [], None, None
    for line in path.read_text().splitlines():
        words = line.split()
        if words[0] == "finger":
            fingers.append((words[1], *map(float, words[2:5])))
        elif words[0] in ("offset", "settled"):
            track.append((float(words[1]), float(words[2]) - WIDTH))
        elif words[0] == "release":
            pan, given = (float(word.split("=")[1]) for word in words[2:4])
    return described(fingers, track, pan, given)


def app(folder):
    names = (folder / "swipes.txt").read_text().split()
    fingers = [line.split() for line in (folder / "app-scrolled-fingers.txt").read_text().splitlines()]
    fingers = [(f[0], *map(float, f[1:])) for f in fingers]
    track = []
    for line in (folder / "app-scrolled-recording.txt").read_text().splitlines():
        across = re.findall(r"across=-?[\d.]+\.\.(-?[\d.]+)", line.rpartition("|")[2])
        if len(across) > 1:
            raise SystemExit("more than one list that scrolls up and down was recorded, so which is the note list's?")
        track.append((float(line.split()[0]), max(0.0, float(across[0])) if across else 0.0))
    touches, touch = [], []
    for finger in fingers:
        touch.append(finger)
        if finger[0] in ("up", "cancel"):
            touches.append(touch)
            touch = []
    measured = [t for t in touches if t[0][4] == SWIPES_AT_Y]
    if len(measured) != len(names):
        raise SystemExit(f"{len(measured)} swipes were recorded, not {len(names)}")
    ends = [t[0][1] for t in touches] + [track[-1][0]]
    for name, touch in zip(names, measured):
        end = min(e for e in ends if e > touch[0][1])
        started = [x for t, x in track if t < touch[0][1]][-1]
        if started != 0.0:
            print(f"left out a {name}, which began with the notes sidebar showing", file=sys.stderr)
            continue
        yield name, described(touch, [(t, x) for t, x in track if touch[0][1] <= t < end])


def chosen(rows):
    print()
    print("| Swipe | travelled at lift | ours | UIKit | given | changed |")
    print("|---|---|---|---|---|---|")
    short = [(name, run) for name, runs in rows.items() if "pt-" in name for run in runs]
    for name, run in sorted(short, key=lambda one: one[1]["ours"] if one[1]["given"] is None else one[1]["given"]):
        cells = " | ".join(shown([run[key]]) for key in ["travelled", "ours", "UIKit", "given"])
        print(f"| {name} | {cells} | {'yes' if run['changed'] else 'no'} |")


def shown(values):
    present = [value for value in values if value is not None]
    if not present:
        return "-"
    return f"{statistics.median(present):.0f}" + (f" ({min(present):.0f}-{max(present):.0f})" if len(present) > 1 else "")


side, folder = sys.argv[1], Path(sys.argv[2])
rows = {}
if side == "probe":
    for path in sorted(folder.glob("*-[0-9]*.txt")):
        rows.setdefault(path.stem.rsplit("-", 1)[0], []).append(probe(path))
else:
    for run in sorted(folder.glob("s34-pane-settle-*")):
        for name, row in app(run):
            rows.setdefault(name, []).append(row)
keys = ["last step", "ours", "ours by told time", "ours over 25 ms", "UIKit", "given", "left at lift", "90%", "rest"]
print("| Swipe | " + " | ".join(keys) + " | changed |")
print("|---|" + "---|" * (len(keys) + 1))
for name, runs in rows.items():
    cells = [shown([run[key] for run in runs]) for key in keys]
    print(f"| {name} | " + " | ".join(cells) + f" | {sum(run['changed'] for run in runs)} of {len(runs)} |")
chosen(rows)
