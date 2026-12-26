#!/usr/bin/env python3
"""Counts the rows of dots under misspelled words in a screenshot of an iPhone's simulator, in the light appearance.

Usage: python3 -I underlined-words.py <screenshot.png>

It prints one line: how many rows there are, and how many of them are not even, which a second underline over the
app's would make them. A dot is 8 device pixels across with 4 between, at 3 device pixels a point, in 255, 56, 60, or
about 202, 61, 80 under a selected word, whose highlight tints it.
"""
import struct
import subprocess
import sys
import tempfile

DOT_AND_GAP = 12
SLACK = 2


def rows_of_pixels(screenshot):
    with tempfile.NamedTemporaryFile(suffix=".bmp") as copy:
        subprocess.run(["sips", "-s", "format", "bmp", screenshot, "--out", copy.name], check=True, capture_output=True)
        data = open(copy.name, "rb").read()
    start, = struct.unpack_from("<I", data, 10)
    width, height = struct.unpack_from("<ii", data, 18)
    bits, = struct.unpack_from("<H", data, 28)
    step = bits // 8
    stride = (width * bits + 31) // 32 * 4
    for line in range(abs(height)):
        place = line if height < 0 else height - 1 - line
        row = data[start + place * stride:start + place * stride + width * step]
        yield row[2::step], row[1::step], row[0::step]


def is_dot(red, green, blue):
    return red > 190 and green < 100 and blue < 115


def dots_across(row):
    dots, last = [], None
    for x, colours in enumerate(zip(*row)):
        if is_dot(*colours):
            if last != x - 1:
                dots.append([x, x])
            dots[-1][1] = last = x
    return dots


def stretches(dots):
    found = []
    for left, right in dots:
        if found and left - found[-1][-1][1] <= DOT_AND_GAP:
            found[-1].append((left, right))
        else:
            found.append([(left, right)])
    return [stretch for stretch in found if len(stretch) >= 3]


def is_even(stretch):
    middles = [(left + right) / 2 for left, right in stretch]
    return all(abs(after - before - DOT_AND_GAP) <= SLACK for before, after in zip(middles, middles[1:]))


underlines = []
for y, row in enumerate(rows_of_pixels(sys.argv[1])):
    for stretch in stretches(dots_across(row)):
        left, right = stretch[0][0], stretch[-1][1]
        for underline in underlines:
            if y - underline["bottom"] <= 1 and left <= underline["right"] and underline["left"] <= right:
                underline["bottom"] = y
                underline["left"] = min(left, underline["left"])
                underline["right"] = max(right, underline["right"])
                underline["even"] &= is_even(stretch)
                break
        else:
            underlines.append({"left": left, "right": right, "top": y, "bottom": y, "even": is_even(stretch)})
uneven = [each for each in underlines if not each["even"] or each["bottom"] - each["top"] > DOT_AND_GAP]
print(f"{len(underlines)} underlined, {len(uneven)} uneven")
