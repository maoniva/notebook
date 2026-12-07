#!/bin/sh
# Runs the measuring build in the iOS simulator on the Mac, driving itself, three times, and holds each run to the
# simulator's two frame budgets: a frame's drawing, the main thread and the graphics card together, and refreshes
# that wanted a frame and got none. The budgets are the entries of xtask/src/speed_budgets.rs that
# `cargo xtask speed-budget` prints; the measuring build's pans of the strip, scrolls and typing are the sections held
# to them, and its test draws are not.
#
# The tool builds notebook-ios-measuring for the simulator, bundles it as
# com.maoniva.notebook.measuring carrying the large generated library as its starter library, and listens for its
# posts on 127.0.0.1. In a simulator livetree leases, each run installs the bundle, launches it with
# NOTEBOOK_MEASURING_STARTS_ITSELF and NOTEBOOK_FRAME_LOG set, waits for the post of the whole pass, holds it and
# uninstalls the bundle, so that each run is a first launch after an install. The posts and each run's frame log stay
# in /var/tmp/notebook-rust/measuring-simulator; the frame log says how many warm-up views were drawn, which the
# arrangement for a first use decides (NOTEBOOK_FIRST_USE, or the kept one). It fails when a run sends no post of the
# whole pass in time, when `tools/measuring-listener.py first-use` cannot read a run's post or frame log, or finds no
# cold open, no frame of the app's or no pan to the notes sidebar in the post, and when a run is over a budget.
# The frame log is written first under ~/Library/Caches/notebook-measuring-simulator, since `simctl launch --stderr`
# cannot write under /var/tmp (docs/machines.md), and the folder is deleted once each log is copied out.
#
# With `later` after the runs, each run is a later launch instead: the bundle is installed once, launched once
# through a whole pass that is not counted, so that Metal keeps what it compiled in the app's container, and each run
# launches it again; it is uninstalled when the script ends, as after any run, so the next run in the same simulator
# installs it afresh. Each run prints a line of what a first use shows (`tools/measuring-listener.py first-use`): the
# warm-up views drawn and the warm-up steps that drew nothing are counted apart.
#
# Run it on the Mac from a checkout's root: `. tools/mac-env.sh && tools/measuring-simulator.sh [runs [later]]`.
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
results_folder=/var/tmp/notebook-rust/measuring-simulator
stderr_folder=$HOME/Library/Caches/notebook-measuring-simulator
measuring_identifier=com.maoniva.notebook.measuring
listener_port=47491
longest_run_seconds=420
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$results_folder"
refuse_protected_data_folder "$stderr_folder"
cd "$repository_root"

if [ "${1:-}" != --in-simulator ]; then
    runs=${1:-3}
    launch=${2:-after-install}
    case "$runs" in
        '' | *[!0-9]*) echo "usage: $0 [runs [later]]" >&2; exit 2 ;;
    esac
    case "$launch" in
        after-install | later) ;;
        *) echo "usage: $0 [runs [later]]" >&2; exit 2 ;;
    esac
    livetree task --medium -- cargo build --locked --release -j 2 -p notebook-test-support -p xtask \
        --bin generate-library --bin xtask
    IPHONEOS_DEPLOYMENT_TARGET=17.0 NOTEBOOK_MEASURING_BUILD="simulator $(git rev-parse --short HEAD 2>/dev/null || echo build)" \
        livetree task --medium -- cargo build --locked --release -j 2 -p notebook-ios-measuring \
        --target aarch64-apple-ios-sim
    large_library=$(target/release/generate-library large --if-missing | tail -n 1)
    rm -rf "$results_folder" "$stderr_folder"
    mkdir -p "$results_folder" "$stderr_folder"
    tools/bundle-ios.sh --identifier "$measuring_identifier" --starter-library "$large_library" \
        target/aarch64-apple-ios-sim/release/notebook-ios-measuring "$results_folder/Measuring.app"
    target/release/xtask speed-budget simulator-frame-drawing >"$results_folder/drawing-budget.txt"
    target/release/xtask speed-budget simulator-refreshes-without-a-frame >"$results_folder/refreshes-budget.txt"
    status=0
    livetree simulator run --platform ios --wait --light -- "$0" --in-simulator "$runs" "$launch" || status=$?
    rm -rf "$results_folder/Measuring.app"
    exit "$status"
