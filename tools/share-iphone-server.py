"""Serves one shared iPhone build to Tailscale Serve, for tools/share-iphone.sh.

It listens on 127.0.0.1 only and answers just the three files of the build under its token: the install page, the
manifest and the package. Every other path, and every path once the link has expired, gets 404, with no listing.
At the expiry it takes the link down itself, as `tools/share-iphone.sh --stop` would, and exits.

Usage: python3 tools/share-iphone-server.py <share folder> <local port> <expiry, seconds since the Unix epoch>
"""

import http.server
import pathlib
import subprocess
import sys
import threading
import time

SERVED_FILES = {
    "": ("index.html", "text/html; charset=utf-8"),
    "manifest.plist": ("manifest.plist", "text/xml"),
    "app.ipa": ("app.ipa", "application/octet-stream"),
}


def main():
    share_folder = pathlib.Path(sys.argv[1])
    local_port = int(sys.argv[2])
    expiry = float(sys.argv[3])
    token = (share_folder / "token").read_text().strip()
    build_folder = share_folder / "build"

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.answer(send_body=True)

        def do_HEAD(self):
            self.answer(send_body=False)

        def answer(self, send_body):
            prefix = f"/{token}/"
            path = self.path.split("?", 1)[0]
            served = SERVED_FILES.get(path[len(prefix):]) if path.startswith(prefix) else None
            if served is None or time.time() >= expiry:
                self.send_error(404)
                return
            name, content_type = served
            file = build_folder / name
            self.send_response(200)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(file.stat().st_size))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            if send_body:
                with file.open("rb") as body:
                    while chunk := body.read(1 << 20):
                        self.wfile.write(chunk)

        def log_message(self, format, *arguments):
            line = format % arguments
            sys.stderr.write(f"{time.strftime('%Y-%m-%dT%H:%M:%S')} {line.replace(token, '<token>')}\n")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", local_port), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    time.sleep(max(0.0, expiry - time.time()))
    server.shutdown()
    stop_command = pathlib.Path(__file__).with_name("share-iphone.sh")
    subprocess.run([str(stop_command), "--stop", "--expired"], check=False)


if __name__ == "__main__":
    main()
