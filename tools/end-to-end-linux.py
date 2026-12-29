#!/usr/bin/env python3
# Goes through what a person does in the real program on Linux, under a virtual X screen of its own with IBus
# answering through XIM, and checks each step against literal values: the rows of the library file, what the
# program tells the input method and what xclip reads, and the frame on the screen against a stored image in
# tools/end-to-end-frames/. tools/end-to-end-linux.sh builds the program, copies the small generated library and runs
# this on a session bus of its own; run it through `livetree task end-to-end`.
#
# Places to press are found from what the program reports where it can: the caret's place, which the program tells
# the input method and writes to its frame log, and the toolbar and the list marker, found on the screen near it.
# Every step whose frame is compared also checks a literal value, so a step holds while its stored image is made anew:
# the caret's place and the note list's rows from the frame log, the lifted item's place, the window's place.
#
# A frame is compared once the program has settled: once the screen has stayed the same for a second, it is taken
# again until it matches the stored image, or fails after a while. The caret blinks, so the caret's place is left out of the comparison. The screen matches by the
# counted pixel rule for a frame the graphics card drew, whose two numbers the program graphics-card-pixel-rule of
# the crate stored-images prints: at most a number of pixels may differ by more than a channel difference. A stored
# image is drawn on the processor, never taken from the screen: the program writes each frame it presents, drawn
# again on the processor, to a file (NOTEBOOK_PROCESSOR_FRAME), and with --record, once the screen has stayed the same
# for a second, that frame is written as the stored image, after the screen is checked to match it.
#
# Usage: dbus-run-session -- python3 -I tools/end-to-end-linux.py <output-folder> [--record]
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import time

from PIL import Image, ImageChops, ImageDraw, ImageGrab

REPOSITORY_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPOSITORY_ROOT, "tools"))
from protected_data_folders import refuse_protected_data_folder
# 22 November 2026 at 12:00:00 UTC, in milliseconds: the program's clock stands still at it in every launch, so that the
# time of a note made in the run, which its note list row shows to the minute, reads 12:00 PM however long the run takes.
# The program is started with TZ=UTC, so that it reads so whatever the machine's time zone.
LAUNCH_TIME = "1795348800000"
PROGRAM = os.path.join(REPOSITORY_ROOT, "target", "release", "notebook-desktop")
STORED_FRAMES = os.path.join(REPOSITORY_ROOT, "tools", "end-to-end-frames")
PIXEL_RULE_PROGRAM = os.path.join(REPOSITORY_ROOT, "target", "release", "graphics-card-pixel-rule")
CLOSE_WINDOW = os.path.join(REPOSITORY_ROOT, "tools", "close-x11-window.py")
SCREEN_SIZE = (1200, 900)
WINDOW_TITLE = "Notebook"
TASK_RUN = os.path.join(REPOSITORY_ROOT, "tools", "task-run-linux.sh")
PLAIN_KEYBOARD_ENGINE = "xkb:us::eng"
PINYIN_ENGINE = "libpinyin"
KINDS = ["body", "large heading", "small heading", "bullet", "numbered", "checkbox", "dash"]
FORMATS = [(1, "bold"), (2, "italic"), (4, "underline"), (8, "strikethrough"), (16, "highlight")]
SETTLE_TIMEOUT = 6.0
SCREEN_STILL_FOR = 1.0
POLL_INTERVAL = 0.1
PAPER_SAMPLE = 5
DARK_DISTANCE = 100
GLYPH_INSIDE = 2
INPUT_METHOD_LINE = re.compile(
    r'^input method (enabled|updated): surrounding text (".*"), cursor (\d+), anchor (\d+), '
    r"caret area (-?[\d.]+) (-?[\d.]+), ([\d.]+) by ([\d.]+)$"
)


CONTROL_LINE = re.compile(r'^control (\w+) (".*") at (-?[\d.]+) (-?[\d.]+) ([\d.]+) by ([\d.]+)$')
VIEWPORT_OFFSET_LINE = re.compile(r"^viewport offset: pixels=(\d+)$")
LIFTED_ITEM_LINE = re.compile(r"^(?:lifted item drawn at (-?[\d.]+) (-?[\d.]+)|no lifted item)$")


class CheckFailed(Exception):
    pass


class Caret:
    def __init__(self, match):
        self.surrounding_text = eval_string(match.group(2))
        self.cursor = int(match.group(3))
        self.anchor = int(match.group(4))
        self.x, self.y, self.width, self.height = (float(match.group(n)) for n in range(5, 9))

    def middle(self):
        return (self.x + self.width / 2, self.y + self.height / 2)


def eval_string(quoted):
    return quoted[1:-1].encode("latin-1", "backslashreplace").decode("unicode_escape")