fi

runs=$2
launch=$3
udid=${LIVETREE_SIMULATOR_UDID:-$(xcrun simctl list devices booted -j | python3 -I -c 'import json, sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["state"] == "Booted"))')}
drawing_budget=$(cat "$results_folder/drawing-budget.txt")
refreshes_budget=$(cat "$results_folder/refreshes-budget.txt")

python3 -I "$tools_folder/measuring-listener.py" listen 127.0.0.1 "$listener_port" "$results_folder/posts" &
listener=$!
stop() {
    kill "$listener" 2>/dev/null || true
    xcrun simctl uninstall "$udid" "$measuring_identifier" 2>/dev/null || true
}
trap stop EXIT

# Launches the installed bundle into the folder named, waits for the post of its whole pass and copies the frame log
# and the post there; fails when no post came in time.
launch_and_wait() {
    run_folder=$1
    run_name=$(basename "$run_folder")
    mkdir -p "$run_folder"
    posts_before=$(ls "$results_folder/posts" 2>/dev/null | grep -c -- '-itself-whole\.json$' || true)
    environment="SIMCTL_CHILD_NOTEBOOK_MEASURING_STARTS_ITSELF=1 SIMCTL_CHILD_NOTEBOOK_FRAME_LOG=1 \
        SIMCTL_CHILD_NOTEBOOK_MEASURING_LISTENER=127.0.0.1:$listener_port"
    if [ -n "${NOTEBOOK_FIRST_USE:-}" ]; then
        environment="$environment SIMCTL_CHILD_NOTEBOOK_FIRST_USE=$NOTEBOOK_FIRST_USE"
    fi
    env $environment xcrun simctl launch --terminate-running-process --stderr="$stderr_folder/$run_name.txt" \
        "$udid" "$measuring_identifier" >/dev/null
    waited=0
    whole_came=0
    while :; do
        if [ "$(ls "$results_folder/posts" 2>/dev/null | grep -c -- '-itself-whole\.json$' || true)" -gt "$posts_before" ]; then
            whole_came=1
            break
        fi
        if [ "$waited" -ge "$longest_run_seconds" ]; then
            echo "$run_name: no post of the whole pass came within $longest_run_seconds seconds" >&2
            break
        fi
        sleep 5
        waited=$((waited + 5))
    done
    xcrun simctl terminate "$udid" "$measuring_identifier" 2>/dev/null || true
    cp "$stderr_folder/$run_name.txt" "$run_folder/frame-log.txt" 2>/dev/null || true
    if [ "$whole_came" = 1 ]; then
        cp "$(ls "$results_folder"/posts/*-itself-whole.json | tail -n 1)" "$run_folder/whole.json"
    fi
    [ "$whole_came" = 1 ]
}

over=0
if [ "$launch" = later ]; then
    xcrun simctl install "$udid" "$results_folder/Measuring.app"
    launch_and_wait "$results_folder/launch-before-the-runs" || over=1
fi
run=1
while [ "$run" -le "$runs" ]; do
    run_folder=$results_folder/run-$run
    if [ "$launch" = after-install ]; then
        xcrun simctl install "$udid" "$results_folder/Measuring.app"
    fi
    if launch_and_wait "$run_folder"; then
        if first_use=$(python3 -I "$tools_folder/measuring-listener.py" first-use "$run_folder/whole.json" \
            "$run_folder/frame-log.txt"); then
            echo "run $run: $first_use"
        else
            over=1
        fi
        python3 -I "$tools_folder/measuring-listener.py" hold "$run_folder/whole.json" "$drawing_budget" \
            "$refreshes_budget" || over=1
    else
        over=1
    fi
    if [ "$launch" = after-install ]; then
        xcrun simctl uninstall "$udid" "$measuring_identifier"
    fi
    run=$((run + 1))
done
rm -rf "$stderr_folder"
exit "$over"
