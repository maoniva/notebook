#!/bin/sh
# Times on the Mac the scenarios of frame layers the Mac app has, the app driving itself in the script driver's traces of
# them (`cargo xtask layer-scenarios`), with the display marked for agents leased alone.
#
# Run it at the top level, not inside another livetree task, as tools/speed-mac.sh.
#
# It builds two crates at a time, as the Mac's owner may be using it.
#
# Usage: tools/layer-scenarios-mac.sh [scenario ...] [switch ...]
set -eu
cd "$(dirname "$0")/.."
. tools/mac-agent-display.sh
on_agent_display --exclusive tools/layer-scenarios-mac.sh "$@"
[ -n "${LIVETREE_JOB_TOKEN:-}" ] || { echo "run it at the top level, where livetree leases the display" >&2; exit 1; }
export CARGO_BUILD_JOBS=2
exec cargo xtask layer-scenarios --in-the-mac-app "$@"
