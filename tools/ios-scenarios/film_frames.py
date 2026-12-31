"""The frames of a film of the simulator's screen, at one pixel to a point, and where two of them differ."""
import subprocess

WIDTH, HEIGHT = 402, 874
STATUS_BAR_BOTTOM = 60
EVERY = 3
# Where the buttons that open menus lie on an iPhone 17 Pro, the date format's once the settings pane is at its end.
FILTER, SWITCHER = (346, 74, 390, 118), (74, 780, 328, 825)
ACTIONS, FORMAT = (366, 83, 394, 109), (219, 608, 382, 644)
SHEET_TOP = 540


def frames(path):
    """Each frame's time in seconds and its grey pixels, row after row."""
    times = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "frame=pts_time",
                            "-of", "csv=p=0", path], capture_output=True, check=True, text=True).stdout.split()
    greys = grey_frames(path)
    assert len(times) == len(greys), f"the film has {len(greys)} frames and {len(times)} times"
    return [(float(time.strip(",")), grey) for time, grey in zip(times, greys)]


def grey_frames(path, narrowed="", width=WIDTH):
    """Each frame's grey pixels, row after row, once `narrowed`, filters of ffmpeg's, left it `width` wide."""
    film = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-fps_mode", "passthrough", "-vf",
                           f"scale={WIDTH}:{HEIGHT}:flags=area,{narrowed}format=gray", "-f", "rawvideo", "-"],
                          capture_output=True, check=True).stdout
    size = width * HEIGHT
    assert len(film) % size == 0, f"the filters leave no frames of {width} by {HEIGHT}"
    return [film[start:start + size] for start in range(0, len(film), size)]


def changed_places(frame, before, by, moves_up_to=1):
    """The places, one in every 3 points each way below the status bar, whose grey differs by more than `by` from all
    that lay within `moves_up_to` points of them before. Under a finger iOS makes a whole sheet of glass a little larger,
    which moves its content by up to 3 points at its sides."""
    around = [(across, down) for across in range(-moves_up_to, moves_up_to + 1) for down in range(-moves_up_to, moves_up_to + 1)]
    places = []
    for y in range(STATUS_BAR_BOTTOM, HEIGHT - moves_up_to, EVERY):
        row = y * WIDTH
        if frame[row:row + WIDTH] == before[row:row + WIDTH]:
            continue
        for x in range(moves_up_to, WIDTH - moves_up_to, EVERY):
            grey = frame[row + x]
            if abs(grey - before[row + x]) > by and all(
                    abs(grey - before[row + x + across + down * WIDTH]) > by for across, down in around):
                places.append((x, y))
    return places
