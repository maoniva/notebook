#!/bin/bash
# Taps misspelled words of an opened note in the app, one tap from a caret elsewhere and then a second, with the text
# view refusing the actions named after the library, and asks UITextChecker the questions of ios-checker.m.
# Used as underlines.sh is: taps.sh <bundle> <library> [refused action,...]
set -u
here="$(cd "$(dirname "$0")" && pwd)"
scenarios="$here/../../../tools/ios-scenarios"
export SCENARIO_LIBRARY="$2" SCENARIO_NOTE="$here/note.txt"
export SCENARIO_RESULTS="${SCENARIO_RESULTS:-/var/tmp/notebook-rust/spelling/results}"
export SCENARIO_STDERR="$HOME/Library/Caches/notebook-spelling"
source "$scenarios/env.sh"
mkdir -p "$SCENARIO_RESULTS"
xcrun --sdk iphonesimulator clang -fobjc-arc -target arm64-apple-ios17.0-simulator -framework UIKit \
  -framework QuartzCore "$here/ios-checker.m" -o "$SCENARIO_RESULTS/ios-checker"
xcrun simctl spawn "$SCENARIO_UDID" "$SCENARIO_RESULTS/ios-checker" | tee "$SCENARIO_RESULTS/ios-checker.txt"
bash "$scenarios/scenario.sh" install "$1"
trap 'bash "$scenarios/scenario.sh" uninstall; rm -f "$SCENARIO_STDERR"-*.txt' EXIT
for refused in none ${3:-}; do
  export SIMCTL_CHILD_NOTEBOOK_TRY_REFUSE="$refused"
  rm -f "$SCENARIO_STDERR"-*.txt
  name="taps-$(echo "$refused" | tr -dc a-zA-Z)"
  SCENARIO_MODES=app bash "$scenarios/run-scenario.sh" "$name" at:20:tap sleep:2 at:142:tap sleep:2 shot:one-tap \
    at:142:tap sleep:2 shot:two-taps at:90:tap sleep:2 at:90:tap sleep:2 shot:right-word
  cp "$SCENARIO_STDERR-app.txt" "$SCENARIO_RESULTS/$name/app-calls.txt"
done
