#!/bin/bash
# PROTOTYPE: builds the browser demo into the folder given, /var/tmp/notebook-rust/web-demo/site without one.
set -euo pipefail
cd "$(dirname "$0")/../.."
site=${1:-/var/tmp/notebook-rust/web-demo/site}
mkdir -p "$site"
export EMSDK_QUIET=1
source ~/.local/share/emsdk/emsdk_env.sh
if [ ! -f apps/web-demo/page/library.sqlite ] || [ apps/web-demo/page/library.txt -nt apps/web-demo/page/library.sqlite ]; then
    cargo run -q -p notebook-test-support --bin make-web-demo-library -- apps/web-demo/page/library.txt apps/web-demo/page/library.sqlite
fi
emcc -mexception-handling -c apps/web-demo/exception-tag.s -o "$site/../exception-tag.o"
exports=_main,_malloc,_free,$(grep -o 'fn wd_[a-z_]*' apps/web-demo/src/page.rs | sed 's/fn /_/' | paste -sd,)
export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER=$PWD/apps/web-demo/link.sh
export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS="-Cpanic=abort -Clink-arg=-sEXPORTED_FUNCTIONS=$exports \
 -Clink-arg=-sEXPORTED_RUNTIME_METHODS=GL,FS,UTF8ToString,stringToUTF8,lengthBytesUTF8 \
 -Clink-arg=-sMODULARIZE=1 -Clink-arg=-sEXPORT_NAME=createNotebook -Clink-arg=-sENVIRONMENT=web \
 -Clink-arg=-sMAX_WEBGL_VERSION=2 -Clink-arg=-sMIN_WEBGL_VERSION=2 -Clink-arg=-sGL_ENABLE_GET_PROC_ADDRESS=1 \
 -Clink-arg=-sALLOW_MEMORY_GROWTH=1 -Clink-arg=-sINITIAL_MEMORY=134217728 -Clink-arg=-sSTACK_SIZE=8388608 \
 -Clink-arg=$(realpath "$site/../exception-tag.o") -Clink-arg=-sSUPPORT_LONGJMP=emscripten -Clink-arg=-sFORCE_FILESYSTEM=1"
cargo build --release --target wasm32-unknown-emscripten -p notebook-web-demo
out=target/wasm32-unknown-emscripten/release
cp "$out"/notebook-web-demo.js "$site/notebook.js"
cp "$out"/notebook_web_demo.wasm "$site/" 2>/dev/null || cp "$out"/notebook-web-demo.wasm "$site/"
cp apps/web-demo/page/index.html apps/web-demo/page/page.js "$site/"
cp /usr/share/fonts/truetype/noto/NotoColorEmoji.ttf "$site/emoji.ttf"
ls -la "$site"
