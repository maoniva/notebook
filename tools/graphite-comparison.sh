#!/bin/sh
# Runs the Graphite comparison off the screen (docs/open-questions/0013-graphite.md) with each engine on this
# machine's graphics card: Vulkan on Linux, Metal on the Mac. It builds graphite-comparison once with Ganesh and once
# with Graphite, each into a target folder of its own, since no prebuilt file of Skia holds both engines; makes the
# large generated library when it is missing; and runs each engine the number of times named, 3 when none is, under
# a quiet lease, each run on a fresh copy of the library. On Linux each run of an engine is two launches: the first
# with Mesa's shader cache in a new empty folder (MESA_SHADER_CACHE_DIR), as after an install, so that its first
# frame compiles every pipeline, and a later launch on the cache the first filled. Metal's shader caches on the Mac
# are the system's, which the tool leaves alone, so there each launch after the first finds them warm. Each run's
# report is written to standard output and kept in /var/tmp/notebook-rust/graphite-comparison. It needs no display: it draws into a texture off the screen.
#
# Nothing else runs it: not a pull request, `verify` nor `livetree task speed` (docs/tasks.md says when to).
#
# With --simulator, on the Mac, it runs the measuring build's section of the comparison in the iOS simulator in place
# of the program: it builds notebook-ios-measuring for the simulator with each engine and no default features, so
# that it runs the section alone, bundles each as com.maoniva.notebook.measuring carrying the large generated library,
# and in a simulator livetree leases installs each, launches it with its output shown, and uninstalls it.
#
# Run it from a checkout's root: `tools/graphite-comparison.sh [--simulator] [runs]`, on the Mac after
# `. tools/mac-env.sh`.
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

measuring_identifier=com.maoniva.notebook.measuring

refuse_runs_that_are_not_a_count() {
    case "$1" in
        '' | *[!0-9]* | 0 | 00*) echo "usage: $0 [--simulator] [runs], with runs a whole number from 1" >&2; exit 2 ;;
    esac
}

if [ "${1:-}" = --in-simulator ]; then
    runs=$2
    udid=${LIVETREE_SIMULATOR_UDID:-booted}
    trap 'xcrun simctl uninstall "$udid" "$measuring_identifier" 2>/dev/null || true' EXIT
    run=1
    while [ "$run" -le "$runs" ]; do
        for engine in ganesh graphite; do
            xcrun simctl install "$udid" "$results_folder/Measuring-$engine.app"
            report=$results_folder/simulator-$engine-run-$run.txt
            xcrun simctl launch --console "$udid" "$measuring_identifier" >"$report" 2>&1
            xcrun simctl uninstall "$udid" "$measuring_identifier"
            echo "== $engine in the simulator, run $run"
            cat "$report"
        done
        run=$((run + 1))
    done
    exit 0
fi

if [ "${1:-}" = --simulator ]; then
    shift
    runs=${1:-1}
    refuse_runs_that_are_not_a_count "$runs"
    for engine in ganesh graphite; do
        IPHONEOS_DEPLOYMENT_TARGET=17.0 livetree task --medium -- cargo build --locked --release -j 2 \
            -p notebook-ios-measuring --no-default-features --features "$engine-comparison" \
            --target aarch64-apple-ios-sim --target-dir "target/graphite-comparison-ios-$engine"
    done
    livetree task --medium -- cargo build --locked --release -j 2 -p notebook-test-support --bin generate-library
    large_library=$(target/release/generate-library large --if-missing | tail -n 1)
    rm -rf "$results_folder"
    mkdir -p "$results_folder"
    for engine in ganesh graphite; do
        tools/bundle-ios.sh --identifier "$measuring_identifier" --starter-library "$large_library" \
            "target/graphite-comparison-ios-$engine/aarch64-apple-ios-sim/release/notebook-ios-measuring" \
            "$results_folder/Measuring-$engine.app"
    done
    status=0
    livetree simulator run --platform ios --wait --light -- "$0" --in-simulator "$runs" || status=$?
    rm -rf "$results_folder"/Measuring-*.app
    exit "$status"
fi

if [ "${1:-}" = --measure ]; then
    runs=$2
    livetree quiet acquire --pid $$ --json >/dev/null
    trap 'livetree quiet release --pid $$ >/dev/null' EXIT
    echo "load average before: $(uptime | sed 's/.*load average[s]*: //')"
    run=1
    while [ "$run" -le "$runs" ]; do
        for engine in $engines; do
            shader_cache=$results_folder/shader-cache-$engine-run-$run
            rm -rf "$shader_cache"
            mkdir -p "$shader_cache"
            for launch in first-launch later-launch; do
                cp "$results_folder/large.sqlite" "$results_folder/opened.sqlite"
                report=$results_folder/$engine-run-$run-$launch.txt
                MESA_SHADER_CACHE_DIR=$shader_cache \
                    "target/graphite-comparison-$engine/release/graphite-comparison" \
                    "$results_folder/opened.sqlite" >"$report"
                echo "== $engine, run $run, $launch"
                cat "$report"
            done
            rm -rf "$shader_cache"
        done
        run=$((run + 1))
    done
    echo "load average after: $(uptime | sed 's/.*load average[s]*: //')"
    rm -f "$results_folder/opened.sqlite"
    exit 0
fi

runs=${1:-3}
refuse_runs_that_are_not_a_count "$runs"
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
