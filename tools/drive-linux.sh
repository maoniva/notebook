#!/bin/sh
# Runs scripts against the real program under virtual X screens, through the script driver, which gives the host each
# step's input where the platform's events arrive and saves every frame the host presents. Several scripts run at
# once, each on a virtual X screen of its own, longest first by the frame log of their last run. A screen keeps
# running when a script's window closes (-noreset): one that resets can refuse the next script's. Each run writes to a
# folder of its own, /var/tmp/notebook-rust/worktrees/<checkout>/driven/<time>-<process>/, with the screens' logs and a folder for each
# script, which holds its frames, frame log and report; the frames of a script that passes are removed. A script
# that runs under another platform's host abilities is not run, nor one with a step only the test host takes, such as
# input no driven window passes (a mouse's leave of the window or a finger's touch), nor one on a page of the kit's
# controls, nor one of several devices. Each script that is not run says why in its scene, and the run fails naming any
# that does not, so a change that quietly stops scripts from running on the real program fails it. Run it through `livetree task drive`, with script names after `--`.
# DRIVE_SCRIPTS_AT_ONCE sets how many run at once, a third of the processors unless set. A run ends with the time each
# script took, slowest first, in script-times.txt of its folder, and prints the slowest 20. Each generated library
# any script names is made once, in the run's generated-libraries/, and each script runs on a copy of it.
#
# With --check-scenes it runs no script: it fails naming each that a full run would not run and whose scene does not
# say why, for tools/precheck.sh.
#
# Usage: tools/drive-linux.sh [script-name ...]
#        tools/drive-linux.sh --check-scenes
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
scripts_folder="$repository_root/crates/notebook-test-support/scripts"

places_of() {
    for name in "$@"; do
        echo "$scripts_folder/$name.script"
    done | xargs target/debug/notebook-script-driver places
}

every_skipped_script_says_why() {
    unsaid=$(printf '%s\n' "$1" | sed -n "s|^scene-does-not-say $scripts_folder/||p")
    [ -n "$unsaid" ] || return 0
    printf '%s\n' "$unsaid" | while IFS= read -r script_and_why; do
        echo "error: $script_and_why. Linux does not run it, and its scene does not say so: give the scene the line" \
            "\"test host only\" if no real window can run it, or make it run again" >&2
    done
    return 1
}

if [ "${1:-}" = --check-scenes ]; then
    cd "$repository_root"
    cargo build --locked -p notebook-script-driver --bin notebook-script-driver
    every_script_read=true
    places=$(places_of $(ls "$scripts_folder" | sed -n 's/\.script$//p')) || every_script_read=false
    echo "Scripts this host runs: $(printf '%s\n' "$places" | grep -c '^driven ' || true)"
    every_skipped_script_says_why "$places" && [ "$every_script_read" = true ]
    exit
fi

. "$repository_root/tools/task-run-linux.sh"
screen_size=1600x1200
scripts_at_once=${DRIVE_SCRIPTS_AT_ONCE:-$(( $(nproc) / 3 ))}
[ "$scripts_at_once" -ge 1 ] || scripts_at_once=1

cd "$repository_root"
cargo build --locked -p notebook-script-driver -p notebook-test-support --bin notebook-script-driver \
    --bin generate-library

if [ "$#" -eq 0 ]; then
    set -- $(ls "$scripts_folder" | sed -n 's/\.script$//p')
fi

places=$(places_of "$@") || true
run_folder=$(new_run_folder driven)
earlier_runs=$(ls -dt "$TASK_RUNS_ROOT"/driven/*/ 2>/dev/null | grep -vxF "$run_folder/" || true)
last_frame_log_size() {
    for earlier_run in $earlier_runs; do
        if size=$(stat -c %s "$earlier_run$1/frame-log.txt" 2>/dev/null); then
            echo "$size"
            return
        fi
    done
    echo 0
}
longest_first=$(
    for name in "$@"; do
        echo "$(last_frame_log_size "$name") $name"
    done | sort -k1,1nr -k2,2 | cut -d' ' -f2
)

generated_libraries_folder="$run_folder/generated-libraries"
generating=
for recipe in $(sed -n 's/^library \([a-z]*\)$/\1/p' "$scripts_folder"/*.script | sort -u | grep -vx empty); do
    target/debug/generate-library "$recipe" --path "$generated_libraries_folder/$recipe.sqlite" >/dev/null &
    generating="$generating $!"
done
for pid in $generating; do
    wait "$pid"
done

workers_folder="$run_folder/workers"
mkdir "$workers_folder"
stop_workers() {
    for pid_file in "$workers_folder"/xvfb-*.pid; do
        [ -f "$pid_file" ] && kill "$(cat "$pid_file")" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$workers_folder"
}
trap stop_workers EXIT INT TERM

start_xvfb() {
    worker=$1
    display_number_file="$workers_folder/display-$worker"
    Xvfb -displayfd 3 -screen 0 "${screen_size}x24" -nolisten tcp -noreset 3>"$display_number_file" \
        >/dev/null 2>"$run_folder/xvfb-$worker.log" &
    echo $! >"$workers_folder/xvfb-$worker.pid"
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
        mkdir "$workers_folder/taken-$name" 2>/dev/null || continue
        output_folder="$run_folder/$name"
        status=0
        started=$(date +%s%N)
        env -u WAYLAND_DISPLAY DISPLAY="$display" NOTEBOOK_DRAWN_IMAGES_FOLDER="$run_folder/drawn-images" \
            NOTEBOOK_GENERATED_LIBRARIES_FOLDER="$generated_libraries_folder" \
            target/debug/notebook-script-driver "$scripts_folder/$name.script" "$output_folder" || status=$?
        echo "$status" >"$workers_folder/taken-$name/status"
        echo "$(( ($(date +%s%N) - started) / 1000000 ))" >"$workers_folder/taken-$name/milliseconds"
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
not_run_on_several_devices=0
every_skip_said=true
every_skipped_script_says_why "$places" || every_skip_said=false
for name in "$@"; do
    status=$(cat "$workers_folder/taken-$name/status" 2>/dev/null || echo "no status")
    case "$status" in
        0) passed=$((passed + 1)) ;;
        3) not_run=$((not_run + 1)) ;;
        4) not_run_on_several_devices=$((not_run_on_several_devices + 1)) ;;
        *) failed=$((failed + 1)) ;;
    esac
    if { [ "$status" = 3 ] || [ "$status" = 4 ]; } &&
        printf '%s\n' "$places" | grep -qxF "driven $scripts_folder/$name.script"; then
        echo "error: $name.script did not run, though its scene says that Linux runs it: see the run's output" >&2
        every_skip_said=false
    fi
done

echo "Scripts passed: $passed, failed: $failed, not run on this host: $not_run," \
    "not run because they are of several devices: $not_run_on_several_devices"
echo "Frame logs and reports: $run_folder"
for name in "$@"; do
    milliseconds=$(cat "$workers_folder/taken-$name/milliseconds" 2>/dev/null) || continue
    printf '%d.%03d s %s\n' $((milliseconds / 1000)) $((milliseconds % 1000)) "$name"
done | sort -k1,1nr >"$run_folder/script-times.txt"
echo "The slowest scripts, of all in $run_folder/script-times.txt:"
head -n 20 "$run_folder/script-times.txt"
[ "$failed" -eq 0 ] && [ "$passed" -gt 0 ] && [ "$every_skip_said" = true ]
