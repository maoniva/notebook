#!/bin/sh
# Times in the iOS simulator on the Mac the scenarios of frame layers the measuring build runs, all but a sidebar
# sliding, three times with the kinds of layer named on and three times with them off, in turn, and prints the table
# `cargo xtask layer-scenarios --posts` writes of them.
#
# It builds notebook-ios-measuring for the simulator with the feature layer-switches (docs/architecture.md, rule 31),
# bundles it as com.maoniva.notebook.measuring carrying the large generated library, and listens for its posts on
# 127.0.0.1. In one simulator livetree leases, each run installs the bundle, launches it with the switches, waits for the
# post of the whole pass and uninstalls it. It prints the Mac's load average before and after each run, since livetree
# grants no quiet lease there: take the runs again when another ticket's work ran beside one.
#
# The posts, <on or off>-<n>.json, each run's frame log beside its post and table.md stay in
# /var/tmp/notebook-rust/layer-scenarios-simulator/<the kinds>. The frame log is written first under
# ~/Library/Caches/notebook-layer-scenarios-simulator, since `simctl launch --stderr` cannot write under /var/tmp
# (docs/machines.md), and that folder is deleted when the runs end.
#
# Run it on the Mac from a checkout's root, at the top level:
# `. tools/mac-env.sh && tools/layer-scenarios-simulator.sh <kind>[,<kind>...]`.
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
measuring_identifier=com.maoniva.notebook.measuring
listener_port=47492
longest_run_seconds=300
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
cd "$repository_root"

in_simulator=no
if [ "${1:-}" = --in-simulator ]; then
    in_simulator=yes
    shift
fi
kinds=${1:-}
case "$kinds" in
    '' | *[!a-z,-]* | -*) echo "usage: $0 <kind>[,<kind>...]" >&2; exit 2 ;;
esac
results_folder=/var/tmp/notebook-rust/layer-scenarios-simulator/$(echo "$kinds" | tr , +)
stderr_folder=$HOME/Library/Caches/notebook-layer-scenarios-simulator
refuse_protected_data_folder "$results_folder"
refuse_protected_data_folder "$stderr_folder"

if [ "$in_simulator" = no ]; then
    livetree task --medium -- cargo build --locked --release -j 2 -p notebook-test-support -p xtask \
        --bin generate-library --bin xtask
    IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --medium -- cargo build --locked --release -j 2 \
        -p notebook-ios-measuring --features layer-switches --target aarch64-apple-ios-sim
    large_library=$(target/release/generate-library large --if-missing | tail -n 1)
    rm -rf "$results_folder" "$stderr_folder"
    mkdir -p "$results_folder" "$stderr_folder"
    tools/bundle-ios.sh --identifier "$measuring_identifier" --starter-library "$large_library" \
        target/aarch64-apple-ios-sim/release/notebook-ios-measuring "$results_folder/Measuring.app"
    status=0
    livetree simulator run --platform ios --wait --light -- "$0" --in-simulator "$kinds" || status=$?
    rm -rf "$results_folder/Measuring.app" "$stderr_folder"
    [ "$status" = 0 ] || exit "$status"
    exec target/release/xtask layer-scenarios --posts "$results_folder"
fi

udid=${LIVETREE_SIMULATOR_UDID:-$(xcrun simctl list devices booted -j | python3 -I -c 'import json, sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["state"] == "Booted"))')}

python3 -I "$tools_folder/measuring-listener.py" listen 127.0.0.1 "$listener_port" "$results_folder/posts" &
listener=$!
stop() {
    kill "$listener" 2>/dev/null || true
    xcrun simctl uninstall "$udid" "$measuring_identifier" 2>/dev/null || true
}
trap stop EXIT

# Waits up to three minutes for the Mac to settle, as after the simulator's start.
wait_for_the_mac_to_settle() {
    waited=0
    while [ "$waited" -lt 180 ] && sysctl -n vm.loadavg | awk '{ exit !($2 > 4) }'; do
        sleep 10
        waited=$((waited + 10))
    done
}

whole_post() {
    ls "$results_folder"/posts/*-itself-whole.json 2>/dev/null | tail -n 1
}

# Makes the run named, <on or off>-<n>, with the switch given, and keeps its post and its frame log.
take_run() {
    run_name=$1
    switch=$2
    rm -rf "$results_folder/posts"
    mkdir -p "$results_folder/posts"
    xcrun simctl install "$udid" "$results_folder/Measuring.app"
    wait_for_the_mac_to_settle
    echo "$run_name: load average before $(sysctl -n vm.loadavg)"
    env SIMCTL_CHILD_NOTEBOOK_MEASURING_STARTS_ITSELF=1 SIMCTL_CHILD_NOTEBOOK_MEASURING_LAYER_SCENARIOS=1 \
        SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1 \
        SIMCTL_CHILD_NOTEBOOK_MEASURING_LISTENER=127.0.0.1:$listener_port \
        xcrun simctl launch --terminate-running-process --stderr="$stderr_folder/$run_name.txt" \
        "$udid" "$measuring_identifier" "$switch" "$kinds" >/dev/null
    waited=0
    while [ -z "$(whole_post)" ] && [ "$waited" -lt "$longest_run_seconds" ]; do
        sleep 5
        waited=$((waited + 5))
    done
    echo "$run_name: load average after $(sysctl -n vm.loadavg)"
    xcrun simctl terminate "$udid" "$measuring_identifier" 2>/dev/null || true
    cp "$stderr_folder/$run_name.txt" "$results_folder/$run_name-frame-log.txt" 2>/dev/null || true
    xcrun simctl uninstall "$udid" "$measuring_identifier"
    if [ -z "$(whole_post)" ]; then
        echo "$run_name: no post of the whole pass came within $longest_run_seconds seconds" >&2
        return 1
    fi
    cp "$(whole_post)" "$results_folder/$run_name.json"
}

for number in 1 2 3; do
    take_run "on-$number" --layers-on
    take_run "off-$number" --layers-off
done
rm -rf "$results_folder/posts"
