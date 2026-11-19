#!/bin/bash
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
bash "$here/scenario.sh" install
summary=/var/tmp/notebook-rust/ticket-10/results/summary.txt
: > "$summary"
for name in ${SCENARIOS:-s1-typing s2-autocorrect s3-suggestions s4-undo s5-japanese s6-chinese s7-hardware}; do
  echo "$name: $(bash "$here/$name.sh" 2>&1 | tail -1)" | tee -a "$summary"
done
