#!/bin/sh
set -u

cd "$(dirname "$0")/.."

failed_steps=""
summary=""

run_step() {
    step_name=$1
    shift
    echo "precheck: $step_name"
    step_start=$(date +%s)
    if "$@"; then
        step_result="passed"
    else
        step_result="FAILED"
        failed_steps="$failed_steps, $step_name"
    fi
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
    base=$(git merge-base HEAD origin/main) || return 1
    git diff --name-only "$base"
    git ls-files --others --exclude-standard
}

workspace_wide_change() {
    grep -qxE 'Cargo\.toml|clippy\.toml|rust-toolchain\.toml'
}

clippy_packages="$*"
if [ -z "$clippy_packages" ]; then
    paths=$(changed_paths) || {
        echo "precheck: cannot find the merge base with origin/main; name the crates with -p" >&2
        exit 2
    }
    if printf '%s\n' "$paths" | workspace_wide_change; then
        clippy_packages="--workspace"
        echo "precheck: Cargo.toml, clippy.toml or rust-toolchain.toml differs from origin/main, so clippy runs on" \
            "the whole workspace"
    else
        for crate_name in $(printf '%s\n' "$paths" | while read -r path; do
            [ -n "$path" ] && crate_of_path "$path"
        done | sort -u); do
            clippy_packages="$clippy_packages -p $crate_name"
        done
        echo "precheck: the crates that differ from origin/main:${clippy_packages:- none}"
    fi
fi

run_step "formatting" cargo fmt --all --check
run_step "the checks that read the source" cargo xtask check --quick
if [ -n "$clippy_packages" ]; then
    run_step "clippy" cargo clippy --locked --keep-going --all-targets $clippy_packages -- -D warnings
else
    summary="$summary
  clippy: skipped, since no crate differs from origin/main"
fi

echo "precheck: the steps:$summary"
if [ -n "$failed_steps" ]; then
    echo "precheck: failed:${failed_steps#,}" >&2
    exit 1
fi
echo "precheck: all passed; verify also runs the tests, the platforms check and clippy on every crate"
