#!/bin/bash
# try.sh <steps file>: installs, launches, runs the steps of a file sourced here, uninstalls.
set -uo pipefail
root=/var/tmp/notebook-rust/native-sheet
cd $root
source tools/ios-scenarios/env.sh
export SCENARIO_LIBRARY=/var/tmp/notebook-rust/965/small.sqlite
export SCENARIO_STDERR="$HOME/Library/Caches/notebook-965"
out=/var/tmp/notebook-rust/965/out
mkdir -p $out
sc() { bash tools/ios-scenarios/scenario.sh "$@"; }
hid() { bash tools/ios-scenarios/hid.sh "$@"; }
data() { xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data; }
shot() { sc shot "$out/$1.png"; }
# rec <name> <seconds> <hid steps...>: records while the steps run
rec() { local name=$1 seconds=$2; shift 2
  rm -f "$(data)/Documents/sheet-recording.txt"
  sc notify sheetrecord "$seconds"; hid "$@"
  for _ in $(seq 1 40); do [ -e "$(data)/Documents/sheet-recording.txt" ] && break; sleep 0.5; done
  cp "$(data)/Documents/sheet-recording.txt" "$out/$name.txt"; }
rm -f "$SCENARIO_STDERR"-*.txt
bash tools/bundle-ios.sh --identifier com.maoniva.notebook.scenarios target/aarch64-apple-ios-sim/release/notebook-ios-scenarios /var/tmp/notebook-rust/965/sheet.app >/dev/null
sc install /var/tmp/notebook-rust/965/sheet.app
trap 'sc uninstall; cp "$SCENARIO_STDERR"-app.txt $out/stderr.txt; rm -f "$SCENARIO_STDERR"-*.txt' EXIT
sc keyboards "en_US@sw=QWERTY;hw=Automatic" "emoji@sw=Emoji"
uptime
source "$1"
uptime
