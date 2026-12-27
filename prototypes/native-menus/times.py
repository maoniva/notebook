"""Prints, for each opening in a log of second.sh, the times from the finger to the menu and the refreshes missed.

`up` is from the finger's lifting (or from its going down, for a held row and for a log named `down`) to the end of the run loop's turn that committed
the menu, or for the kit's menu to the
second frame presented, since the first shows the button let go and the menu still clear; `missed` counts refreshes missed on the main thread in
the 700 ms after that finger event, and `closing` in the 700 ms after the tap that closes the menu.
"""
import re, sys
for path in sys.argv[1:]:
    events = []
    for line in open(path):
        if m := re.search(r"unix_ms=([0-9.]+)", line):
            touched = re.search(r"touched_unix_ms=([0-9.]+)", line)
            events.append((float((touched or m).group(1)), float(m.group(1)), line.strip()))
    kit = "kit" in path; rows = "rows" in path or "hold" in path; from_down = rows or "down" in path
    print(path)
    began = [e for e in events if ("app began" in e[2] or "native button down" in e[2])][1:]
    downs = [e for e in began if ("native button" in e[2] or re.search(r"at=(368,96|150,320)", e[2]))]
    for down in downs:
        t0 = down[0]
        start = t0
        if not from_down:
            ups = [e for e in events if "app ended" in e[2] and t0 < e[0] < t0 + 300]
            start = ups[0][0] if ups else t0
        if kit:
            frames = [e[1] for e in events if re.match(r"frame \d+ presented", e[2])]
            after = start + (450 if rows else 0)
            shown = [f for f in frames if f > after][1]
        else:
            shown = next((e[1] for e in events if "menu committed" in e[2] and e[1] > t0), None)
        missed = lambda a, b: sum(int(re.search(r"missed (\d+)", e[2]).group(1)) for e in events if "missed" in e[2] and a < e[1] < b)
        call = next((e[2].split("took_ms=")[1] for e in events if "took_ms" in e[2] and e[1] > t0), "-")
        first = start + (450 if rows else 0)
        closing = [e for e in events if "app began" in e[2] and e[0] > t0 + 1000] if kit else [e for e in events if "menu will end" in e[2] and e[1] > t0]
        end = closing[0][1] if closing else 0
        print(f"  shown {shown - start:7.1f} ms  missed {missed(first, first + 700)}  closing {missed(end - 5, end + 700)}  call {call}")
