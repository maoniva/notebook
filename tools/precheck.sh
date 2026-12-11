#!/bin/sh
set -u

cd "$(dirname "$0")/.."

log_folder=target/precheck
lines_after_problem=4
problem_lines_per_step=60
failed_steps=""
summary=""
failure_reports=""

base_ref=origin/main
base_named=no
clippy_packages=""
while [ $# -gt 0 ]; do
    case "$1" in
        --base)
            if [ $# -lt 2 ]; then
                echo "precheck: --base needs the ref to diff against" >&2
                exit 2
            fi
            base_ref=$2
            base_named=yes
            shift 2
            ;;
        --base=*)
            base_ref=${1#--base=}
            base_named=yes
            shift
            ;;
        *)
            clippy_packages="$clippy_packages $1"
            shift
            ;;
    esac
done
clippy_packages=${clippy_packages# }

rm -rf "$log_folder"
mkdir -p "$log_folder"

log_of_step() {
    printf '%s/%s.log\n' "$log_folder" "$(printf '%s' "$1" | tr -c 'a-z0-9' '-')"
}

problem_lines() {
    awk -v after="$lines_after_problem" '
        /^(error|warning)(\[|:)|rule [0-9]+:|^Diff in |^(check-commit-message|notebook-script-driver): / { left = after + 1 }
        left > 0 { print; left-- }
    ' "$1" | head -n "$problem_lines_per_step"
}

run_step() {
    step_name=$1
    shift
    step_log=$(log_of_step "$step_name")
    step_start=$(date +%s)
    if "$@" >"$step_log" 2>&1; then
        step_result="passed"
    else
        step_result="FAILED"
        failed_steps="$failed_steps, $step_name"
        failure_reports="$failure_reports
precheck: $step_name failed; its full output is in $step_log
$(problem_lines "$step_log")"
    fi
    echo "precheck: $step_name: $step_result in $(($(date +%s) - step_start)) s"
    summary="$summary
  $step_name: $step_result in $(($(date +%s) - step_start)) s"
}

crate_of_path() {
    folder=$(dirname "$1")
    while [ "$folder" != "." ] && [ "$folder" != "/" ]; do
        if [ -f "$folder/Cargo.toml" ]; then
            awk '/^\[package\]/ { in_package = 1; next }
                 /^\[/ { in_package = 0 }
                 in_package && /^name *=/ { gsub(/[" ]/, "", $0); sub(/^name=/, "", $0); print; exit }' \
                "$folder/Cargo.toml"
            return
        fi
        folder=$(dirname "$folder")
    done
}

changed_paths() {
    base=$(git merge-base HEAD "$base_ref") || return 1
    git diff --name-only "$base"
    git ls-files --others --exclude-standard
}

workspace_wide_change() {
    grep -qxE 'Cargo\.toml|clippy\.toml|rust-toolchain\.toml'
}

platforms_change() {
    grep -qE '^(Cargo\.toml|clippy\.toml|rust-toolchain\.toml)$|^crates/host-[^/]+/'
}

scripts_change() {
    grep -qE '^(crates/notebook-test-support/scripts/[^/]+\.script|tools/drive-linux\.sh)$'
}

check_commit_messages() {
    refused=0
    for commit in $(git rev-list --reverse "$base_ref..HEAD"); do
        if ! python3 tools/check-commit-message.py --commit "$commit"; then
            echo "error: the message of $(git log -1 --format='%h %s' "$commit") is refused"
            refused=1
        fi
    done
    return "$refused"
}

paths=$(changed_paths 2>/dev/null)
paths_found=$?
if [ -z "$clippy_packages" ]; then
    if [ "$paths_found" -ne 0 ]; then
        echo "precheck: cannot find the merge base with $base_ref; name the crates with -p" >&2
        exit 2
    fi
    if printf '%s\n' "$paths" | workspace_wide_change; then
        clippy_packages="--workspace"
        echo "precheck: Cargo.toml, clippy.toml or rust-toolchain.toml differs from $base_ref, so clippy runs on" \
            "the whole workspace"
    else
        for crate_name in $(printf '%s\n' "$paths" | while read -r path; do
            [ -n "$path" ] && crate_of_path "$path"
        done | sort -u); do
            clippy_packages="$clippy_packages -p $crate_name"
        done
        clippy_packages=${clippy_packages# }
        echo "precheck: the crates that differ from $base_ref:${clippy_packages:+ }${clippy_packages:-none}"
    fi
fi
check_platforms=no
if [ "$paths_found" -eq 0 ] && printf '%s\n' "$paths" | platforms_change; then
    check_platforms=yes
    echo "precheck: a host crate or the workspace's lints differ from $base_ref, so the platforms are checked too"
fi
echo "precheck: each step's full output goes to $log_folder/"

run_step "formatting" cargo fmt --all --check
run_step "the checks that read the source" cargo xtask check --quick
if [ -n "$clippy_packages" ]; then
    run_step "clippy" cargo clippy --locked --keep-going --all-targets $clippy_packages -- -D warnings
else
    summary="$summary
  clippy: skipped, since no crate differs from $base_ref"
fi
if [ "$check_platforms" = yes ]; then
    run_step "the platforms" cargo xtask check platforms
fi
if [ "$base_named" = yes ] && [ "$paths_found" -eq 0 ]; then
    run_step "commit messages" check_commit_messages
fi
if [ "$paths_found" -eq 0 ] && [ "$(uname)" = Linux ] && printf '%s\n' "$paths" | scripts_change; then
    run_step "the scripts drive does not run" sh tools/drive-linux.sh --count-not-run
fi

echo "precheck: the steps:$summary"
if [ -n "$failed_steps" ]; then
    printf '%s\n' "${failure_reports#?}" >&2
    echo "precheck: failed:${failed_steps#,}" >&2
    exit 1
fi
echo "precheck: all passed; verify also runs the tests, the platforms check and clippy on every crate"
