"""Stores what the measuring build of the iPhone app posts, and holds a whole post to the frame budgets.

`listen` listens on one address over plain HTTP: the Mac's own for the simulator, or the tailnet's for the phone.
Each `POST /measurements/<name>` is written as it came to `<folder>/<UTC time>-<name>.json`, and answered with the
file's name. `GET /` answers "listening".

`hold` reads the `frame_budgets` of a whole post, which the build measures over the app's own sections of the pass
that drives itself, and holds them to the two budgets `cargo xtask speed-budget` prints, such as
`simulator-frame-drawing=95/100/6` and `simulator-refreshes-without-a-frame=2/100`. It prints a line for each and
exits with 1 when either is over.

`first-use` reads a whole post and its run's frame log and prints one line of what a first use shows: the cold open,
the slowest frame after the first on the main thread (the app's part and the drawing there) with its section, the
slowest frame of the first pan to the notes sidebar, the notes sidebar's first opening, and the warm-up steps drawn
with the slowest, each of which blocks the main thread.

Usage: python3 tools/measuring-listener.py listen <address> <port> <folder>
       python3 tools/measuring-listener.py hold <whole post> <drawing budget> <refreshes budget>
       python3 tools/measuring-listener.py first-use <whole post> <frame log>
"""

import http.server
import json
import pathlib
import re
import sys
import time

LARGEST_POST = 64 * 1024 * 1024
DRAWING_SHARE = (95, 100)


class Listener(http.server.BaseHTTPRequestHandler):
    folder = pathlib.Path(".")

    def answer(self, status, words):
        body = words.encode()
        self.send_response(status)
        self.send_header("Content-Type", "text/plain; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        self.answer(200 if self.path == "/" else 404, "listening" if self.path == "/" else "nothing here")

    def do_POST(self):
        length = int(self.headers.get("Content-Length") or -1)
        if not self.path.startswith("/measurements/") or not 0 <= length <= LARGEST_POST:
            self.answer(400, "post to /measurements/<name> with a Content-Length")
            return
        name = re.sub(r"[^A-Za-z0-9-]", "", self.path[len("/measurements/"):])[:120] or "unnamed"
        body = self.rfile.read(length)
        stored = self.folder / f"{time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())}-{name}.json"
        stored.write_bytes(body)
        print(f"stored {stored.name}, {len(body)} bytes, from {self.client_address[0]}", flush=True)
        self.answer(200, f"stored as {stored.name}, {len(body)} bytes")

    def log_message(self, format, *arguments):
        pass


def listen(address, port, folder):
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    Listener.folder = folder
    server = http.server.ThreadingHTTPServer((address, int(port)), Listener)
    print(f"listening on {address}:{server.server_address[1]}, storing in {folder}", flush=True)
    server.serve_forever()


def budget(printed):
    name, _, limit = printed.partition("=")
    return name, limit.split("/")


def hold(post, drawing_budget, refreshes_budget):
    measured = json.loads(pathlib.Path(post).read_text())["frame_budgets"]
    drawing_name, (count, out_of, within_ms) = budget(drawing_budget)
    refreshes_name, (most, refreshes_out_of) = budget(refreshes_budget)
    if (float(count), float(out_of)) != DRAWING_SHARE:
        sys.exit(f"{drawing_name}: the build measures 95 in 100, not {count} in {out_of}")
    frames = measured["frames_finished"] + measured["frames_lost"] + measured["frames_unreported"]
    drawing_ms = measured["drawing_ms_95_in_100"]
    if drawing_ms is None:
        drawing_held = False
        at_share = "lost or never reported by the graphics card"
    else:
        drawing_held = frames > 0 and drawing_ms <= float(within_ms)
        at_share = f"within {drawing_ms:.3f} ms"
    print(
        f"{drawing_name}: {count} in {out_of} of {frames} frames {at_share}, "
        f"{'within' if drawing_held else 'over'} {within_ms} ms"
    )
    wanting = measured["refreshes_wanting_a_frame"]
    without = measured["refreshes_without_a_frame"]
    refreshes_held = wanting > 0 and without * float(refreshes_out_of) <= float(most) * wanting
    print(
        f"{refreshes_name}: {without} of {wanting} refreshes that wanted a frame got none, "
        f"{'within' if refreshes_held else 'over'} {most} in {refreshes_out_of}"
    )
    return 0 if drawing_held and refreshes_held else 1


FIRST_COLD_OPEN = "milliseconds from the program starting to its first frame presented"
WARM_UP_STEP = re.compile(r"^warm-up drawn: .* ms=([0-9.]+)")


def slowest_on_main_thread(section):
    columns = section["frame_columns"]
    app_part, drawing = columns.index("app_part_ms"), columns.index("drawing_on_main_thread_ms")
    return max(frame[app_part] + frame[drawing] for frame in section["frames"])


def first_use(post, frame_log):
    whole = json.loads(pathlib.Path(post).read_text())
    sections = [section for section in whole["sections"] if section["kind"] == "app" and section["frames"]]
    if not sections:
        sys.exit(f"{post}: no section of the app's has a frame")
    slowest_ms, slowest_label = max((slowest_on_main_thread(section), section["label"]) for section in sections)
    first_opening = next(
        (section for section in sections if section["label"].startswith("pan to the notes sidebar")), None
    )
    if first_opening is None:
        sys.exit(f"{post}: no pan to the notes sidebar, so no first opening of it")
    opening_ms = slowest_on_main_thread(first_opening)
    steps = [float(match.group(1)) for match in map(WARM_UP_STEP.match, pathlib.Path(frame_log).read_text().splitlines())
             if match]
    slowest_step = f", the slowest {max(steps):.1f} ms" if steps else ""
    print(
        f"cold open {whole['numbers'][FIRST_COLD_OPEN]:.1f} ms; slowest frame after the first {slowest_ms:.1f} ms, "
        f"in {slowest_label}; the notes sidebar's first opening {opening_ms:.1f} ms; "
        f"{len(steps)} warm-up steps{slowest_step}"
    )


def main():
    arguments = sys.argv[1:]
    if len(arguments) == 4 and arguments[0] == "listen":
        listen(*arguments[1:])
    elif len(arguments) == 4 and arguments[0] == "hold":
        sys.exit(hold(*arguments[1:]))
    elif len(arguments) == 3 and arguments[0] == "first-use":
        first_use(*arguments[1:])
    else:
        sys.exit(__doc__.split("Usage: ")[1])

if __name__ == "__main__":
    main()
