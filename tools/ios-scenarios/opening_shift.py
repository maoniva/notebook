"""Reads a film of the app opening: how far the picture stood from where it rests, up and down in points, in each frame
that shows it. iOS fades the app in over its launch screen, so a frame counts once a tenth of the picture is there. The
rows of the note list are 70 points apart, so a picture farther off than half of that reads as nearer, but never as at
rest unless it is a whole row off."""

import subprocess
import sys

HEIGHT, LEAST_SHARE_SHOWN, LEAST_ALIKE, FARTHEST = 874, 0.1, 0.5, 34
UNDER_THE_CLOCK, ABOVE_THE_HOME_INDICATOR = 130, 700


def heights(film):
    """Each frame as one grey for every point of its height, across what holds the rows' words."""
    pixels = subprocess.run(["ffmpeg", "-v", "fatal", "-i", film, "-fps_mode", "passthrough", "-vf",
                             f"scale=402:{HEIGHT}:flags=area,crop=200:{HEIGHT}:20:0,scale=1:{HEIGHT}:flags=area,format=gray",
                             "-f", "rawvideo", "-"], check=True, stdout=subprocess.PIPE).stdout
    return [pixels[start:start + HEIGHT] for start in range(0, len(pixels), HEIGHT)]


def inked(frame, first, last):
    part = frame[first:last]
    middle = sum(part) / len(part)
    return [grey - middle for grey in part]


def product(one, other):
    return sum(a * b for a, b in zip(one, other))


def shifts(film):
    frames = heights(film)
    first, last = UNDER_THE_CLOCK, ABOVE_THE_HOME_INDICATOR
    at_rest = inked(frames[-1], first, last)
    whole = product(at_rest, at_rest)
    found = []
    for frame in frames:
        alike, share, best = max(compared(inked(frame, first + by, last + by), at_rest, whole) + (by,)
                                 for by in range(-FARTHEST, FARTHEST + 1))
        if alike >= LEAST_ALIKE and share >= LEAST_SHARE_SHOWN:
            found.append(best)
    return found


def compared(part, at_rest, whole):
    """How alike the two are whatever their strength, from 0 to 1, and how much of the picture at rest is there."""
    own = product(part, part)
    both = product(part, at_rest)
    return (both / (own * whole) ** 0.5 if own > 0 else 0.0), both / whole


if __name__ == "__main__":
    print(*shifts(sys.argv[1]))
