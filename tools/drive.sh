#!/bin/sh
# Runs scripts against the real program through the script driver, on the host of the machine it runs on: under a
# virtual X screen on Linux (tools/drive-linux.sh), and in a real window on the Mac (tools/drive-mac.sh). Run it
# through `livetree task drive`, with script names after `--`.
#
# Usage: tools/drive.sh [script-name ...]
set -eu
here=$(dirname "$0")
case "$(uname -s)" in
    Darwin) exec "$here/drive-mac.sh" "$@" ;;
    *) exec "$here/drive-linux.sh" "$@" ;;
esac
