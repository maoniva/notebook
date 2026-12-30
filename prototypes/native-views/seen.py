"""Prints a run's log, runs of moves shortened to their first and last."""
import re, sys
for path in sys.argv[1:]:
    print("=====", path.rsplit("/", 1)[-1]); held = None; kind = None; start = None
    for line in open(path):
        if not line.startswith("probe") or " has " in line or "missed" in line or "_UIFlex" in line: continue
        words = line.split(); at = float(words[1]); start = start or at; text = " ".join(words[2:])
        now = " ".join(words[2:4]) if re.search("offset|sheet top", line) else None
        if now and now == kind: held = (at, text); continue
        if held: print(f"{held[0]-start:9.1f}    .. {held[1][:110]}")
        held, kind = None, now
        print(f"{at-start:9.1f} {text[:150]}")
    if held: print(f"{held[0]-start:9.1f}    .. {held[1][:110]}")
