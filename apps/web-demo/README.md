# Browser demo (prototype, throwaway)

The Notebook app compiled to wasm and drawn with Skia on WebGL in a desktop Chromium, over a made-up library in
memory. It answers how hard a web version would be and how it feels. Nothing is saved or synced.

## Run it

1. `rustup target add wasm32-unknown-emscripten`, and emsdk 7.0.5 installed in `~/.local/share/emsdk`.
2. Skia's prebuilt file for `wasm32-unknown-emscripten-ganesh-gl-jpegd-jpege-pdf`, release 0.157.0 of
   `rust-skia/skia-binaries`, in `~/.local/share/notebook-rust-skia/0.157.0/`.
3. `livetree task --heavy -- apps/web-demo/build.sh`, which writes `/var/tmp/notebook-rust/web-demo/site`.
4. `node apps/web-demo/serve.mjs /var/tmp/notebook-rust/web-demo/site 47490`. Off this machine it needs HTTPS for the
   clipboard, such as `tailscale serve --bg --https=47446 http://127.0.0.1:47490`.

`try.mjs` and `try2.mjs` drive it in Chrome and save pictures; their paths are this machine's.

## What was found (31 December 2026)

- The shared crates compile as they are. The host's rules are a copy of `host-linux`'s `WindowHost`.
- `link.sh` and `exception-tag.s` work around rust-skia/rust-skia#1287: Skia's file and rustc use different exceptions.
- There are no threads: storage answers on the calling thread, and worker values run once a screen refresh. A large
  library was not tried.
- The app is 11.2 MB, 4.0 MB as served with brotli, Skia included. The emoji font adds 10 MB.
- On an Intel UHD 630, a typical frame takes about 2 ms while scrolling and 7 ms while typing.

## Ideas for later

- Draw emoji with the browser's own font on a hidden canvas and hand Skia the picture, in place of the 10 MB font.
- The same for words would give Apple's San Francisco on a Mac, with widths from the browser. It needs a second source
  of measurements in `text-layout`, which works from font files.
- Saving would need SQLite on OPFS in a web worker. Sync would need `fetch`, the browser's WebSocket and CORS on the
  server.
