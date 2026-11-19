#!/bin/sh
# Measures the three ways of drawing on the Mac that ticket #78 compared: cold opens of the bundled app, then scroll
# comparisons. Run on the Mac from a checkout of commit 1c2ea09, built in release and bundled with tools/bundle-mac.sh
# into /var/tmp/notebook-rust/ticket-78/Notebook Rust.app. The other two renderers were deleted after it.
here=$(cd "$(dirname "$0")" && pwd)
cd /var/tmp/notebook-rust/ticket-78/checkout
. tools/mac-env.sh
B="/var/tmp/notebook-rust/ticket-78/Notebook Rust.app/Contents/MacOS/notebook-desktop"
L=/var/tmp/notebook-rust/generated-libraries/version-5/large.sqlite
for v in vello-gpu vello processor-image; do
    if [ "$v" = vello-gpu ]; then unset NOTEBOOK_RENDERER_FOR_MEASURING; else export NOTEBOOK_RENDERER_FOR_MEASURING=$v; fi
    python3 "$here/cold-open.py" "$B" "$L" 4 "$v-first" --first
    python3 "$here/cold-open.py" "$B" "$L" 10 "$v-later"
done
for v in vello processor-image; do
    export NOTEBOOK_RENDERER_FOR_MEASURING=$v
    NOTEBOOK_SCROLL_TRACES=/var/tmp/notebook-rust/ticket-78/traces/$v livetree task --medium -- tools/compare-scrolling-mac.sh 2>&1 | grep -E "^==|^app:|^native view:|rror|panic"
done
unset NOTEBOOK_RENDERER_FOR_MEASURING
NOTEBOOK_SCROLL_TRACES=/var/tmp/notebook-rust/ticket-78/traces/vello-gpu-2 livetree task --medium -- tools/compare-scrolling-mac.sh 2>&1 | grep -E "^==|^app:|^native view:|rror|panic"
echo BATCH-FINISHED
