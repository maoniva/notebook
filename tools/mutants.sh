#!/bin/sh
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/worktree-scratch-folder.sh"

if ! cargo mutants --version >/dev/null 2>&1; then
    echo "mutants: cargo-mutants is missing; run tools/setup-linux.sh" >&2
    exit 1
fi
case " $* " in
    *" -p "* | *" --package "* | *" --package="* | *" -f "* | *" --file "* | *" --file="* | *" --list "*) ;;
    *)
        echo "mutants: name a crate, as livetree task mutants -- -p <crate>, or a file with -f; the whole workspace" \
            "takes hours" >&2
        exit 2
        ;;
esac

copies_folder=$worktree_scratch_folder/mutants
mkdir -p "$copies_folder"
cd "$repository_root"
TMPDIR=$copies_folder exec cargo mutants --test-tool nextest --timeout 300 --output target/mutants "$@"
