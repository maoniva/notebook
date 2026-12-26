#!/bin/sh
# The job `instruction-counts` of .github/workflows/checks.yml (ADR 0024). A change into `main` holds each count to its
# baseline in crates/notebook-test-support/instruction-counts/baseline.txt, so a spec's growth is decided there with a
# reason. A change into any other branch holds each count to the count of the commit it is built on, the first parent
# of the commit checked out: from base-counts.txt, which the job restores from the counts that commit's push run saved,
# or, when it has none, from counting that commit here first. Either way the counts are written to counts.txt, which a
# push run saves for the changes built on it. Takes the branch the change goes into, `main` or another.
# Run it through `livetree task instruction-counts-ci -- <branch>`; the job runs it directly.
#
# Usage: tools/instruction-counts-ci.sh <branch>
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repository_root"
[ $# -eq 1 ] || { echo "usage: tools/instruction-counts-ci.sh <branch>" >&2; exit 2; }

if [ "$1" = main ]; then
    exec cargo xtask instruction-counts --save counts.txt
fi

if [ ! -s base-counts.txt ]; then
    base=$(git rev-parse HEAD^1)
    echo "No counts were saved for $base, the commit this change is built on: counting it first"
    cargo build --locked --quiet -p xtask
    base_folder=$(mktemp -d /var/tmp/instruction-counts-base.XXXXXX)/base
    git worktree add --quiet --detach "$base_folder" "$base"
    ln -s "$repository_root/target" "$base_folder/target"
    (cd "$base_folder" && "$repository_root/target/debug/xtask" instruction-counts \
        --save "$repository_root/base-counts.txt" >/dev/null) || true
    git worktree remove --force "$base_folder"
fi
if [ ! -s base-counts.txt ]; then
    echo "$base could not be counted, so each count is held to its baseline"
    exec cargo xtask instruction-counts --save counts.txt
fi
exec cargo xtask instruction-counts --against base-counts.txt --save counts.txt
