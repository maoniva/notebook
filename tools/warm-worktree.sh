#!/bin/sh
# Gives this worktree a copy of the primary checkout's target/debug, so that its first build compiles only what
# differs instead of every crate. The copy is a reflink copy, which shares the files' blocks on btrfs and costs
# almost no space or time; where the folder's file system cannot make one, it refuses rather than copy for real.
# It holds cargo's locks in the primary checkout's target/debug while it copies, so a build there waits for the
# copy and the copy is never of a build half done. It copies into a folder beside target/debug and renames that
# into place, so a copy that was stopped leaves no half folder behind. Run again, it keeps the target/debug that is
# there. Then it removes from the copy every build that the latest builds of the checkout's own crates do not reach
# (tools/trim-build-folders.py), so the worktree starts lean.
#
#   tools/warm-worktree.sh [--skip-without-reflink] [--source <target folder>]
#
# --skip-without-reflink exits with success where no reflink copy can be made, for a setup step that also runs on
# the Mac. --source copies from another target folder than the primary checkout's.
set -eu

skip_without_reflink=false
source_target=""
while [ $# -gt 0 ]; do
    case $1 in
    --skip-without-reflink) skip_without_reflink=true ;;
    --source)
        source_target=$2
        shift
        ;;
    *)
        echo "usage: tools/warm-worktree.sh [--skip-without-reflink] [--source <target folder>]" >&2
        exit 2
        ;;
    esac
    shift
done

worktree=$(git rev-parse --show-toplevel)
primary_checkout=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
if [ -z "$source_target" ]; then
    source_target=$primary_checkout/target
fi
source_profile=$source_target/debug
destination_profile=$worktree/target/debug

refuse() {
    if $skip_without_reflink; then
        echo "warm-worktree: $1; skipped"
        exit 0
    fi
    echo "warm-worktree: $1" >&2
    exit 1
}

if [ "$(cd "$source_target" 2>/dev/null && pwd -P)" = "$(mkdir -p "$worktree/target" && cd "$worktree/target" && pwd -P)" ]; then
    echo "warm-worktree: $worktree is the source checkout; nothing to copy"
    exit 0
fi
if [ -e "$destination_profile" ]; then
    echo "warm-worktree: $destination_profile is already there; kept"
    exit 0
fi
if [ ! -d "$source_profile/.fingerprint" ]; then
    refuse "$source_profile holds no build to copy"
fi
if ! command -v flock >/dev/null 2>&1; then
    refuse "flock is missing"
fi

reflink_probe=$worktree/target/.warm-worktree-probe
if ! cp --reflink=always "$source_profile/.cargo-lock" "$reflink_probe" 2>/dev/null; then
    rm -f "$reflink_probe"
    refuse "no reflink copy from $source_target to $worktree/target on this file system"
fi
rm -f "$reflink_probe"

partial_copy=$worktree/target/debug.warming
rm -rf "$partial_copy"
copy_start=$(date +%s)
echo "warm-worktree: copying $source_profile, waiting for any build there to finish"
hold_lock() {
    lock_descriptor=$1
    lock_path=$source_profile/$2
    if [ -e "$lock_path" ]; then
        eval "exec $lock_descriptor<\"\$lock_path\""
        flock --exclusive --timeout 1800 "$lock_descriptor"
    fi
}
hold_lock 7 .cargo-lock
hold_lock 8 .cargo-build-lock
hold_lock 9 .cargo-artifact-lock
cp -a --reflink=always "$source_profile" "$partial_copy"
exec 7<&- 8<&- 9<&-
mv "$partial_copy" "$destination_profile"
echo "warm-worktree: copied $source_profile to $destination_profile in $(($(date +%s) - copy_start)) s"
"$(dirname "$0")/trim-build-folders.py" --days 0 --checkout "$worktree"
