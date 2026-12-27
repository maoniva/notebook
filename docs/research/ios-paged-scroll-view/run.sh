#!/bin/bash
# Makes each of swipes.sh's swipes in the paging probe in the leased simulator, and keeps what the probe wrote as
# <name>/<swipe>-<run>.txt beside it: run.sh <name> <runs of each>. Run it on the Mac from a checkout, after build.sh:
#   livetree simulator run --light --wait -- bash docs/research/ios-paged-scroll-view/run.sh <folder> <runs>
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
scenarios="$here/../../../tools/ios-scenarios"
id=com.maoniva.notebook.paged-scroll-view-probe
out=$1
runs=$2
mkdir -p "$out"
source "$scenarios/env.sh"
source "$here/swipes.sh"
udid=$SCENARIO_UDID
idb connect "$udid" >/dev/null
xcrun simctl install "$udid" "$out/PagingProbe.app"
xcrun simctl launch "$udid" $id
sleep 3
log="$(xcrun simctl get_app_container "$udid" $id data)/Documents/paging.txt"
for run in $(seq "$runs"); do
  for name in $swipe_names; do
    lines=$(wc -l < "$log")
    bash "$scenarios/hid.sh" "$(swipe_drag "$name" 500 left)" wait:3
    tail -n +$((lines + 1)) "$log" > "$out/$name-$run.txt"
  done
done
xcrun simctl uninstall "$udid" $id
echo done
