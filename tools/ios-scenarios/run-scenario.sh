#!/bin/bash
# Runs a scenario's steps against the UITextView reference and then the app, and compares their dumps.
set -euo pipefail
name="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/$name"
rm -rf "$out"
mkdir -p "$out"
for mode in ${SCENARIO_MODES:-ref app}; do
  bash "$here/drive.sh" "$out" "$mode" "$@"
done
bash "$here/compare.sh" "$out" | tee "$out/compare.txt"
