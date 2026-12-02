#!/bin/sh
# Runs scripts against the real program under virtual X screens, through the script driver, which gives the host each
# step's input where the platform's events arrive and saves every frame the host presents. Several scripts run at
# once, each on a virtual X screen of its own, longest first by the frame log of their last run. Each script's
# frames, frame log and report go to its own folder, and the frames of a script that passes are removed. A script
# that runs under another platform's host abilities is not run. Run it through `livetree task drive`, with script
# names after `--`. DRIVE_SCRIPTS_AT_ONCE sets how many run at once, a third of the processors unless set.
#
# Usage: tools/drive-linux.sh [script-name ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/worktree-scratch-folder.sh"
scripts_folder="$repository_root/crates/notebook-test-support/scripts"
output_root=$worktree_scratch_folder/driven
screen_size=1600x1200
scripts_at_once=${DRIVE_SCRIPTS_AT_ONCE:-$(( $(nproc) / 3 ))}
[ "$scripts_at_once" -ge 1 ] || scripts_at_once=1

cd "$repository_root"
cargo build --locked -p notebook-script-driver --bin notebook-script-driver

if [ "$#" -eq 0 ]; then
    set -- $(ls "$scripts_folder" | sed -n 's/\.script$//p')
fi

longest_first=$(
    for name in "$@"; do
        echo "$(stat -c %s "$output_root/$name/frame-log.txt" 2>/dev/null || echo 0) $name"
    done | sort -k1,1nr -k2,2 | cut -d' ' -f2
)

mkdir -p "$output_root"
run_folder=$(mktemp -d "$output_root/.run-XXXXXX")
stop_workers() {
    for pid_file in "$run_folder"/xvfb-*.pid; do
        [ -f "$pid_file" ] && kill "$(cat "$pid_file")" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$run_folder"
}
trap stop_workers EXIT INT TERM

start_xvfb() {
    worker=$1
    display_number_file="$run_folder/display-$worker"
    Xvfb -displayfd 3 -screen 0 "${screen_size}x24" -nolisten tcp 3>"$display_number_file" \
        >/dev/null 2>"$output_root/xvfb-$worker.log" &
    echo $! >"$run_folder/xvfb-$worker.pid"
    waited=0
    while [ ! -s "$display_number_file" ]; do
        sleep 0.1
        waited=$((waited + 1))
        [ "$waited" -lt 100 ] || { echo "Xvfb did not start" >&2; return 1; }
    done
    echo ":$(cat "$display_number_file")"
}

run_worker() {
    worker=$1
    shift
    display=$(start_xvfb "$worker")
    for name in "$@"; do
        mkdir "$run_folder/taken-$name" 2>/dev/null || continue
        output_folder="$output_root/$name"
        rm -rf "$output_folder"
        status=0
        env -u WAYLAND_DISPLAY DISPLAY="$display" \
            target/debug/notebook-script-driver "$scripts_folder/$name.script" "$output_folder" || status=$?
        echo "$status" >"$run_folder/taken-$name/status"
    done
}

worker=1
while [ "$worker" -le "$scripts_at_once" ]; do
    run_worker "$worker" $longest_first &
    worker=$((worker + 1))
done
wait

passed=0
failed=0
not_run=0
for name in "$@"; do
    status=$(cat "$run_folder/taken-$name/status" 2>/dev/null || echo "no status")
    case "$status" in
        0) passed=$((passed + 1)) ;;
        3) not_run=$((not_run + 1)) ;;
        *) failed=$((failed + 1)) ;;
    esac
done

echo "Scripts passed: $passed, failed: $failed, not run on this host: $not_run"
[ "$failed" -eq 0 ] && [ "$passed" -gt 0 ]
