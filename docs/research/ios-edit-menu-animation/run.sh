#!/bin/bash
# Runs the edit menu probe in the leased simulator and copies its log out: run.sh <name>, which writes log-<name>.txt
# beside the probe. Run it on the Mac with: livetree simulator run --light --wait -- bash run.sh <name>
set -u
work=/var/tmp/notebook-rust/ios-edit-menu-animation
id=com.avinoam.notebook-rust.edit-menu-probe
udid=${LIVETREE_SIMULATOR_UDID:-$(xcrun simctl list devices booted -j | python3 -I -c 'import json,sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["state"]=="Booted"))')}
xcrun simctl install "$udid" $work/EditMenuProbe.app
xcrun simctl launch "$udid" $id
sleep 14
cp "$(xcrun simctl get_app_container "$udid" $id data)/Documents/log.txt" $work/log-$1.txt
xcrun simctl uninstall "$udid" $id
echo done
