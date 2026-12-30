#!/bin/sh
# The job `instruction-counts` of .github/workflows/checks.yml (ADR 0025). A change into `main` holds each count to its
# baseline in crates/notebook-test-support/instruction-counts/baseline.txt, so a spec's growth is decided there with a
# reason. A change into any other branch holds each count to the count of the commit it is built on, its base: the
# commit a push replaced, or the first parent of a pull request's merge. A push to such a branch is a merge, which may
# grow a count further than a pull request may (`--after-merge`). A run started by hand on GitHub has the same
# allowance; one through `livetree task` has a pull request's unless its fourth argument is `push`. A push that makes a
# branch replaces no commit, so its base is its own commit, and it holds each count to its baseline as `main` does. The
# job restores the counts the base's own run saved, as instruction-counts-ci/saved-counts.txt, and says whether it did.
# When it did not, this counts the change, then the base, in a worktree of it under /var/tmp sharing the checkout's
# `target`, and judges the change's counts with the xtask built from the change. Its baselines, as the base holds them,
# say which baselines the change raised. Every run leaves the change's counts in instruction-counts-ci/saved-counts.txt,
# for a push run to save.
# Run it through `livetree task instruction-counts-ci -- <branch> <base> [true|false [push]]`; the job runs it directly.
#
# Usage: tools/instruction-counts-ci.sh <branch> <base commit> [<true when the base's counts were restored> [<event>]]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repository_root"
[ $# -ge 2 ] && [ $# -le 4 ] || {
    echo "usage: tools/instruction-counts-ci.sh <branch> <base commit> [<true when the base's counts were restored> [<event>]]" >&2
    exit 2
}
branch=$1
base=$2
restored=${3:-false}
event=${4:-pull_request}

folder=instruction-counts-ci
saved=$folder/saved-counts.txt
base_counts=$folder/base-counts.txt
base_baseline=$folder/base-baseline.txt
mkdir -p "$folder"
rm -f "$base_counts" "$base_baseline" "$folder/xtask" "$folder/change.log"
if [ "$restored" = true ] && [ -s "$saved" ]; then
    mv "$saved" "$base_counts"
else
    rm -f "$saved"
fi

if [ "$branch" = main ] || [ "$(git rev-parse "$base")" = "$(git rev-parse HEAD)" ]; then
    exec cargo xtask instruction-counts --save "$saved"
fi

git cat-file -e "$base^{commit}" 2>/dev/null || git fetch --quiet --depth=1 origin "$base" || true
git show "$base:crates/notebook-test-support/instruction-counts/baseline.txt" >"$base_baseline" 2>/dev/null \
    || rm -f "$base_baseline"
cargo build --locked --quiet -p xtask
cp target/debug/xtask "$folder/xtask"
set --
[ -s "$base_baseline" ] && set -- --base-baseline "$base_baseline"
[ "$event" != pull_request ] && set -- "$@" --after-merge

if [ -s "$base_counts" ]; then
    exec "$folder/xtask" instruction-counts --against "$base_counts" "$@" --save "$saved"
fi

echo "No counts were saved for $base, the commit this change is built on: counting this change, then it"
"$folder/xtask" instruction-counts --save "$saved" >"$folder/change.log" 2>&1 || true
if [ ! -s "$saved" ]; then
    cat "$folder/change.log"
    exit 1
fi
if git cat-file -e "$base^{commit}" 2>/dev/null; then
    base_parent=$(mktemp -d /var/tmp/instruction-counts-base.XXXXXX)
    base_folder=$base_parent/base
    trap 'git worktree remove --force "$base_folder" >/dev/null 2>&1 || true; rm -rf "$base_parent"' EXIT
    if git worktree add --quiet --detach "$base_folder" "$base" \
        && ln -s "$repository_root/target" "$base_folder/target"; then
        (cd "$base_folder" && "$repository_root/$folder/xtask" instruction-counts \
            --save "$repository_root/$base_counts" >/dev/null 2>&1) || true
    fi
    git worktree remove --force "$base_folder" >/dev/null 2>&1 || true
    rm -rf "$base_parent"
    trap - EXIT
fi
if [ ! -s "$base_counts" ]; then
    echo "$base could not be counted, so each count is held to its baseline"
    exec "$folder/xtask" instruction-counts --measured "$saved"
fi
exec "$folder/xtask" instruction-counts --measured "$saved" --against "$base_counts" "$@"