class Session:
    def __init__(self, output_folder, record):
        self.output_folder = output_folder
        self.record = record
        self.pixel_rule = read_pixel_rule()
        self.processor_frame = os.path.join(output_folder, "processor-frame.png")
        self.library = os.path.join(output_folder, "library.sqlite")
        self.launches = 0
        self.app = None
        self.frame_log = None
        self.started = []
        self.failures = []
        self.display = self.start_screen()
        os.environ["DISPLAY"] = self.display
        os.environ.pop("WAYLAND_DISPLAY", None)
        os.environ.pop("TZDIR", None)
        os.environ["XMODIFIERS"] = "@im=ibus"
        os.environ["XDG_SESSION_TYPE"] = "x11"
        self.start_input_method()

    def start_screen(self):
        read_end, write_end = os.pipe()
        xvfb_log = open(os.path.join(self.output_folder, "xvfb.log"), "w")
        size = "%dx%dx24" % SCREEN_SIZE
        screen = subprocess.Popen(
            ["Xvfb", "-displayfd", str(write_end), "-screen", "0", size, "-nolisten", "tcp"],
            pass_fds=[write_end],
            stderr=xvfb_log,
        )
        os.close(write_end)
        self.started.append(screen)
        self.display_number_pipe = read_end
        number = b""
        while not number.endswith(b"\n"):
            read = os.read(read_end, 16)
            if not read:
                break
            number += read
        number = number.decode().strip()
        if not number:
            raise CheckFailed("Xvfb did not start")
        return ":" + number

    def start_input_method(self):
        ibus_log = open(os.path.join(self.output_folder, "ibus-daemon.log"), "w")
        self.started.append(
            subprocess.Popen(
                ["ibus-daemon", "--xim", "--panel", "disable", "--replace"], stdout=ibus_log, stderr=ibus_log
            )
        )
        wait_until(lambda: run_quietly(["ibus", "address"]), 30, "IBus did not start")
        time.sleep(1)
        self.use_engine(PLAIN_KEYBOARD_ENGINE)

    def use_engine(self, engine):
        def taken():
            run_quietly(["ibus", "engine", engine])
            current = subprocess.run(["ibus", "engine"], capture_output=True, text=True).stdout.strip()
            return current == engine

        wait_until(taken, 30, "IBus did not take the engine " + engine)

    def stop(self):
        if self.app is not None and self.app.poll() is None:
            self.app.kill()
            self.app.wait()
        for process in reversed(self.started):
            process.kill()
            process.wait()

    def launch(self, library=None):
        self.launches += 1
        self.frame_log = os.path.join(self.output_folder, "frames-launch-%d.log" % self.launches)
        environment = dict(
            os.environ,
            TZ="UTC",
            NOTEBOOK_FRAME_LOG="1",
            NOTEBOOK_CONTROL_LOG="1",
            NOTEBOOK_LAUNCH_TIME=LAUNCH_TIME,
            NOTEBOOK_PROCESSOR_FRAME=self.processor_frame,
        )
        with open(self.frame_log, "w") as log, open(
            os.path.join(self.output_folder, "program-output-launch-%d.log" % self.launches), "w"
        ) as output:
            self.app = subprocess.Popen(
                [PROGRAM, library or self.library], stderr=log, stdout=output, env=environment
            )
        wait_until(lambda: "presented" in self.frame_log_text(), 10, "the program presented no frame")
        self.window = self.task_run("find_window", WINDOW_TITLE)
        self.task_run("focus_window", self.window)
        time.sleep(0.3)

    def task_run(self, function, argument):
        # Runs a function of tools/task-run-linux.sh on this display, which holds how long to look for a window and
        # wait for its focus, and gives what it prints.
        result = subprocess.run(
            [
                "sh",
                "-c",
                'repository_root=$3; . "$0"; %s "$1" "$2"' % function,
                TASK_RUN,
                self.display,
                argument,
                REPOSITORY_ROOT,
            ],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            raise CheckFailed(result.stderr.strip())
        return result.stdout.strip()

    def close(self):
        subprocess.run([sys.executable, "-I", CLOSE_WINDOW, self.window], check=True)
        try:
            self.app.wait(timeout=5)
        except subprocess.TimeoutExpired:
            raise CheckFailed("the program did not end within 5 s of being asked to close")
        if self.app.returncode != 0:
            raise CheckFailed("the program ended with %d" % self.app.returncode)

    def frame_log_text(self):
        with open(self.frame_log, encoding="utf-8", errors="replace") as log:
            return log.read()

    def caret(self):
        last = None
        for line in self.frame_log_text().splitlines():
            match = INPUT_METHOD_LINE.match(line)
            if match:
                last = match
        if last is None:
            raise CheckFailed("the program told the input method nothing")
        return Caret(last)

    def caret_once_at(self, text_offset):
        # The caret, once the program has told the input method that it stands at `text_offset` of the text around it. A
        # busy machine may take longer over the keys sent before than `keys` waits, and the last caret told is then
        # one they passed on the way.
        caret = wait_for_value(self.caret, lambda told: (told.anchor, told.cursor) == (text_offset, text_offset), 3.0)
        if (caret.anchor, caret.cursor) != (text_offset, text_offset):
            raise CheckFailed("the caret came to %d, not to %d" % (caret.cursor, text_offset))
        return caret

    def controls(self):
        last = []
        for line in self.frame_log_text().splitlines():
            if line == "controls:":
                last = []
                continue
            match = CONTROL_LINE.match(line)
            if match:
                last.append(match)
        return last

    def control_place(self, role, label, timeout=3.0):
        # The middle of the first control shown with that role and label, as the program last described its controls.
        def shown():
            for match in self.controls():
                width, height = float(match.group(5)), float(match.group(6))
                if match.group(1) == role and eval_string(match.group(2)) == label and width > 0 and height > 0:
                    return (float(match.group(3)) + width / 2, float(match.group(4)) + height / 2)
            return None

        place = wait_for_value(shown, lambda found: found is not None, timeout)
        if place is None:
            raise CheckFailed("no %s %r was shown" % (role, label))
        return place

    def control_rect(self, role, label):
        # The place of the first control with that role and label, as the program last described its controls.
        for match in self.controls():
            if match.group(1) == role and eval_string(match.group(2)) == label:
                return tuple(float(match.group(n)) for n in range(3, 7))
        return None

    def note_list_rows(self):
        return [eval_string(match.group(2)) for match in self.controls() if match.group(1) == "ListRow"]

    def viewport_offset(self):
        # The viewport offset of the last frame drawn at a new one, from the frame log.
        last = None
        for line in self.frame_log_text().splitlines():
            match = VIEWPORT_OFFSET_LINE.match(line)
            if match:
                last = int(match.group(1))
        return last

    def lifted_item(self):
        # Where the lifted item was last drawn, or None when no item is lifted, from the frame log.
        last = None
        for line in self.frame_log_text().splitlines():
            match = LIFTED_ITEM_LINE.match(line)
            if match:
                last = (float(match.group(1)), float(match.group(2))) if match.group(1) else None
        return last

    def caret_place(self):
        # The selection's ends and the caret's top left corner, as the program last told the input method.
        caret = self.caret()
        return (caret.anchor, caret.cursor, caret.x, caret.y)

    def window_place(self):
        result = subprocess.run(
            ["xdotool", "getwindowgeometry", "--shell", self.window], capture_output=True, text=True, timeout=5
        )
        fields = dict(line.split("=", 1) for line in result.stdout.split())
        return tuple(int(fields.get(name, -1)) for name in ("X", "Y", "WIDTH", "HEIGHT"))

    def press_control(self, role, label):
        self.click(self.control_place(role, label))

    def xdotool(self, *arguments):
        subprocess.run(["xdotool", *arguments], check=True)

    def keys(self, *names):
        self.xdotool("key", "--delay", "60", *names)
        time.sleep(0.2)

    def type(self, text):
        self.xdotool("type", "--delay", "60", text)
        time.sleep(0.2)

    def click(self, point, count=1):
        x, y = point
        self.xdotool("mousemove", str(round(x)), str(round(y)), "click", "--repeat", str(count), "--delay", "80", "1")
        time.sleep(0.2)

    def press(self, point):
        self.xdotool("mousemove", str(round(point[0])), str(round(point[1])), "mousedown", "1")
        time.sleep(0.1)

    def move_pointer(self, point):
        self.xdotool("mousemove", str(round(point[0])), str(round(point[1])))
        time.sleep(0.1)

    def release(self):
        self.xdotool("mouseup", "1")
        time.sleep(0.2)

    def screen(self):
        return ImageGrab.grab(xdisplay=self.display)

    def clipboard(self, *arguments):
        result = subprocess.run(
            ["xclip", "-selection", "clipboard", "-o", *arguments], capture_output=True, text=True, timeout=5
        )
        return result.stdout

    def put_on_clipboard(self, text):
        subprocess.run(["xclip", "-selection", "clipboard", "-i"], input=text, text=True, check=True)
        time.sleep(0.2)

    def expect(self, what, expected, actual_now, timeout=3.0):
        actual = wait_for_value(actual_now, lambda found: found == expected, timeout)
        if actual != expected:
            self.failures.append(what)
            print("FAILED: %s\n  expected: %r\n  actual:   %r" % (what, expected, actual), file=sys.stderr)
        else:
            print("ok: %s" % what)

    def expect_frame(self, name):
        caret = self.caret()
        mask = caret_mask(caret)
        path = os.path.join(self.output_folder, name + ".png")
        stored_path = os.path.join(STORED_FRAMES, name + ".png")
        if self.record:
            image = self.still_screen(mask)
            image.save(path)
            if not os.path.exists(self.processor_frame):
                self.failures.append("frame " + name)
                print(
                    "FAILED: frame %s was not written on the processor, %s; the program's output says why"
                    % (name, self.processor_frame),
                    file=sys.stderr,
                )
                return
            drawn_on_processor = Image.open(self.processor_frame).convert("RGB")
            if not same_outside(image, drawn_on_processor, mask, self.pixel_rule):
                self.failures.append("frame " + name)
                print(
                    "FAILED: frame %s on the screen, %s, is unlike the same frame drawn on the processor, %s, so it "
                    "is not stored" % (name, path, self.processor_frame),
                    file=sys.stderr,
                )
                return
            drawn_on_processor.save(stored_path)
            differing = pixels_differing(image, drawn_on_processor, mask, self.pixel_rule[0])
            print("recorded: frame %s, drawn on the processor; %d pixels of the screen differ" % (name, differing))
            return
        if not os.path.exists(stored_path):
            self.still_screen(mask).save(path)
            self.failures.append("frame " + name)
            print("FAILED: frame %s has no stored image; the screen is %s" % (name, path), file=sys.stderr)
            return
        stored = Image.open(stored_path).convert("RGB")
        image = self.still_screen(mask)
        deadline = time.monotonic() + SETTLE_TIMEOUT
        while True:
            if same_outside(image, stored, mask, self.pixel_rule):
                image.save(path)
                differing = pixels_differing(image, stored, mask, self.pixel_rule[0])
                print("ok: frame %s; %d pixels differ" % (name, differing))
                return
            if time.monotonic() > deadline:
                image.save(path)
                difference_image(image, stored, mask).save(os.path.join(self.output_folder, name + "-difference.png"))
                self.failures.append("frame " + name)
                print(
                    "FAILED: frame %s differs from %s; the screen is %s and the differences %s"
                    % (name, stored_path, path, name + "-difference.png"),
                    file=sys.stderr,
                )
                return
            time.sleep(POLL_INTERVAL)
            image = self.screen()

    def still_screen(self, mask):
        last = self.screen()
        still_since = time.monotonic()
        deadline = still_since + SETTLE_TIMEOUT
        while time.monotonic() - still_since < SCREEN_STILL_FOR:
            if time.monotonic() > deadline:
                raise CheckFailed("the screen did not settle")
            time.sleep(POLL_INTERVAL)
            image = self.screen()
            if not same_outside(image, last, mask):
                last = image
                still_since = time.monotonic()
        return last

    def blocks_of_newest_notes(self, count):
        return read_newest_notes(self.library, count)

    def saved_text_size(self):
        return read_saved_text_size(self.library)

    def saved_line_height(self):
        rows = read_rows(self.library, "SELECT value FROM synced_settings WHERE setting = 'line_height'")
        return rows[0][0] if len(rows) == 1 else rows or None


def read_pixel_rule():
    try:
        printed = subprocess.run([PIXEL_RULE_PROGRAM], capture_output=True, text=True, check=True).stdout
        channel_difference, pixels = (int(number) for number in printed.split())
        return (channel_difference, pixels)
    except (OSError, subprocess.CalledProcessError, ValueError) as error:
        raise CheckFailed("%s gave no pixel rule: %s" % (PIXEL_RULE_PROGRAM, error))


def caret_mask(caret):
    return (int(caret.x) - 2, int(caret.y) - 2, int(caret.x + caret.width) + 3, int(caret.y + caret.height) + 3)


def masked(image, mask):
    image = image.copy()
    ImageDraw.Draw(image).rectangle(mask, fill=(255, 0, 255))
    return image


def same_outside(image, other, mask, pixel_rule=(0, 0)):
    channel_difference, pixels = pixel_rule
    return image.size == other.size and pixels_differing(image, other, mask, channel_difference) <= pixels


def pixels_differing(image, other, mask, channel_difference):
    difference = ImageChops.difference(masked(image, mask), masked(other, mask))
    over = difference.point(lambda value: 255 if value > channel_difference else 0).split()
    any_channel_over = ImageChops.lighter(ImageChops.lighter(over[0], over[1]), over[2])
    return any_channel_over.histogram()[255]


def difference_image(image, stored, mask):
    return ImageChops.difference(masked(image, mask), masked(stored.resize(image.size), mask))


def run_quietly(arguments):
    return subprocess.run(arguments, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0


def wait_until(condition, seconds, failure):
    deadline = time.monotonic() + seconds
    while not condition():
        if time.monotonic() > deadline:
            raise CheckFailed(failure)
        time.sleep(0.2)


def wait_for_value(actual_now, is_awaited, seconds):
    # Waits until the value read is the one awaited, and gives the last one read.
    deadline = time.monotonic() + seconds
    while True:
        actual = actual_now()
        if is_awaited(actual) or time.monotonic() > deadline:
            return actual
        time.sleep(POLL_INTERVAL)


def spans_named(spans):
    named = []
    for start in range(0, len(spans), 9):
        record = spans[start : start + 9]
        formats = [name for bit, name in FORMATS if record[8] & bit]
        named.append(
            (int.from_bytes(record[0:4], "little"), int.from_bytes(record[4:8], "little"), " and ".join(formats))
        )
    return named


def read_newest_notes(library, count):
    connection = sqlite3.connect("file:%s?mode=ro" % library, uri=True)
    try:
        notes = connection.execute(
            "SELECT note_row FROM notes JOIN notebooks USING (notebook_row) WHERE name = ? AND deleted IS NULL "
            "ORDER BY notes.created DESC, notes.id DESC LIMIT ?",
            (FIRST_NOTEBOOK, count),
        ).fetchall()
        result = []
        for (note_row,) in reversed(notes):
            blocks = connection.execute(
                "SELECT kind, indent, checkbox_checked, text, spans FROM blocks WHERE note_row = ? ORDER BY order_key",
                (note_row,),
            ).fetchall()
            result.append(
                [
                    (KINDS[kind], indent, "checked" if checked else "", text, spans_named(spans))
                    for kind, indent, checked, text, spans in blocks
                ]
            )
        return result
    except sqlite3.Error as error:
        return "the library file could not be read: %s" % error
    finally:
        connection.close()


def read_rows(library, query, parameters=()):
    connection = sqlite3.connect("file:%s?mode=ro" % library, uri=True)
    try:
        return connection.execute(query, parameters).fetchall()
    except sqlite3.Error as error:
        return "the library file could not be read: %s" % error
    finally:
        connection.close()


def read_notebooks(library):
    return read_rows(
        library,
        "SELECT name, count(notes.note_row) FROM notebooks LEFT JOIN notes "
        "ON notes.notebook_row = notebooks.notebook_row AND notes.deleted IS NULL GROUP BY name ORDER BY name",
    )


def read_deleted_notes(library):
    return read_rows(
        library,
        "SELECT preview FROM notes JOIN notebooks USING (notebook_row) WHERE name = ? AND deleted IS NOT NULL "
        "ORDER BY deleted",
        (FIRST_NOTEBOOK,),
    )


def read_note_by_preview(library, preview):
    return read_rows(
        library, "SELECT written, deleted IS NOT NULL FROM notes WHERE preview = ?", (preview,)
    )


def read_saved_choices(library):
    return read_rows(
        library,
        "SELECT note_order, name FROM saved_choices LEFT JOIN notebooks ON notebook_row = current_notebook_row",
    )


def read_saved_text_size(library):
    connection = sqlite3.connect("file:%s?mode=ro" % library, uri=True)
    try:
        row = connection.execute(
            "SELECT value FROM device_settings WHERE notebook_row IS NULL AND setting = 'text_size'"
        ).fetchone()
        return row[0] if row else None
    except sqlite3.Error as error:
        return "the library file could not be read: %s" % error
    finally:
        connection.close()


def list_marker_place(image, caret):
    # A list item's marker is the dark mark nearest to the left of its text, on the caret's line.
    paper = image.getpixel((PAPER_SAMPLE, PAPER_SAMPLE))
    middle = int(caret.y + caret.height / 2)
    for x in range(int(caret.x) - 2, 0, -1):
        if colour_distance(image.getpixel((x, middle)), paper) > DARK_DISTANCE:
            return (x - GLYPH_INSIDE, middle)
    raise CheckFailed("no list marker was found left of the caret")


def colour_distance(one, other):
    return max(abs(a - b) for a, b in zip(one, other))


FIRST_LINE = "Lunch with Sam on March 14 at noon."
FIRST_NOTEBOOK = "Small generated notebook"
# A saved library file of version 5, the version main had before Phase 2.
MAIN_VERSION_LIBRARY = os.path.join(
    REPOSITORY_ROOT, "crates", "notebook-store-sqlite", "tests", "library-files", "version-5.sqlite"
)
# The program upgrades a library file to the version its source names. It is read from that source and not copied
# here, because a copy went stale when the version moved on.
LIBRARY_FILE_SOURCE = os.path.join(REPOSITORY_ROOT, "crates", "notebook-store", "src", "library_file.rs")


def read_library_file_version():
    with open(LIBRARY_FILE_SOURCE, encoding="utf-8") as source:
        found = re.search(r"^pub const LIBRARY_FILE_VERSION: i64 = (\d+);$", source.read(), re.MULTILINE)
    if found is None:
        sys.exit(f"no `pub const LIBRARY_FILE_VERSION: i64 = <n>;` line in {LIBRARY_FILE_SOURCE}")
    return int(found.group(1))


LIBRARY_FILE_VERSION = read_library_file_version()
FIRST_NOTE = "Morning — made under read new cold rendezvous started before"
DELETED_NOTE = "Forgot vu vu made garden notebook green through bright vu af"
NEW_NOTEBOOK = "Travel"
SEARCHED_WORD = "Eggs"
# 1 November 2026, in days since the Unix epoch, as the library file keeps a written day.
WRITTEN_DAY = 20758
WRITTEN_DAY_LABEL = "1 November 2026"
EDITED_ORDER = 2
# In ten-thousandths of the text size, as the library file keeps it: four fifths of the way along the slider.
CHOSEN_LINE_HEIGHT = 22000
LIST_LINES = ["Bread", "Milk", "Eggs"]
PASTED_TEXT = "Groceries\n* Bread\n\t* Whole wheat\n[x] Milk"
APP_CLIPBOARD_FORMAT = "com.maoniva.notebook.fragment"
PINYIN_KEYS = ["n", "i", "h", "a", "o"]
WHEEL_CLICKS = 5
POINTER_NUDGE = 4
FIRST_NOTEBOOK_ROWS = [
    "Morning — made under read new cold rendezvous started before",
    "Forgot vu vu made garden notebook green through bright vu af",
    "Late without cold started new finished morning made déjà win",
    "Small while train started started kept fiancée new started w",
]


class Places:
    pass


def opened(session, places):
    session.launch()
    session.expect("the note list lists the notebook's four notes", FIRST_NOTEBOOK_ROWS, session.note_list_rows)
    session.expect(
        "the notebook view opens at the end of its last note, with the caret there",
        (1872, 1872, 430.0, 674.0),
        session.caret_place,
    )
    session.expect("the notebook view opens at the viewport offset 3306", 3306, session.viewport_offset)
    session.expect_frame("opened")


def scrolled(session, places):
    session.move_pointer((SCREEN_SIZE[0] / 2, SCREEN_SIZE[1] / 2))
    session.xdotool("click", "--repeat", str(WHEEL_CLICKS), "--delay", "50", "4")
    session.expect(
        "the wheel moves the notebook view 300 pixels down the screen, and the caret with it",
        (1872, 1872, 430.0, 974.0),
        session.caret_place,
    )
    session.expect("the wheel brings the viewport offset 300 pixels up, to 3006", 3006, session.viewport_offset)
    session.expect_frame("scrolled")


def typed(session, places):
    session.keys("ctrl+n")
    session.type(FIRST_LINE)
    for line in LIST_LINES:
        session.keys("Return")
        session.type(line)
    session.expect(
        "the typed blocks are saved",
        [
            [
                ("body", 0, "", "Lunch with Sam on March 14 at noon.", []),
                ("body", 0, "", "Bread", []),
                ("body", 0, "", "Milk", []),
                ("body", 0, "", "Eggs", []),
            ]
        ],
        lambda: session.blocks_of_newest_notes(1),
    )
    # A short note's margins follow its size, so the lines moved as they were typed: their places are read now.
    session.keys("Up", "Up", "Up", "Home")
    places.line_start = session.caret_once_at(0)
    session.keys("End")
    places.first_line_end = session.caret_once_at(35)
    places.list_lines = []
    for line_end in (41, 46, 51):
        session.keys("Down", "End")
        places.list_lines.append(session.caret_once_at(line_end))
    session.expect_frame("typed")


def clicked(session, places):
    start, end = places.line_start, places.first_line_end
    places.word = (start.x + (end.x - start.x) * 0.6, start.y + start.height / 2)
    session.click(places.word)
    session.expect("the click puts the caret in the first block", (20, 20), lambda: caret_ends(session))
    session.expect_frame("clicked")


def selected(session, places):
    time.sleep(1.1)
    session.click(places.word, count=2)
    session.expect("the double click selects the word", (18, 23), lambda: caret_ends(session))
    session.expect_frame("selected")


def formatted(session, places):
    session.press_control("Button", "Bold")
    session.expect(
        "the toolbar's bold control makes the word bold",
        [
            [
                ("body", 0, "", "Lunch with Sam on March 14 at noon.", [(18, 23, "bold")]),
                ("body", 0, "", "Bread", []),
                ("body", 0, "", "Milk", []),
                ("body", 0, "", "Eggs", []),
            ]
        ],
        lambda: session.blocks_of_newest_notes(1),
    )
    session.expect_frame("formatted")


def listed(session, places):
    bread = places.list_lines[0]
    session.click((places.line_start.x + 1, bread.y + bread.height / 2))
    session.keys("shift+Down", "shift+Down", "ctrl+shift+8")
    session.expect(
        "the three blocks become bullets",
        [
            [
                ("body", 0, "", "Lunch with Sam on March 14 at noon.", [(18, 23, "bold")]),
                ("bullet", 0, "", "Bread", []),
                ("bullet", 0, "", "Milk", []),
                ("bullet", 0, "", "Eggs", []),
            ]
        ],
        lambda: session.blocks_of_newest_notes(1),
    )
    session.expect_frame("listed")


def list_item_dragged(session, places):
    bread, milk = places.list_lines[0], places.list_lines[1]
    session.click((bread.x, bread.y + bread.height / 2))
    session.keys("Home")
    caret = session.caret_once_at(36)
    marker = list_marker_place(session.screen(), caret)
    line_pitch = milk.y - bread.y
    session.press(marker)
    session.move_pointer((marker[0], marker[1] + line_pitch))
    session.move_pointer((marker[0], marker[1] + line_pitch * 2.5))
    session.expect("the lifted item is drawn under the pointer", (328.0, 449.0), session.lifted_item)
    session.expect_frame("list-item-lifted")
    session.release()
    session.expect("the dropped item is no longer lifted", None, session.lifted_item)
    session.expect(
        "the dragged item lands at the end of its list",
        [
            [
                ("body", 0, "", "Lunch with Sam on March 14 at noon.", [(18, 23, "bold")]),
                ("bullet", 0, "", "Milk", []),
                ("bullet", 0, "", "Eggs", []),
                ("bullet", 0, "", "Bread", []),
            ]
        ],
        lambda: session.blocks_of_newest_notes(1),
    )
    session.expect_frame("list-item-dropped")


def copied_out(session, places):
    session.keys("ctrl+a", "ctrl+c")
    session.expect(
        "xclip reads the note as plain text",
        "Lunch with Sam on March 14 at noon.\n• Milk\n• Eggs\n• Bread",
        session.clipboard,
    )
    session.expect(
        "the app's own format is offered beside it",
        True,
        lambda: APP_CLIPBOARD_FORMAT in session.clipboard("-t", "TARGETS").split(),
    )


def pasted_in(session, places):
    session.put_on_clipboard(PASTED_TEXT)
    session.keys("ctrl+n", "ctrl+v")
    session.expect(
        "xclip's plain text pastes into a new note as blocks",
        [
            [
                ("body", 0, "", "Groceries", []),
                ("bullet", 0, "", "Bread", []),
                ("bullet", 1, "", "Whole wheat", []),
                ("checkbox", 0, "checked", "Milk", []),
            ]
        ],
        lambda: session.blocks_of_newest_notes(1),
    )
    session.expect_frame("pasted")


def composed(session, places):
    session.keys("Return")
    session.use_engine(PINYIN_ENGINE)
    for key in PINYIN_KEYS:
        session.keys(key)
    session.keys("space")
    session.use_engine(PLAIN_KEYBOARD_ENGINE)
    session.expect(
        "IBus's pinyin engine commits 你好 into a new checkbox list item",
        [
            [
                ("body", 0, "", "Groceries", []),
                ("bullet", 0, "", "Bread", []),
                ("bullet", 1, "", "Whole wheat", []),
                ("checkbox", 0, "checked", "Milk", []),
                ("checkbox", 0, "", "你好", []),
            ]
        ],
        lambda: session.blocks_of_newest_notes(1),
    )
    session.expect_frame("composed")


def text_size_changed(session, places):
    session.keys("ctrl+equal")
    session.expect("the larger text size is saved", 14, session.saved_text_size)
    session.expect_frame("larger-text")


def went_to_a_note(session, places):
    session.press_control("ListRow", FIRST_NOTE)
    session.expect(
        "the row's note is the one the caret is in",
        "Morning — made under",
        lambda: text_after_caret(session, 20),
    )
    session.expect_frame("went-to-a-note")


def searched(session, places):
    session.press_control("Button", "Search")
    session.type(SEARCHED_WORD)
    session.expect("the note list lists the one note with the word", [FIRST_LINE], session.note_list_rows)
    session.expect_frame("searched")
    # The search field keeps the keyboard's focus, so the input method is told of the field and not of the hit's
    # selection in the notebook view, until Escape in the emptied field ends the search. Typing the word hid the
    # chrome, so the frame shows the word selected with no toolbar; a pointer move shows the toolbar over it.
    hit_row = session.control_place("ListRow", FIRST_LINE)
    session.click(hit_row)
    session.expect_frame("opened-a-hit")
    session.move_pointer((hit_row[0] + POINTER_NUDGE, hit_row[1]))
    session.expect(
        "the toolbar shows over the hit's word, selected",
        (204.0, 256.0, 326.0, 36.0),
        lambda: session.control_rect("Group", "Toolbar"),
    )
    session.press_control("TextField", "Search")
    session.keys("ctrl+a", "BackSpace", "Escape")
    session.expect(
        "the notebook view has the keyboard's focus again and tells the input method the hit's selection, Eggs",
        (41, 45, "Eggs"),
        lambda: selected_text(session),
    )


def written_day_set(session, places):
    session.keys("ctrl+2")
    session.press_control("MenuButton", "Note Actions")
    session.press_control("MenuItem", "Set Written Date")
    session.press_control("Day", WRITTEN_DAY_LABEL)
    session.press_control("Button", "Set")
    session.expect(
        "the note's written day is saved",
        [(WRITTEN_DAY, 0)],
        lambda: read_note_by_preview(session.library, FIRST_LINE[:60]),
    )
    session.expect_frame("written-day-set")


def note_order_changed(session, places):
    session.press_control("MenuButton", "Note List Filter")
    session.press_control("MenuItem", "Edited")
    session.expect(
        "the edited order is saved, with no notebook chosen yet",
        [(EDITED_ORDER, None)],
        lambda: read_saved_choices(session.library),
    )
    session.expect(
        "the input method is still told the hit's selection, Eggs, after the calendar and the menu close",
        (41, 45, "Eggs"),
        lambda: selected_text(session),
    )
    session.expect_frame("note-order-changed")


def deleted_and_restored(session, places):
    session.xdotool("mousemove", *[str(round(n)) for n in session.control_place("ListRow", DELETED_NOTE)])
    session.xdotool("click", "3")
    session.press_control("MenuItem", "Delete")
    session.press_control("Button", "Delete")
    session.expect(
        "the deleted note is kept as deleted", [(None, 1)], lambda: read_note_by_preview(session.library, DELETED_NOTE)
    )
    session.press_control("MenuButton", "Note List Filter")
    session.press_control("MenuItem", "Recently Deleted")
    session.expect("Recently Deleted lists the deleted note", [DELETED_NOTE], session.note_list_rows)
    session.expect(
        "the library holds the deleted note, and no other, in Recently Deleted",
        [(DELETED_NOTE,)],
        lambda: read_deleted_notes(session.library),
    )
    session.expect_frame("recently-deleted")
    session.press_control("Button", "Restore")
    session.expect(
        "the restored note is no longer deleted",
        [(None, 0)],
        lambda: read_note_by_preview(session.library, DELETED_NOTE),
    )
    session.expect_frame("restored")


def notebook_made_and_switched(session, places):
    session.press_control("MenuButton", FIRST_NOTEBOOK)
    session.press_control("MenuItem", "New Notebook…")
    session.type(NEW_NOTEBOOK)
    session.keys("Return")
    session.expect(
        "the new notebook is saved without its blank note, which nothing was typed in",
        [(FIRST_NOTEBOOK, 6), (NEW_NOTEBOOK, 0)],
        lambda: read_notebooks(session.library),
    )
    # Only under IBus here, making the notebook leaves the chrome hidden as typing does; a pointer move shows it.
    session.move_pointer((SCREEN_SIZE[0] / 2, SCREEN_SIZE[1] / 2))
    session.expect_frame("notebook-made")
    session.press_control("MenuButton", NEW_NOTEBOOK)
    session.press_control("MenuItem", FIRST_NOTEBOOK)
    session.expect_frame("notebook-switched")


def text_after_caret(session, count):
    caret = session.caret()
    return caret.surrounding_text[caret.cursor : caret.cursor + count]



def line_height_changed_in_the_settings_pane(session, places):
    session.keys("ctrl+comma")
    session.control_place("Slider", "Line height")
    session.expect(
        "the settings pane opens at the window's top right",
        (884.0, 232.0, 288.0, 28.0),
        lambda: session.control_rect("Slider", "Line height"),
    )
    x, y, width, height = session.control_rect("Slider", "Line height")
    session.press((x + width / 2, y + height / 2))
    session.move_pointer((x + width * 0.7, y + height / 2))
    session.move_pointer((x + width * 0.8, y + height / 2))
    session.expect("no line height is saved while its slider is dragged", None, session.saved_line_height)
    session.release()
    session.expect("the line height is saved as its slider is let go", CHOSEN_LINE_HEIGHT, session.saved_line_height)
    session.expect_frame("line-height-changed")
    session.keys("Escape")
    session.expect("Escape closes the settings pane", None, lambda: session.control_rect("Slider", "Line height"))


def closed_and_reopened(session, places):
    session.close()
    both_notes = [
        [
            ("body", 0, "", "Lunch with Sam on March 14 at noon.", [(18, 23, "bold")]),
            ("bullet", 0, "", "Milk", []),
            ("bullet", 0, "", "Eggs", []),
            ("bullet", 0, "", "Bread", []),
        ],
        [
            ("body", 0, "", "Groceries", []),
            ("bullet", 0, "", "Bread", []),
            ("bullet", 1, "", "Whole wheat", []),
            ("checkbox", 0, "checked", "Milk", []),
            ("checkbox", 0, "", "你好", []),
        ],
    ]
    session.expect("both new notes are in the library file after closing", both_notes,
                   lambda: session.blocks_of_newest_notes(2), timeout=0)
    session.launch()
    session.expect("the window opens where it was left", (0, 0, 1200, 900), session.window_place)
    session.expect(
        "the notebook view opens where it was left, with the caret where it was",
        (0, 0, 350.0, 262.0),
        session.caret_place,
    )
    session.expect_frame("reopened")
    session.expect("the text size is kept", 14, session.saved_text_size)
    session.expect("the line height is kept", CHOSEN_LINE_HEIGHT, session.saved_line_height)
    session.expect(
        "the note order and the current notebook are kept",
        [(EDITED_ORDER, FIRST_NOTEBOOK)],
        lambda: read_saved_choices(session.library),
    )


def main_version_library_opened(session, places):
    session.close()
    library = os.path.join(session.output_folder, "main-version.sqlite")
    shutil.copyfile(MAIN_VERSION_LIBRARY, library)
    session.launch(library)
    session.expect(
        "a library file of the version main had before the phase is upgraded in place, its notes kept",
        [(LIBRARY_FILE_VERSION,), ("Journal", 2)],
        lambda: read_rows(library, "PRAGMA user_version") + read_notebooks(library),
    )
    session.expect(
        "a copy of the file before its upgrade is kept beside it",
        True,
        lambda: os.path.exists(os.path.join(session.output_folder, "main-version-version-5.sqlite")),
    )
    session.expect_frame("main-version-opened")


STEPS = [
    opened,
    scrolled,
    typed,
    clicked,
    selected,
    formatted,
    listed,
    list_item_dragged,
    copied_out,
    pasted_in,
    composed,
    text_size_changed,
    went_to_a_note,
    searched,
    written_day_set,
    note_order_changed,
    deleted_and_restored,
    notebook_made_and_switched,
    line_height_changed_in_the_settings_pane,
    closed_and_reopened,
    main_version_library_opened,
]


def selected_text(session):
    caret = session.caret()
    start, end = sorted((caret.anchor, caret.cursor))
    return (caret.anchor, caret.cursor, caret.surrounding_text[start:end])


def caret_ends(session):
    caret = session.caret()
    return (caret.anchor, caret.cursor)


def main():
    output_folder = sys.argv[1]
    refuse_protected_data_folder(output_folder)
    if "XDG_DATA_HOME" not in os.environ:
        sys.exit("end-to-end: XDG_DATA_HOME is not set, so the program would find its data folder in the home folder")
    refuse_protected_data_folder(os.environ["XDG_DATA_HOME"])
    record = "--record" in sys.argv[2:]
    session = Session(output_folder, record)
    places = Places()
    try:
        for step in STEPS:
            print("step: " + step.__name__.replace("_", " "))
            step(session, places)
    except CheckFailed as failure:
        session.failures.append(str(failure))
        print("FAILED: %s" % failure, file=sys.stderr)
    finally:
        session.stop()
    print("Screens and logs: " + output_folder)
    if session.failures:
        print("%d checks failed: %s" % (len(session.failures), "; ".join(session.failures)), file=sys.stderr)
        sys.exit(1)
    print("Every step passed")


if __name__ == "__main__":
    main()
