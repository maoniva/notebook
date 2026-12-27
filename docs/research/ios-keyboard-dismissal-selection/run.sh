#!/bin/bash
# Lowers the keyboard over the dismissal probe's selection in the leased simulator, as a person does, and keeps the
# probe's log and screenshots as <folder>/<mode>-<case>-<selection>*: run.sh <folder> <interactive | onDrag> <case>...
# The selection is a caret, a word selected with no menu, or a word double tapped, which shows its menu. A case is wholly (dragged off the bottom of the screen), part-back (half way down, and up again before the finger
# lifts), part-let-go (half way down, let go while moving up) or resign (the program takes first responder away). After
# each, the text is tapped once, to see what a tap does then. Run it on the Mac from a checkout, after build.sh:
#   livetree simulator run --light --wait -- bash docs/research/ios-keyboard-dismissal-selection/run.sh <folder> \
#     interactive wholly part-back part-let-go resign
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
scenarios="$here/../../../tools/ios-scenarios"
id=com.maoniva.notebook.keyboard-dismissal-probe
out=$1
mode=$2
shift 2
source "$scenarios/env.sh"
udid=$SCENARIO_UDID
idb connect "$udid" >/dev/null
xcrun simctl install "$udid" "$out/DismissalProbe.app"
hid() { bash "$scenarios/hid.sh" "$@"; }
command() { printf '%s' "$1" > "$documents/command.txt"; sleep 0.8; }
shot() { xcrun simctl io "$udid" screenshot "$out/$name-$1.png" >/dev/null 2>&1; }
# Each line holds "Line NN holds plain words": 26 characters with its line break, "plain" 14 in.
word=$((7 * 26 + 14))
for case in "$@"; do
  for selection in caret range range-menu; do
    name="$mode-$case-$selection"
    SIMCTL_CHILD_PROBE_DISMISS=$mode xcrun simctl launch --terminate-running-process "$udid" $id >/dev/null
    sleep 2
    documents="$(xcrun simctl get_app_container "$udid" $id data)/Documents"
    command "caret $word"
    hid maybe:Continue
    command "caret $word"
    point="$(cat "$documents/point.txt")"
    case $selection in
      range) command "range $word 5"; sleep 1 ;;
      range-menu) hid "dtap:$point" wait:1.5 ;;
    esac
    shot before
    command "mark $case"
    case $case in
      wholly) hid "drag:0.05,0.6,0,330,400,330,860" wait:1.5 ;;
      part-back) hid "drag:0.05,1.2,0.2,330,400,330,680,330,420" wait:1.5 ;;
      part-let-go) hid "drag:0.05,1.0,0,330,400,330,700,330,660" wait:1.5 ;;
      resign) command resign ;;
    esac
    shot after
    command "mark tap"
    hid "tap:120,300" wait:1.5
    shot tapped
    cp "$documents/log.txt" "$out/$name.txt"
  done
done
xcrun simctl uninstall "$udid" $id
echo done
