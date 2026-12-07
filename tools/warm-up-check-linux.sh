#!/bin/sh
# Checks that the warm-up leaves the graphics card no program to compile while the program is used: drives the scripts
# against the real program under virtual X screens, through tools/drive-linux.sh, with NOTEBOOK_WARM_UP_CHECK set, so
# that each driven window warms up with the app's views once its first frame is presented, as the warm-up arrangement
# does, and names in its frame log each program the graphics card compiles. The renderer then reads no kept pipelines
# from any folder, as after an install with the cache folder emptied, so every program it needs it compiles. Each
# script waits for the warm-up to end before its first step, since the driven window warms up within the frame it
# presents first. The check fails naming each script and program compiled after the warm-up ended, naming each
# script whose frame log does not name its programs, when no frame log names its programs, or when the drive fails.
# Run it through `livetree task warm-up-check`, with script names after
# `--` for some of the scripts. Each program is named as new, when the warm-up compiled no program of its key, or as
# built again, when Ganesh built one of its key before for another clip, batch or render pass. The renderer keeps each
# program it compiles in memory, so a build again of one usually reads it there instead of compiling: the check counts
# those, which only make a pipeline, and reports the most programs and bytes kept in memory over the scripts.
#
# Usage: tools/warm-up-check-linux.sh [script-name ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repository_root"

drive_output=$(mktemp)
trap 'rm -f "$drive_output"' EXIT INT TERM
drive_status=0
NOTEBOOK_WARM_UP_CHECK=1 tools/drive-linux.sh "$@" >"$drive_output" || drive_status=$?
cat "$drive_output"
run_folder=$(sed -n 's/^Frame logs and reports: //p' "$drive_output")
if [ -z "$run_folder" ] || [ ! -d "$run_folder" ]; then
    echo "warm-up check: the drive wrote no run folder" >&2
    exit 1
fi

named_logs=0
unnamed_logs=0
compiled_after=0
built_from_memory_after=0
most_kept=0
most_bytes=0
for frame_log in "$run_folder"/*/frame-log.txt; do
    [ -f "$frame_log" ] || continue
    script=$(basename "$(dirname "$frame_log")")
    if ! grep -q 'compiled programs named' "$frame_log"; then
        echo "warm-up check: $script: its frame log does not name the programs it compiled" >&2
        unnamed_logs=$((unnamed_logs + 1))
        continue
    fi
    named_logs=$((named_logs + 1))
    if ! grep -q 'warm-up ended' "$frame_log"; then
        echo "warm-up check: $script: the warm-up never ended" >&2
        compiled_after=$((compiled_after + 1))
        continue
    fi
    programs=$(awk -v script="$script" '
        /^warm-up ended/ { ended = 1 }
        /^program compiled/ {
            match($0, /name="[^"]*"/); name = substr($0, RSTART + 6, RLENGTH - 7)
            match($0, /key=[0-9a-f]+/); key = substr($0, RSTART + 4, RLENGTH - 4)
            if (!ended) { readied[key] = 1; next }
            if (key in readied) { print script ": built again for another clip, batch or render pass: " name }
            else { print script ": compiled after the warm-up, which never readied it: " name }
        }' "$frame_log" | sort -u)
    in_memory=$(awk '
        /^warm-up ended/ { ended = 1 }
        /^programs built from memory/ {
            match($0, /count=[0-9]+/); count = substr($0, RSTART + 6, RLENGTH - 6)
            match($0, /kept=[0-9]+/); kept = substr($0, RSTART + 5, RLENGTH - 5)
            match($0, /bytes=[0-9]+/); bytes = substr($0, RSTART + 6, RLENGTH - 6)
            if (ended) { after += count }
        }
        END { print after + 0, kept + 0, bytes + 0 }' "$frame_log")
    set -- $in_memory
    built_from_memory_after=$((built_from_memory_after + $1))
    [ "$2" -gt "$most_kept" ] && most_kept=$2
    [ "$3" -gt "$most_bytes" ] && most_bytes=$3
    if [ -n "$programs" ]; then
        echo "$programs" | sed 's/^/warm-up check: /' >&2
        compiled_after=$((compiled_after + 1))
    fi
done

echo "Frame logs naming their programs: $named_logs; not naming them: $unnamed_logs; scripts that compiled a program after the warm-up: $compiled_after"
echo "Programs built again from memory after the warm-up: $built_from_memory_after; most kept in memory in one script: $most_kept programs, $most_bytes bytes"
if [ "$named_logs" -eq 0 ]; then
    echo "warm-up check: no frame log names the programs it compiled" >&2
    exit 1
fi
[ "$compiled_after" -eq 0 ] && [ "$unnamed_logs" -eq 0 ] && [ "$drive_status" -eq 0 ]
