#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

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
run_step "clippy" cargo clippy --locked --workspace --all-targets -- -D warnings
run_step "the architecture's checks" cargo xtask check
run_step "tests" cargo nextest run --locked --workspace
echo "verify: all passed"
