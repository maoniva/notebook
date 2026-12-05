#!/bin/sh
# Scrolls the program and the platform's own text view the same way on the Mac and prints where their scroll traces
# differ. For each scroll named, the release build of the script driver runs the program on a fresh copy of the large
# generated library and then NSTextView on the same library's text, each in a 1200 by 900 point window on the display
# marked for agents, which it leases alone (tools/mac-agent-display.sh), plays the scroll inside the program and
# writes the trace when the window closes. A trace counts only once its window was seen on that display. The traces
# and the comparison of each scroll go to NOTEBOOK_SCROLL_TRACES, /var/tmp/notebook-rust/scroll-traces unless set.
# The comparison holds the app to the Mac's budgets for a scroll, which `xtask speed-budget` prints from
# xtask/src/speed_budgets.rs as <budget>=<limit>. The script driver refuses a comparison missing one of them by
# name, at run time: the compiler does not tie these three to their measurement.
#
# The scrolls are trackpad-drag, wheel, past-the-start, past-the-end and scroll-bar-drag, all of them when none is
# named, and the selection drags past either end of docs/research/edge-scrolling.md: selection-past-the-end,
# selection-past-the-start and selection-held-past-the-end. The scroll by-hand plays nothing: scroll each window with the trackpad, then close it with its red button.
# It is the owner's, and opens its windows on the owner's display, with no lease; it also prints how the platform's
# momentum went on after each KeepAnchor move the app applied during it. The app's frame log of each scroll goes
# beside its trace.
#
# Usage: tools/compare-scrolling-mac.sh [scroll ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
output_root=${NOTEBOOK_SCROLL_TRACES:-/var/tmp/notebook-rust/scroll-traces}
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$output_root"

cd "$repository_root"
. tools/mac-agent-display.sh
if [ -z "${NOTEBOOK_AGENT_DISPLAY_ASKED:-}" ]; then
    livetree task --medium -- cargo build --locked --release -j 2 -p notebook-script-driver \
        --bin notebook-script-driver -p notebook-test-support --bin generate-library -p xtask --bin xtask
fi
large_library=$(target/release/generate-library large --if-missing)

if [ "$#" -eq 0 ]; then
    set -- trackpad-drag wheel past-the-start past-the-end scroll-bar-drag
fi
run_traced=run_on_agent_display
if [ "$*" = by-hand ]; then
    run_traced=
else
    on_agent_display --exclusive "$0" "$@"
fi

# Prints, for each KeepAnchor move the app applied while the platform's momentum moved the scroll view, whether the
# momentum went on moving it afterwards, from the app's frame log.
momentum_through_keep_anchor() {
    awk '
        /^scroller set: .*reason=KeepAnchor .*motion=Decelerating/ { applied += 1; waiting = 1; next }
        /^scroller moved: .*motion=Decelerating/ && waiting { went_on += 1; waiting = 0 }
        /^scroller moved: .*motion=Settled/ && waiting { stopped += 1; waiting = 0 }
        END {
            printf "momentum: %d KeepAnchor moves applied during momentum; it went on after %d and settled after %d\n",
                applied, went_on, stopped + waiting
        }' "$1"
}

late_frames_budget=$(target/release/xtask speed-budget mac-scrolling-late-frames-beyond-the-native-view)
frames_drawing_no_blocks_budget=$(target/release/xtask speed-budget mac-scrolling-frames-drawing-no-blocks)
bounce_drawn_within_budget=$(target/release/xtask speed-budget mac-scrolling-bounce-drawn-within)

mkdir -p "$output_root"
for scroll in "$@"; do
    rm -f "$output_root/$scroll-library.sqlite" "$output_root/$scroll-library.sqlite-wal" \
        "$output_root/$scroll-library.sqlite-shm"
    cp "$large_library" "$output_root/$scroll-library.sqlite"
    NOTEBOOK_FRAME_LOG=1 $run_traced target/release/notebook-script-driver trace "$scroll" app \
        "$output_root/$scroll-library.sqlite" "$output_root/$scroll-app.txt" 2>"$output_root/$scroll-frame-log.txt"
    $run_traced target/release/notebook-script-driver trace "$scroll" native large "$output_root/$scroll-native.txt"
    echo "== $scroll"
    target/release/notebook-script-driver compare "$output_root/$scroll-app.txt" "$output_root/$scroll-native.txt" \
        "$late_frames_budget" "$frames_drawing_no_blocks_budget" "$bounce_drawn_within_budget" |
        tee "$output_root/$scroll-comparison.txt"
    if [ "$scroll" = by-hand ]; then
        momentum_through_keep_anchor "$output_root/$scroll-frame-log.txt" | tee -a "$output_root/$scroll-comparison.txt"
    fi
done
