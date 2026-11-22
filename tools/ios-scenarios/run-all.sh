#!/bin/bash
# Installs the app bundle in the booted simulator, runs every scenario (or those SCENARIOS names) against the
# platform's own UITextView and the app on the library, writes a line per scenario to the summary and uninstalls
# the app. Run it on the Mac inside `livetree task --requires-display`.
#
# Usage: tools/ios-scenarios/run-all.sh <app bundle made from notebook-ios-scenarios with --identifier
#        com.avinoam.notebook-rust.scenarios>
#        <library made by generate-library --text tools/ios-scenarios/note.txt>
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
export SCENARIO_LIBRARY="$2"
bash "$here/scenario.sh" install "$1"
trap 'bash "$here/scenario.sh" uninstall' EXIT
mkdir -p "$SCENARIO_RESULTS"
summary="$SCENARIO_RESULTS/summary.txt"
: > "$summary"
for name in ${SCENARIOS:-s1-typing s2-autocorrect s3-suggestions s4-undo s5-japanese s6-chinese s7-hardware s8-gestures}; do
  echo "$name: $(bash "$here/$name.sh" 2>&1 | tail -1)" | tee -a "$summary"
done
