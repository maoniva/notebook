# Sourced by tools/setup-linux.sh, tools/setup-mac.sh, tools/sync-mac.sh and tools/cloud-agent-image/Dockerfile after
# they set repository_root. Skia's prebuilt files, which skia-bindings' build script would otherwise download from
# GitHub on a cold build, are kept in one folder outside the checkout that every worktree shares, and every build reads
# them from there through SKIA_BINARIES_URL, set in cargo's own configuration, so that no build needs the network.
#
# tools/skia-binaries.sha256 names every file kept, with its checksum: for Linux, the Mac, the iPhone and the simulator,
# one file with Skia's processor target alone, which a build without a graphics card feature reads, and one with Ganesh
# on the platform's graphics library, and one with Graphite on it in place of Ganesh, which only the Graphite comparison
# builds (docs/tasks.md). The release is the version of skia-bindings in Cargo.lock.
#
# `fetch_skia_binaries` downloads each file not yet in the folder and checks every file against its checksum, refusing
# one that differs and naming it; `fetch_skia_binaries <platform>` keeps to the files whose platform starts with that,
# such as x86_64-unknown-linux-gnu. `set_skia_binaries_url <cargo config file>` points SKIA_BINARIES_URL at the folder
# in that file's [env] table, in place of the value that table held, leaving the rest of the file as it was.
#
# The folder is in the home folder, not under /var/tmp, whose files systemd-tmpfiles deletes 30 days after they were
# last used, which would leave a cold build with no file to read.

skia_binaries_folder=${NOTEBOOK_SKIA_FOLDER:-${XDG_DATA_HOME:-$HOME/.local/share}/notebook-rust-skia}
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$skia_binaries_folder"
skia_binaries_list=$repository_root/tools/skia-binaries.sha256
skia_release=$(sed -n '/^name = "skia-bindings"$/{n;s/^version = "\(.*\)"$/\1/p;}' "$repository_root/Cargo.lock")
[ -n "$skia_release" ] || { echo "Cargo.lock names no version of skia-bindings" >&2; exit 1; }
skia_release_folder=$skia_binaries_folder/$skia_release

skia_file_checksum() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    else
        shasum -a 256 "$1" | cut -d ' ' -f 1
    fi
}

# Exits with failure, naming the file, when the checksum of $1 is not $2.
refuse_changed_skia_file() {
    skia_checksum_found=$(skia_file_checksum "$1")
    [ "$skia_checksum_found" = "$2" ] || {
        echo "Refused: $1 has the checksum $skia_checksum_found, where tools/skia-binaries.sha256 names $2" >&2
        return 1
    }
}

fetch_skia_binaries() {
    skia_platform=${1:-}
    mkdir -p "$skia_release_folder"
    skia_files_fetched=0
    skia_files_checked=0
    while read -r skia_checksum skia_file_name; do
        case $skia_file_name in
            *"-$skia_platform"*) ;;
            *) continue ;;
        esac
        skia_file=$skia_release_folder/$skia_file_name
        if [ ! -f "$skia_file" ]; then
            curl -sSfL -o "$skia_file.part" \
                "https://github.com/rust-skia/skia-binaries/releases/download/$skia_release/$skia_file_name"
            refuse_changed_skia_file "$skia_file.part" "$skia_checksum" || { rm -f "$skia_file.part"; exit 1; }
            mv "$skia_file.part" "$skia_file"
            skia_files_fetched=$((skia_files_fetched + 1))
        fi
        refuse_changed_skia_file "$skia_file" "$skia_checksum" || {
            echo "Delete it and run this script again to download it anew" >&2
            exit 1
        }
        skia_files_checked=$((skia_files_checked + 1))
    done <"$skia_binaries_list"
    [ "$skia_files_checked" -gt 0 ] || {
        echo "tools/skia-binaries.sha256 names no file for $skia_platform" >&2
        exit 1
    }
    echo "Skia's prebuilt files of release $skia_release: $skia_files_checked checked," \
        "$skia_files_fetched downloaded, in $skia_release_folder"
}

set_skia_binaries_url() {
    skia_config=$1
    skia_url_line="SKIA_BINARIES_URL = \"file://$skia_binaries_folder/{tag}/skia-binaries-{key}.tar.gz\""
    mkdir -p "$(dirname "$skia_config")"
    touch "$skia_config"
    awk -v url_line="$skia_url_line" '
        /^[ \t]*\[/ { in_env = ($0 ~ /^[ \t]*\[[ \t]*env[ \t]*\][ \t]*(#.*)?$/) }
        in_env && /^[ \t]*SKIA_BINARIES_URL[ \t]*=/ { next }
        { print }
        in_env && !written && /^[ \t]*\[/ { print url_line; written = 1 }
        END { if (!written) { if (NR > 0) print ""; print "[env]"; print url_line } }
    ' "$skia_config" >"$skia_config.new"
    mv "$skia_config.new" "$skia_config"
    echo "Builds read Skia's prebuilt files from $skia_binaries_folder ($skia_config)"
}
