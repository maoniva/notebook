#!/bin/sh
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)

nextest_version=0.9.152
nextest_sha256=2fadf57df4243e691f088ee3bff4f4ab9af16da0c95a1db84b5cb1685e098a76
simulator_target=aarch64-apple-ios-sim
device_target=aarch64-apple-ios

if ! xcrun --sdk iphonesimulator --show-sdk-path >/dev/null 2>&1; then
    echo "Xcode and its iOS simulator SDK are missing: install Xcode and run this script again" >&2
    exit 1
fi
echo "Xcode: $(xcodebuild -version | head -n 1)"

rustup_command=$(command -v rustup || true)
if [ -z "$rustup_command" ] && [ -x /opt/homebrew/bin/rustup ]; then
    rustup_command=/opt/homebrew/bin/rustup
fi
if [ -z "$rustup_command" ]; then
    echo "rustup is missing: install it with 'brew install rustup' or from https://rustup.rs and run this script again" >&2
    exit 1
fi
toolchain=$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$repository_root/rust-toolchain.toml")
(cd "$repository_root" && "$rustup_command" toolchain install --no-self-update)
"$rustup_command" target add --toolchain "$toolchain" "$simulator_target" "$device_target"
toolchain_bin=$(dirname "$("$rustup_command" which --toolchain "$toolchain" cargo)")

cargo_bin="${CARGO_HOME:-$HOME/.cargo}/bin"
mkdir -p "$cargo_bin"
installed_nextest=$("$cargo_bin/cargo-nextest" nextest --version 2>/dev/null | sed -n "s/^release: //p" || true)
if [ "$installed_nextest" = "$nextest_version" ]; then
    echo "cargo-nextest $nextest_version: present"
else
    echo "Installing cargo-nextest $nextest_version"
    archive_name="cargo-nextest-$nextest_version-universal-apple-darwin.tar.gz"
    download_folder=$(mktemp -d)
    trap 'rm -rf "$download_folder"' EXIT
    curl -sSfL -o "$download_folder/$archive_name" \
        "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$nextest_version/$archive_name"
    echo "$nextest_sha256  $download_folder/$archive_name" | shasum -a 256 --check --quiet
    tar -xzf "$download_folder/$archive_name" -C "$download_folder"
    install -m 0755 "$download_folder/cargo-nextest" "$cargo_bin/cargo-nextest"
fi

. "$repository_root/tools/skia-binaries.sh"
fetch_skia_binaries
set_skia_binaries_url "${CARGO_HOME:-$HOME/.cargo}/config.toml"

echo "Setup done. Put the pinned toolchain first on the PATH of every shell that builds, since a cargo that is not"
echo "rustup's own ignores rust-toolchain.toml:"
echo "  export PATH=$toolchain_bin:$cargo_bin:\$PATH"
