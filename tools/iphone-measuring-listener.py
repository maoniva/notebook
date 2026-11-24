"""Stores what the iPhone's measuring build posts, for tools/iphone-measuring.sh.

It listens on one address of the tailnet over plain HTTP. Each `POST /measurements/<name>` is written as it came to
`<folder>/<UTC time>-<name>.json`, and answered with the file's name. `GET /` answers "listening".

Usage: python3 tools/iphone-measuring-listener.py <address> <port> <folder>
"""

import http.server
import pathlib
import re
import sys
import time

LARGEST_POST = 64 * 1024 * 1024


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


def main():
    address, port, folder = sys.argv[1], int(sys.argv[2]), pathlib.Path(sys.argv[3])
    folder.mkdir(parents=True, exist_ok=True)
    Listener.folder = folder
    server = http.server.ThreadingHTTPServer((address, port), Listener)
    print(f"listening on {address}:{server.server_address[1]}, storing in {folder}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
