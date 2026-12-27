"""For each opening in a film of fourth.sh, prints when the menu can first be seen and when it is within 5% of how it
ends up, in milliseconds after the finger lifts, which is 300 ms after the button first shows it is held.

It needs ffmpeg. The film's frames are shrunk to 201 x 437, so a point is half a pixel.
"""
import subprocess, sys
W, H = 201, 437


def apart(one, other):
    return sum(abs(a - b) for a, b in zip(one, other)) / len(one)


for path in sys.argv[1:]:
    times = [float(t) for t in subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "frame=pts_time", "-of", "csv=p=0", path], capture_output=True, text=True).stdout.replace(",", "").split()]
    raw = subprocess.run(["ffmpeg", "-v", "quiet", "-i", path, "-vsync", "0", "-vf", f"scale={W}:{H}", "-f", "rawvideo", "-pix_fmt", "gray", "-"], capture_output=True).stdout
    size = W * H
    film = [raw[k : k + size] for k in range(0, len(raw) - size + 1, size)]
    times = times[: len(film)]
    fill = [sum(sum(f[y * W + 176 : y * W + 178]) for y in range(40, 44)) / 8 for f in film]  # beside the glyph, in the held fill
    menu = [b"".join(f[y * W + 70 : y * W + 200] for y in range(60, 180)) for f in film]  # where every menu lies
    before = menu[0]
    held = [i for i in range(1, len(film)) if fill[i] < fill[0] - 8 <= fill[i - 1] and apart(menu[i], before) < 0.5]
    print(path, "held shown at", [round(times[i], 2) for i in held])
    for i in held:
        up = times[i] + 0.3
        during = [k for k in range(len(film)) if times[i] < times[k] < up + 1.2]
        whole = menu[during[-1]]
        change = apart(whole, before)
        first = next(k for k in during if apart(menu[k], before) > 0.03 * change)
        near = next(k for k in during if apart(menu[k], whole) < 0.05 * change)
        shown = [times[k] for k in during if first <= k <= near]
        steps = [1000 * (b - a) for a, b in zip(shown, shown[1:])]
        print(f"  first seen {1000 * (times[first] - up):6.0f}  whole {1000 * (times[near] - up):6.0f}  most between two film frames {max(steps, default=0):4.0f}")
