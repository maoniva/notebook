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

tests_cover() {
    case " $tested_crates " in
        *" --workspace "* | *" -p $1 "*) return 0 ;;
        *) return 1 ;;
    esac
}

run_tests_of() {
    tested_crate=$1
    step_name=$2
    shift 2
    if tests_cover "$tested_crate"; then
        run_step "$step_name" "$@"
    else
        echo "verify: $step_name skipped, since $tested_crate's tests cannot change"
    fi
}

run_step "formatting" cargo fmt --all --check
run_step "clippy" cargo clippy --locked --workspace --all-targets -- -D warnings
run_step "the architecture's checks" cargo xtask check
if ! tested_crates=$(cargo xtask tested-crates ${VERIFY_TEST_BASE:+"$VERIFY_TEST_BASE"}); then
    echo "verify: choosing the crates to test failed" >&2
    exit 1
fi
if [ -n "$tested_crates" ]; then
    run_step "compiling the tests" cargo nextest run --locked $tested_crates --no-run
    run_step "running the tests" cargo nextest run --locked --no-tests=pass $tested_crates
else
    echo "verify: the tests skipped, since no crate's tests can change"
fi
run_step "clippy of part-timing with its switch on" cargo clippy --locked -p part-timing --all-targets --features part-timing/on -- -D warnings
run_tests_of part-timing "part-timing's tests with its switch on" cargo nextest run --locked -p part-timing --features part-timing/on
run_step "clippy of the kit with part timing switched on" cargo clippy --locked -p interface-kit --all-targets --features interface-kit/part-timing -- -D warnings
run_tests_of interface-kit "the kit's tests with part timing switched on" cargo nextest run --locked -p interface-kit --features interface-kit/part-timing
run_step "clippy of the frame log with part timing switched on" cargo clippy --locked -p host-shared --all-targets --features host-shared/part-timing -- -D warnings
run_tests_of host-shared "the frame log's tests with part timing switched on" cargo nextest run --locked -p host-shared --features host-shared/part-timing
run_step "clippy of the Linux host with part timing switched on" cargo clippy --locked -p host-linux --all-targets --features host-linux/part-timing -- -D warnings
run_tests_of host-linux "the Linux host's tests with part timing switched on" cargo nextest run --locked -p host-linux --features host-linux/part-timing
run_step "clippy of notebook-app with part timing switched on" cargo clippy --locked -p notebook-app --all-targets --features notebook-app/part-timing -- -D warnings
run_tests_of notebook-app "notebook-app's tests with part timing switched on" cargo nextest run --locked -p notebook-app --features notebook-app/part-timing
echo "verify: all passed"
