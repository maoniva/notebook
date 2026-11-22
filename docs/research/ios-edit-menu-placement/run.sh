#!/bin/bash
# Runs the placement probe in the leased simulator: makes each selection, taps it with idb as a person does, and
# keeps a dump and a screenshot of each with the menu showing. run.sh <name> <case>... writes <name>/ beside the probe, where a case is word-<line>,
# lines-<first line>, or caret-<line>. Run it
# on the Mac with hid.sh and env.sh from tools/ios-scenarios beside it, hid.sh sourcing that env.sh:
#   livetree simulator run --light --wait -- bash run.sh <name> word-12 lines-11 caret-12 word-1 word-4 lines-1
set -u
work=/var/tmp/notebook-rust/ios-edit-menu-placement
id=com.avinoam.notebook-rust.edit-menu-placement-probe
out=$work/$1
shift
mkdir -p "$out"
source "$work/env.sh"
udid=$SCENARIO_UDID
idb connect "$udid" >/dev/null
xcrun simctl install "$udid" $work/PlacementProbe.app
env ${PROBE_FONT_SIZE:+SIMCTL_CHILD_PROBE_FONT_SIZE=$PROBE_FONT_SIZE} xcrun simctl launch "$udid" $id
sleep 2
documents="$(xcrun simctl get_app_container "$udid" $id data)/Documents"
command() { printf '%s' "$1" > "$documents/command.txt"; sleep 0.6; }
# Each line holds "Line NN holds plain words": 26 characters with its line break, "plain" 14 in. The text starts at
# 62, below the status bar, and does not scroll; a line is about 24.3 tall.
line() { echo $(( ($1 - 1) * 26 + $2 )); }
keep() {
  sleep 1.5
  command "dump $1"
  xcrun simctl io "$udid" screenshot "$out/$1.png" >/dev/null 2>&1
  cp "$documents/$1.txt" "$out/"
}
dismiss() { bash "$work/hid.sh" "tap:390,420"; sleep 1; }
# A range selected by the probe, then a tap on it, which shows the menu.
selected() {
  command "select $2 $3"
  bash "$work/hid.sh" "tap:$(cat "$documents/point.txt")"
  keep "$1"
  dismiss
}
# A caret placed by a tap, then a tap on it in place, which shows the menu.
caret() {
  command "select $2 0"
  bash "$work/hid.sh" "tap:$(cat "$documents/point.txt")"
  sleep 1
  command locate
  bash "$work/hid.sh" "tap:$(cat "$documents/point.txt")"
  keep "$1"
  command locate
  bash "$work/hid.sh" "tap:$(cat "$documents/point.txt")"
  keep "$1-again"
  dismiss
}
# A word selected by a double tap on it, as a person selects one.
double_tapped() {
  command "select $2 5"
  point="$(cat "$documents/point.txt")"
  dismiss
  bash "$work/hid.sh" "dtap:$point"
  keep "$1"
  dismiss
}
for n in "$@"; do
  case $n in
    word-*) double_tapped "double-tap-line-${n#word-}" "$(line "${n#word-}" 14)" ;;
    caret-*) caret "caret-line-${n#caret-}" "$(line "${n#caret-}" 16)" ;;
    lines-*) from=${n#lines-}; selected "lines-$from-to-$((from + 2))" "$(line "$from" 14)" 51 ;;
  esac
done
xcrun simctl uninstall "$udid" $id
echo done
