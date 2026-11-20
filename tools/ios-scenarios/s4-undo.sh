#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bash "$here/run-scenario.sh" s4-undo \
  select:983 "soft: one two three" sleep:1 dump:typed \
  undo dump:undo-typing redo dump:redo-typing \
  "soft: teh " sleep:1 dump:corrected \
  undo dump:undo-1 undo dump:undo-2 undo dump:undo-3 \
  redo dump:redo-1 redo dump:redo-2
