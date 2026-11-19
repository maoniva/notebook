#!/bin/sh
# Scrolls the program and the platform's own text view the same way on the Mac and prints where their scroll traces
# differ. For each scroll named, the release build of the script driver runs the program on a fresh copy of the large
# generated library and then NSTextView on the same library's text, each in a 1200 by 900 point window on the display
# marked for agents, which it leases alone (tools/mac-agent-display.sh), plays the scroll inside the program and
# writes the trace when the window closes. A trace counts only once its window was seen on that display. The traces
# and the comparison of each scroll go to NOTEBOOK_SCROLL_TRACES, /var/tmp/notebook-rust/scroll-traces unless set.
#
# The scrolls are trackpad-drag, wheel, past-the-start, past-the-end and scroll-bar-drag, all of them when none is
# named. The scroll by-hand plays nothing: scroll each window with the trackpad, then close it with its red button.
# It is the owner's, and opens its windows on the owner's display, with no lease.
#
# Usage: tools/compare-scrolling-mac.sh [scroll ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
output_root=${NOTEBOOK_SCROLL_TRACES:-/var/tmp/notebook-rust/scroll-traces}

cd "$repository_root"
. tools/mac-agent-display.sh
cargo build --locked --release -j 2 -p notebook-script-driver --bin notebook-script-driver \
    -p notebook-test-support --bin generate-library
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

mkdir -p "$output_root"
for scroll in "$@"; do
    rm -f "$output_root/$scroll-library.sqlite" "$output_root/$scroll-library.sqlite-wal" \
        "$output_root/$scroll-library.sqlite-shm"
    cp "$large_library" "$output_root/$scroll-library.sqlite"
    $run_traced target/release/notebook-script-driver trace "$scroll" app "$output_root/$scroll-library.sqlite" \
        "$output_root/$scroll-app.txt"
    $run_traced target/release/notebook-script-driver trace "$scroll" native large "$output_root/$scroll-native.txt"
    echo "== $scroll"
    target/release/notebook-script-driver compare "$output_root/$scroll-app.txt" "$output_root/$scroll-native.txt" |
        tee "$output_root/$scroll-comparison.txt"
done
