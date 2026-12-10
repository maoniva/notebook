# Sourced by tools/setup-linux.sh and tools/setup-ci-linux.sh: `install_nextest <bin folder>` downloads the pinned
# release of cargo-nextest, checks the archive against its checksum and installs it into the folder.
nextest_version=0.9.152
nextest_sha256=d039b43c3e0958441b6ad0a39c8884d018b3d2e8fb9928f209074b1100b5e17a

install_nextest() {
    nextest_archive="cargo-nextest-$nextest_version-x86_64-unknown-linux-gnu.tar.gz"
    nextest_download_folder=$(mktemp -d)
    curl -sSfL -o "$nextest_download_folder/$nextest_archive" \
        "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$nextest_version/$nextest_archive"
    echo "$nextest_sha256  $nextest_download_folder/$nextest_archive" | sha256sum --check --quiet || {
        rm -rf "$nextest_download_folder"
        return 1
    }
    tar -xzf "$nextest_download_folder/$nextest_archive" -C "$nextest_download_folder"
    install -m 0755 "$nextest_download_folder/cargo-nextest" "$1/cargo-nextest"
    rm -rf "$nextest_download_folder"
}
