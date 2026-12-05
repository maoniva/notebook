#!/bin/sh
# Runs the Graphite comparison off the screen (docs/open-questions/0013-graphite.md) with each engine on this
# machine's graphics card: Vulkan on Linux, Metal on the Mac. It builds graphite-comparison once with Ganesh and once
# with Graphite, each into a target folder of its own, since no prebuilt file of Skia holds both engines; makes the
# large generated library when it is missing; and runs each engine the number of times named, 3 when none is, under
# a quiet lease, each run on a fresh copy of the library. Each run's report is written to standard output and kept
# in /var/tmp/notebook-rust/graphite-comparison. It needs no display: it draws into a texture off the screen.
#
# Nothing else runs it: not a pull request, `verify` nor `livetree task speed` (docs/tasks.md says when to).
#
# Run it from a checkout's root: `tools/graphite-comparison.sh [runs]`, on the Mac after `. tools/mac-env.sh`.
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
results_folder=/var/tmp/notebook-rust/graphite-comparison
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$results_folder"
cd "$repository_root"

case "$(uname -s)" in
    Darwin) device=metal; build_class=--medium; build_jobs="-j 2" ;;
    *) device=vulkan; build_class=--heavy; build_jobs= ;;
esac
engines="$device graphite-$device"

if [ "${1:-}" = --measure ]; then
    runs=$2
    livetree quiet acquire --pid $$ --json >/dev/null
    trap 'livetree quiet release --pid $$ >/dev/null' EXIT
    echo "load average before: $(uptime | sed 's/.*load average[s]*: //')"
    run=1
    while [ "$run" -le "$runs" ]; do
        for engine in $engines; do
            cp "$results_folder/large.sqlite" "$results_folder/opened.sqlite"
            report=$results_folder/$engine-run-$run.txt
            "target/graphite-comparison-$engine/release/graphite-comparison" "$results_folder/opened.sqlite" \
                >"$report"
            echo "== $engine, run $run"
            cat "$report"
        done
        run=$((run + 1))
    done
    echo "load average after: $(uptime | sed 's/.*load average[s]*: //')"
    rm -f "$results_folder/opened.sqlite"
    exit 0
fi

runs=${1:-3}
case "$runs" in
    '' | *[!0-9]*) echo "usage: $0 [runs]" >&2; exit 2 ;;
esac
for engine in $engines; do
    livetree task $build_class -- cargo build --locked --release $build_jobs -p notebook-graphite-comparison \
        --features "$engine" --bin graphite-comparison --target-dir "target/graphite-comparison-$engine"
done
livetree task $build_class -- cargo build --locked --release $build_jobs -p notebook-test-support \
    --bin generate-library
large_library=$(target/release/generate-library large --if-missing | tail -n 1)
rm -rf "$results_folder"
mkdir -p "$results_folder"
cp "$large_library" "$results_folder/large.sqlite"
livetree task --light -- "$0" --measure "$runs"
