#!/bin/bash
# In the leased simulator: livetree simulator run --light --wait -- bash run.sh <batch file>
# run <name> <"VARIABLE=value ..."> <hid.sh steps, pic:<name>, post:<notification>, film, cut ...>
set -u
probe="$(cd "$(dirname "$0")" && pwd)"
batch="$1"
cd /var/tmp/notebook-rust/native-views || exit 1
runs=/var/tmp/notebook-rust/native-views-runs
S=tools/ios-scenarios
export SCENARIO_LIBRARY=/var/tmp/notebook-rust/native-views-notes.sqlite SCENARIO_STDERR=$HOME/Library/Caches/native-views
export SIMCTL_CHILD_DYLD_INSERT_LIBRARIES=$probe/probe.dylib
mkdir -p $runs/results
source $S/env.sh
bash $S/scenario.sh install $runs/scenarios.app
bash $S/scenario.sh keyboards "en_US@sw=QWERTY;hw=Automatic" "emoji@sw=Emoji"
flush() { [ ${#steps[@]} -gt 0 ] && bash $probe/hid.sh "${steps[@]}" >> "$runs/results/$name.hid" 2>&1; steps=(); }
run() {
  name=$1 settings=$2; shift 2
  rm -f "$SCENARIO_STDERR-app.txt" "$runs/results/$name.hid"
  ( for one in $settings; do export "SIMCTL_CHILD_$one"; done; bash $S/scenario.sh launch app )
  steps=()
  for step in "$@"; do
    case "$step" in
      pic:*) flush; bash $S/scenario.sh shot "$runs/results/$name-${step#pic:}.png" ;;
      post:*) flush; xcrun simctl spawn "$SCENARIO_UDID" notifyutil -p "probe.${step#post:}" ;;
      film) flush; rm -f "$runs/results/$name.mp4"; xcrun simctl io "$SCENARIO_UDID" recordVideo --codec h264 "$runs/results/$name.mp4" >/dev/null 2>"$runs/film.log" & filming=$!; until grep -q "Recording started" "$runs/film.log"; do sleep 0.1; done ;;
      cut) flush; kill -INT $filming; wait $filming ;;
      *) steps+=("$step") ;;
    esac
  done
  flush
  cp "$SCENARIO_STDERR-app.txt" "$runs/results/$name.log"
  grep -H "Terminating app" "$runs/results/$name.log"
}
. "$batch"
bash $S/scenario.sh uninstall
rm -f "$SCENARIO_STDERR-app.txt"
echo done
