"""What the scenarios of the settings wrote of each launch: the labels, the pictures and the settings saved."""
import json
import os
import subprocess

from film_frames import HEIGHT, WIDTH


class SettingsResults:
    """The results in the folder `out`, where each launch has a folder named after its moment."""

    def __init__(self, out):
        self.out = out

    def labelled(self, moment, name):
        """Every label read as `name`, with its kind and its frame."""
        with open(os.path.join(self.out, moment, f"app-every-label-{name}.txt")) as file:
            return json.load(file)

    def grey(self, moment, name):
        """The grey pixels of the picture `name`, row after row, at one pixel to a point."""
        return subprocess.run(["ffmpeg", "-v", "error", "-i", os.path.join(self.out, moment, f"app-{name}.png"), "-vf",
                               f"scale={WIDTH}:{HEIGHT}:flags=area,format=gray", "-f", "rawvideo", "-"],
                              capture_output=True, check=True).stdout

    def settings(self, moment):
        """The value of each setting the launch left saved."""
        with open(os.path.join(self.out, moment, "settings.txt")) as file:
            return dict(line.split("|") for line in file.read().splitlines())


def differing(one, other, area, by=24, down=0):
    """How many of the points of `area` differ by more than `by` of 255 between two pictures, the other's area
    `down` points further down."""
    left, top, right, bottom = area
    return sum(abs(one[y * WIDTH + x] - other[(y + down) * WIDTH + x]) > by for y in range(top, bottom) for x in range(left, right))
