#!/bin/bash
# Turns iOS's Check Spelling switch off in the Settings app of the leased simulator, shows which preference it wrote,
# types a misspelled word in UITextView and taps one in the app, and turns the switch on again. Used as underlines.sh
# is: switch.sh <bundle> <library>
set -u
here="$(cd "$(dirname "$0")" && pwd)"
scenarios="$here/../../../tools/ios-scenarios"
export SCENARIO_LIBRARY="$2" SCENARIO_NOTE="$here/note.txt"
export SCENARIO_RESULTS="${SCENARIO_RESULTS:-/var/tmp/notebook-rust/spelling/results}"
source "$scenarios/env.sh"
preferences="$HOME/Library/Developer/CoreSimulator/Devices/$SCENARIO_UDID/data/Library/Preferences"
state() { for file in "$preferences"/*eyboard*.plist "$preferences"/com.apple.Preferences.plist "$preferences"/.GlobalPreferences.plist; do echo "# $(basename "$file")"; plutil -p "$file"; done 2>/dev/null; }
row() {
  for try in 1 2 3 4 5; do
    place="$(idb ui describe-all --udid "$SCENARIO_UDID" --json | python3 -I -c '
import json, sys
for e in json.load(sys.stdin):
    frame = e["frame"]
    if (e.get("AXLabel") or "") == sys.argv[1] and 100 < frame["y"] < 760:
        print("%.0f,%.0f" % (frame["x"] + frame["width"] - 32, frame["y"] + frame["height"] / 2))
        break' "$1")"
    [ -n "$place" ] && break
    bash "$scenarios/hid.sh" drag:0.1,0.5,0.3,200,700,200,400
    sleep 1
  done
  [ -n "$place" ] || { echo "no $1 row"; return 1; }
  bash "$scenarios/hid.sh" "tap:$place"
  sleep 2
}
check_spelling_state() {
  value="$(xcrun simctl spawn "$SCENARIO_UDID" defaults read com.apple.keyboard.preferences \
    KeyboardCheckSpelling 2>/dev/null)"
  [ "${value:-1}" = 1 ] && echo on || echo off
}
set_check_spelling() {
  [ "$(check_spelling_state)" = "$1" ] && return
  xcrun simctl terminate "$SCENARIO_UDID" com.apple.Preferences 2>/dev/null
  xcrun simctl launch "$SCENARIO_UDID" com.apple.Preferences >/dev/null
  sleep 3
  row General && row Keyboard && row "Check Spelling" || return 1
  xcrun simctl io "$SCENARIO_UDID" screenshot "$SCENARIO_RESULTS/settings-$1.png" >/dev/null 2>&1
  [ "$(check_spelling_state)" = "$1" ] || { echo "Check Spelling is not $1"; return 1; }
}
idb connect "$SCENARIO_UDID" >/dev/null
bash "$scenarios/scenario.sh" install "$1"
trap 'set_check_spelling on; bash "$scenarios/scenario.sh" uninstall' EXIT
before="$(state)"
set_check_spelling off || exit 1
diff <(echo "$before") <(state)
export SIMCTL_CHILD_NOTEBOOK_TRY_CORRECT=no
SCENARIO_MODES="ref app" bash "$scenarios/run-scenario.sh" switch-off at:20:tap sleep:2 at:142:tap sleep:2 shot:one-tap \
  select:221 "soft: recieve " sleep:2 shot:typed
set_check_spelling on
diff <(echo "$before") <(state)
