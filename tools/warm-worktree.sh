#!/bin/sh
# Gives this worktree a copy of each build folder of the primary checkout's target: target/debug, target/release and
# each target's own, such as target/aarch64-apple-ios/debug, so that its first build, test, check, speed measurement
# or app build compiles only what differs instead of every crate. The copies are reflink copies, which share the
# files' blocks on btrfs and cost almost no space or time; where the folder's file system cannot make one, it refuses
# rather than copy for real. For each folder it holds cargo's locks in the primary checkout's folder while it copies,
# so a build there waits for the copy and the copy is never of a build half done. It copies into a folder beside the
# destination and renames that into place, so a copy that was stopped leaves no half folder behind; where a build in
# this worktree made the folder during the copy, it keeps the build's folder and drops the copy. Two runs for the
# same worktree, such as `livetree init` and `.githooks/post-checkout`, take turns: each holds a lock on
# target/.warm-worktree-lock for its whole run, so a `*.warming` folder the lock's holder finds is left by a run that
# stopped, and it removes it. Run again, it keeps each folder that is there and copies only those missing. Then it removes from the copies every build that the
# latest builds of the checkout's own crates do not reach (tools/trim-build-folders.py), so the worktree starts lean.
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
refuse() {
    if $skip_without_reflink; then
        echo "warm-worktree: $1; skipped"
        exit 0
    fi
    echo "warm-worktree: $1" >&2
    exit 1
}

destination_target=$worktree/target
if [ "$(cd "$source_target" 2>/dev/null && pwd -P)" = "$(mkdir -p "$destination_target" && cd "$destination_target" && pwd -P)" ]; then
    echo "warm-worktree: $worktree is the source checkout; nothing to copy"
    exit 0
fi
if ! command -v flock >/dev/null 2>&1; then
    refuse "flock is missing"
fi
exec 6>>"$destination_target/.warm-worktree-lock"
if ! flock --exclusive --nonblock 6; then
    echo "warm-worktree: another run is warming $destination_target; waiting for it"
    flock --exclusive 6
fi
find "$destination_target" -mindepth 1 -maxdepth 3 -type d -name '*.warming' -prune | while read -r leftover; do
    rm -rf "$leftover"
    echo "warm-worktree: removed $leftover, left by a run that stopped"
done
source_profiles=$(cd "$source_target" 2>/dev/null && find . -mindepth 2 -maxdepth 3 -type d -name .fingerprint | sed 's|^\./||; s|/\.fingerprint$||' | sort)
if [ -z "$source_profiles" ]; then
    refuse "$source_target holds no build to copy"
fi
missing_profiles=""
for profile in $source_profiles; do
    if [ -e "$destination_target/$profile" ]; then
        echo "warm-worktree: $destination_target/$profile is already there; kept"
    else
        missing_profiles="$missing_profiles $profile"
    fi
done
if [ -z "$missing_profiles" ]; then
    exit 0
fi
reflink_probe=$destination_target/.warm-worktree-probe
if ! cp --reflink=always "$source_target/$(echo "$source_profiles" | head -n 1)/.cargo-lock" "$reflink_probe" 2>/dev/null; then
    rm -f "$reflink_probe"
    refuse "no reflink copy from $source_target to $destination_target on this file system"
fi
rm -f "$reflink_probe"

hold_lock() {
    lock_descriptor=$1
    lock_path=$source_profile/$2
    if [ -e "$lock_path" ]; then
        eval "exec $lock_descriptor<\"\$lock_path\""
        flock --exclusive --timeout 1800 "$lock_descriptor"
    fi
}
copy_profile() {
    source_profile=$source_target/$1
    destination_profile=$destination_target/$1
    partial_copy=$destination_profile.warming
    mkdir -p "$(dirname "$destination_profile")"
    profile_copy_start=$(date +%s)
    echo "warm-worktree: copying $source_profile, waiting for any build there to finish"
    hold_lock 7 .cargo-lock
    hold_lock 8 .cargo-build-lock
    hold_lock 9 .cargo-artifact-lock
    cp -a --reflink=always "$source_profile" "$partial_copy"
    exec 7<&- 8<&- 9<&-
    if ! mv --no-target-directory "$partial_copy" "$destination_profile" 2>/dev/null; then
        rm -rf "$partial_copy"
        echo "warm-worktree: a build made $destination_profile during the copy; kept it"
        return
    fi
    echo "warm-worktree: copied $source_profile to $destination_profile in $(($(date +%s) - profile_copy_start)) s"
}

copy_start=$(date +%s)
for profile in $missing_profiles; do
    copy_profile "$profile"
done
echo "warm-worktree: copied in $(($(date +%s) - copy_start)) s"
"$(dirname "$0")/trim-build-folders.py" --days 0 --checkout "$worktree"
echo "warm-worktree: done in $(($(date +%s) - copy_start)) s"
