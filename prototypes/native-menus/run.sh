#!/bin/bash
# Runs batch.sh's runs in the leased simulator: livetree simulator run --light --wait -- bash run.sh <batch file>
# A batch line is: run <name> <"VARIABLE=value ..." for the probe> <hid.sh steps ...>. `pic:<name>` screenshots.
set -u
probe="$(cd "$(dirname "$0")" && pwd)"
batch="$1"
cd /var/tmp/notebook-rust/native-menus || exit 1
runs=/var/tmp/notebook-rust/native-menus-runs
S=tools/ios-scenarios
export SCENARIO_LIBRARY=$runs/notes.sqlite SCENARIO_STDERR=$HOME/Library/Caches/native-menus
export SIMCTL_CHILD_DYLD_INSERT_LIBRARIES=$probe/native_menus.dylib
export SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1
mkdir -p $runs/results
source $S/env.sh
bash $S/scenario.sh install $runs/scenarios.app
run() {
  name=$1 settings=$2; shift 2
  rm -f "$SCENARIO_STDERR-app.txt"
  ( for one in $settings; do export "SIMCTL_CHILD_$one"; done; bash $S/scenario.sh launch app )
  bash $S/hid.sh wait:1 drag:0.05,0.4,0.2,10,450,330,450 wait:1.5
  steps=()
  for step in "$@"; do
    case "$step" in
      pic:*) [ ${#steps[@]} -gt 0 ] && bash $S/hid.sh "${steps[@]}"; steps=(); bash $S/scenario.sh shot "$runs/results/$name-${step#pic:}.png" ;;
      film) [ ${#steps[@]} -gt 0 ] && bash $S/hid.sh "${steps[@]}"; steps=(); rm -f "$runs/results/$name.mp4"
            xcrun simctl io "$SCENARIO_UDID" recordVideo --codec h264 "$runs/results/$name.mp4" >/dev/null 2>&1 & filming=$!; sleep 2 ;;
      *) steps+=("$step") ;;
    esac
  done
  [ ${#steps[@]} -gt 0 ] && bash $S/hid.sh "${steps[@]}"
  [ -n "${filming:-}" ] && { sleep 1; kill -INT $filming; wait $filming; filming=; }
  cp "$SCENARIO_STDERR-app.txt" "$runs/results/$name.log"
}
. "$batch"
bash $S/scenario.sh uninstall
rm -f "$SCENARIO_STDERR-app.txt"
echo done
