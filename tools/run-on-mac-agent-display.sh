#!/bin/sh
# Runs a command that opens one window on the display of the Mac marked for agents, inside a `livetree task` that
# leases that display, and fails when its window opens anywhere else (tools/mac-agent-display.sh).
#
# Usage: tools/run-on-mac-agent-display.sh <command> [argument ...]
set -eu
[ $# -gt 0 ] || { echo "usage: tools/run-on-mac-agent-display.sh <command> [argument ...]" >&2; exit 2; }
. "$(dirname "$0")/mac-agent-display.sh"
on_agent_display "$0" "$@"
run_on_agent_display "$@"
