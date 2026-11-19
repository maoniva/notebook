#!/bin/bash
set -euo pipefail
name="$1"
shift
here="$(cd "$(dirname "$0")" && pwd)"
out="/var/tmp/notebook-rust/ticket-10/results/$name"
rm -rf "$out"
mkdir -p "$out"
for mode in ${MODES:-ref rust}; do
  NB_KEYBOARDS="${NB_KEYBOARDS:-}" bash "$here/drive.sh" "$out" "$mode" "$@"
done
bash "$here/compare.sh" "$out" | tee "$out/compare.txt"
