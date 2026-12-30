#!/bin/sh
set -eu

usage="usage: tools/sync-mac.sh [--work-tree] <folder on the Mac under /var/tmp/notebook-rust/>"
mac_host=${NOTEBOOK_MAC_HOST:-avinoam.local}
shared_folder=/var/tmp/notebook-rust
mac_vendor_folder=$shared_folder/vendor
linux_vendor_folder=$shared_folder/mac-vendor

copy_work_tree=no
if [ "${1:-}" = "--work-tree" ]; then
    copy_work_tree=yes
    shift
fi
[ $# -eq 1 ] || { echo "$usage" >&2; exit 2; }
mac_checkout=${1%/}
case "$mac_checkout" in
    "$shared_folder"/?*) ;;
    *) echo "$usage" >&2; echo "The Mac builds offline only from checkouts under $shared_folder/." >&2; exit 2 ;;
esac

cd "$(dirname "$0")/.."
repository_root=$PWD
branch=$(git symbolic-ref --quiet --short HEAD) || { echo "Check out a branch first; HEAD is detached" >&2; exit 1; }
. tools/skia-binaries.sh

lock_hash=$(sha256sum Cargo.lock | cut -d ' ' -f 1)
if [ "$(ssh "$mac_host" "cat $mac_vendor_folder/.cargo-lock-sha256 2>/dev/null" || true)" != "$lock_hash" ]; then
    echo "Vendoring the crates of this Cargo.lock for the Mac, which cannot reach crates.io"
    livetree task --light -- cargo vendor --locked --quiet "$linux_vendor_folder" >/dev/null
    ssh "$mac_host" "mkdir -p $mac_vendor_folder $shared_folder/.cargo && rm -f $mac_vendor_folder/.cargo-lock-sha256"
    rsync -a --checksum --delete --exclude=/.cargo-lock-sha256 "$linux_vendor_folder/" "$mac_host:$mac_vendor_folder/"
    ssh "$mac_host" "echo $lock_hash >$mac_vendor_folder/.cargo-lock-sha256"
fi

fetch_skia_binaries
mac_skia_folder=$shared_folder/skia-binaries
ssh "$mac_host" "mkdir -p $mac_skia_folder/$skia_release $shared_folder/.cargo"
awk '/-aarch64-apple-(darwin|ios|ios-sim)-/ { print $2 }' "$skia_binaries_list" |
    rsync -a --files-from=- "$skia_release_folder/" "$mac_host:$mac_skia_folder/$skia_release/"
ssh "$mac_host" "cat >$shared_folder/.cargo/config.toml" <<CONFIG
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "$mac_vendor_folder"

[net]
offline = true

[env]
SKIA_BINARIES_URL = "file://$mac_skia_folder/{tag}/skia-binaries-{key}.tar.gz"
CONFIG

if [ "$copy_work_tree" = yes ]; then
    ssh "$mac_host" "test -d '$mac_checkout/.git'" || {
        echo "$mac_checkout is not a checkout yet: run tools/sync-mac.sh without --work-tree first" >&2
        exit 1
    }
    git ls-files -z --cached --others --exclude-standard |
        rsync -a --from0 --files-from=- ./ "$mac_host:$mac_checkout/"
    echo "Copied the work tree of $branch, with what is not committed, to $mac_host:$mac_checkout"
else
    mkdir -p "$shared_folder"
    bundle_file=$(mktemp "$shared_folder/sync-mac.XXXXXX")
    trap 'rm -f "$bundle_file"' EXIT
    trap 'exit 143' TERM INT
    git bundle create --quiet "$bundle_file" "$branch"
    scp -q "$bundle_file" "$mac_host:$mac_checkout.bundle"
    ssh "$mac_host" "set -e
        if [ -d '$mac_checkout/.git' ]; then
            cd '$mac_checkout'
            git fetch --quiet '$mac_checkout.bundle' '$branch'
            git checkout --quiet -B '$branch' FETCH_HEAD
            git reset --quiet --hard
            git clean --quiet -fd
        else
            git clone --quiet --branch '$branch' '$mac_checkout.bundle' '$mac_checkout'
        fi
        rm -f '$mac_checkout.bundle'"
    echo "Checked out $branch at $(git rev-parse --short HEAD) in $mac_host:$mac_checkout"
fi
echo "Build there with: ssh $mac_host 'cd $mac_checkout && . tools/mac-env.sh && livetree task --medium -- cargo build --locked -j 2'"
