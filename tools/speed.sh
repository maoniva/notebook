#!/bin/sh
# Measures speed against the budgets in xtask/src/speed_budgets.rs on the machine it runs on: every measurement in a
# headless GNOME Shell on the graphics card on Linux (`cargo xtask speed`), and the part that can be measured on the
# Mac there (tools/speed-mac.sh). Run it through `livetree task speed`; on Linux, measurement names after `--` pick some.
#
# Usage: tools/speed.sh [measurement ...]
set -eu
here=$(dirname "$0")
case "$(uname -s)" in
    Darwin) exec "$here/speed-mac.sh" ;;
    *) exec cargo xtask speed "$@" ;;
esac
