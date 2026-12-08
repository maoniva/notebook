#!/bin/sh
set -eu

cd "$(dirname "$0")/.."

verified_heads_file="$(git rev-parse --path-format=absolute --git-common-dir)/notebook-verified-heads"
starting_head=$(git rev-parse HEAD)
tree_is_clean() {
    tree_status=$(git status --porcelain) && [ -z "$tree_status" ]
}
if tree_is_clean; then
    started_clean=yes
else
    started_clean=no
fi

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
echo "verify: all passed"

if [ "$started_clean" = no ]; then
    echo "verify: the worktree had changes not committed when verify started, so no commit is recorded as verified"
elif [ "$(git rev-parse HEAD)" != "$starting_head" ]; then
    echo "verify: HEAD moved while verify ran, so no commit is recorded as verified"
elif ! tree_is_clean; then
    echo "verify: the worktree changed while verify ran, so no commit is recorded as verified"
else
    echo "$starting_head" >>"$verified_heads_file"
    echo "verify: recorded $starting_head as verified"
fi
