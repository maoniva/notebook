#!/bin/sh
# Runs scripts against the real program under a virtual X screen of its own, through the script driver, which gives
# the host each step's input where the platform's events arrive and saves every frame the host presents. Each
# script's frames, frame log and report go to its own folder, and the frames of a script that passes are removed. A script that runs under another platform's host
# abilities is not run. Run it through `livetree task drive`, with script names after `--`.
#
# Usage: tools/drive-linux.sh [script-name ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
scripts_folder="$repository_root/crates/notebook-test-support/scripts"
output_root=/var/tmp/notebook-rust/driven
screen_size=1600x1200

cd "$repository_root"
cargo build --locked -p notebook-script-driver --bin notebook-script-driver

if [ "$#" -eq 0 ]; then
    set -- $(ls "$scripts_folder" | sed -n 's/\.script$//p')
fi

mkdir -p "$output_root"
display_number_file=$(mktemp "$output_root/display-number.XXXXXX")
xvfb_pid=""
stop_xvfb() {
    [ -n "$xvfb_pid" ] && kill "$xvfb_pid" 2>/dev/null || true
    wait 2>/dev/null || true
    rm -f "$display_number_file"
}
trap stop_xvfb EXIT INT TERM

Xvfb -displayfd 3 -screen 0 "${screen_size}x24" -nolisten tcp 3>"$display_number_file" 2>"$output_root/xvfb.log" &
xvfb_pid=$!
waited=0
while [ ! -s "$display_number_file" ]; do
    sleep 0.1
    waited=$((waited + 1))
    [ "$waited" -lt 100 ] || { echo "Xvfb did not start" >&2; exit 1; }
done
display=":$(cat "$display_number_file")"

passed=0
failed=0
not_run=0
for name in "$@"; do
    output_folder="$output_root/$name"
    rm -rf "$output_folder"
    status=0
    env -u WAYLAND_DISPLAY DISPLAY="$display" \
        target/debug/notebook-script-driver "$scripts_folder/$name.script" "$output_folder" || status=$?
    case "$status" in
        0) passed=$((passed + 1)) ;;
        3) not_run=$((not_run + 1)) ;;
        *) failed=$((failed + 1)) ;;
    esac
done

echo "Scripts passed: $passed, failed: $failed, not run on this host: $not_run"
[ "$failed" -eq 0 ] && [ "$passed" -gt 0 ]
