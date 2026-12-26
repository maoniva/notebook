#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

docs_only=false
case "${1:-}" in
"") ;;
--docs-only) docs_only=true ;;
*)
    echo "usage: tools/verify.sh [--docs-only]" >&2
    exit 2
    ;;
esac

run_step() {
    step_name=$1
    shift
    echo "verify: $step_name"
    step_start=$(date +%s)
    if ! "$@"; then
        echo "verify: $step_name failed" >&2
        exit 1
    fi
    echo "verify: $step_name took $(($(date +%s) - step_start)) s"
}

run_step "formatting" cargo fmt --all --check
if [ "$docs_only" = true ]; then
    run_step "the architecture's checks" cargo xtask check
    echo "verify: all passed; with only docs changed, clippy and the tests did not run"
    exit 0
fi
run_step "clippy" cargo clippy --locked --workspace --all-targets -- -D warnings
run_step "the architecture's checks" cargo xtask check
run_step "compiling the tests" cargo nextest run --locked --workspace --no-run
run_step "running the tests" cargo nextest run --locked --workspace
run_step "clippy of part-timing with its switch on" cargo clippy --locked -p part-timing --all-targets --features part-timing/on -- -D warnings
run_step "part-timing's tests with its switch on" cargo nextest run --locked -p part-timing --features part-timing/on
run_step "clippy of the kit with part timing switched on" cargo clippy --locked -p interface-kit --all-targets --features interface-kit/part-timing -- -D warnings
run_step "the kit's tests with part timing switched on" cargo nextest run --locked -p interface-kit --features interface-kit/part-timing
run_step "clippy of the frame log with part timing switched on" cargo clippy --locked -p host-shared --all-targets --features host-shared/part-timing -- -D warnings
run_step "the frame log's tests with part timing switched on" cargo nextest run --locked -p host-shared --features host-shared/part-timing
run_step "clippy of the Linux host with part timing switched on" cargo clippy --locked -p host-linux --all-targets --features host-linux/part-timing -- -D warnings
run_step "the Linux host's tests with part timing switched on" cargo nextest run --locked -p host-linux --features host-linux/part-timing
run_step "clippy of notebook-app with part timing switched on" cargo clippy --locked -p notebook-app --all-targets --features notebook-app/part-timing -- -D warnings
run_step "notebook-app's tests with part timing switched on" cargo nextest run --locked -p notebook-app --features notebook-app/part-timing
run_step "clippy of the program that pans the strip" cargo clippy --locked -p notebook-test-support --all-targets --features graphics-card -- -D warnings
echo "verify: all passed"
