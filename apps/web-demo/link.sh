#!/bin/bash
# Skia's prebuilt file uses Emscripten's own exceptions, and rustc asks for WebAssembly's (rust-skia/rust-skia#1287).
args=()
for arg in "$@"; do [ "$arg" != "-fwasm-exceptions" ] && args+=("$arg"); done
exec em++ "${args[@]}"
