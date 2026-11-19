#!/bin/sh
# Measures the three ways of drawing on the Mac that ticket #78 compared, on the display marked for agents, which it
# leases alone: cold opens of the bundled app, then scroll comparisons against NSTextView. The two ways it did not
# keep were deleted by the commit "Delete the renderers built only to measure"; run this from a checkout with that
# commit reverted, which brings back NOTEBOOK_RENDERER_FOR_MEASURING (vello, processor-image), built in release.
#
# Usage: docs/research/macos-scrolling/renderers.sh <checkout> <output-folder>
set -eu
here=$(cd "$(dirname "$0")" && pwd)
checkout=$1
output=$2
cd "$checkout"
. tools/mac-env.sh
. tools/mac-agent-display.sh
on_agent_display --exclusive "$here/renderers.sh" "$@"
mkdir -p "$output"
bundle="$output/Notebook Rust.app"
tools/bundle-mac.sh target/release/notebook-desktop "$bundle" >/dev/null
binary="$bundle/Contents/MacOS/notebook-desktop"
library=$(target/release/generate-library large --if-missing)
for way in vello-gpu vello processor-image; do
    if [ "$way" = vello-gpu ]; then unset NOTEBOOK_RENDERER_FOR_MEASURING; else export NOTEBOOK_RENDERER_FOR_MEASURING=$way; fi
    python3 "$here/cold-open.py" "$binary" "$library" 4 "$way-first" --first
    python3 "$here/cold-open.py" "$binary" "$library" 10 "$way-later"
    NOTEBOOK_SCROLL_TRACES="$output/$way" tools/compare-scrolling-mac.sh 2>&1 | grep -E "^==|^app:|^native view:"
done
echo "measured on display $LIVETREE_DISPLAY_UUID at ${LIVETREE_DISPLAY_REFRESH_HZ:-?} Hz"
