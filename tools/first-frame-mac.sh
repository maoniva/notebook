#!/bin/sh
# Runs on the Mac: opens an app bundle's program once on a library, on the display the owner marked for agents, and
# waits up to 30 seconds for its window to be on that display and for its frame log to say a frame was presented.
# It then stops that one program, and fails unless both were seen. It refuses while a notebook-desktop already runs,
# so that it never stops one of the owner's. tools/mac-app-linux.sh first-frame copies it to the Mac and runs it.
#
# Usage: tools/first-frame-mac.sh <Notebook.app> <library file> <frame log to write>
set -eu

tools_folder=$(cd "$(dirname "$0")" && pwd)
. "$tools_folder/protected-data-folders.sh"
. "$(dirname "$0")/mac-agent-display.sh"
on_agent_display "$0" "$@"

[ $# -eq 3 ] || { echo "usage: $0 <Notebook.app> <library file> <frame log to write>" >&2; exit 2; }
bundle=$1
library=$2
frame_log=$3
refuse_protected_data_folder "$library"
refuse_protected_data_folder "$frame_log"
if pgrep -x notebook-desktop >/dev/null; then
    echo "Refused: a notebook-desktop is already running" >&2
    exit 1
fi

NOTEBOOK_FRAME_LOG=1 "$bundle/Contents/MacOS/notebook-desktop" "$library" 2>"$frame_log" &
program=$!
placed=no
presented=no
tries=0
while [ "$tries" -lt 300 ] && kill -0 "$program" 2>/dev/null; do
    if [ "$placed" = no ] && livetree display check --pid "$program" --json 2>/dev/null |
        grep -q "\"uuid\": \"$LIVETREE_DISPLAY_UUID\""; then
        placed=yes
    fi
    grep -q '^frame 1 presented' "$frame_log" && presented=yes
    [ "$placed" = yes ] && [ "$presented" = yes ] && break
    tries=$((tries + 1))
    sleep 0.1
done
kill "$program" 2>/dev/null || true
wait "$program" 2>/dev/null || true

[ "$placed" = yes ] || { echo "The window was never seen on the display marked for agents" >&2; exit 1; }
[ "$presented" = yes ] || { echo "No frame was presented; the frame log is $frame_log" >&2; exit 1; }
grep '^frame 1 presented' "$frame_log"
echo "The window was on the display marked for agents and presented its first frame"
