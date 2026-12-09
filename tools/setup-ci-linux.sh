#!/bin/sh
# Installs what the checks of .github/workflows/checks.yml need into the Ubuntu container a job runs in, as root:
# the system packages, the fonts this machine has, so that text falls back to the same faces as on the owner's
# Linux machine, rustup with the toolchain of rust-toolchain.toml, and cargo-nextest. It prints the versions of
# Mesa, FreeType and the fonts, which the stored images and the end-to-end frames depend on.
#
# Usage: tools/setup-ci-linux.sh
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/nextest-version.sh"

system_packages="
build-essential
pkg-config
clang
git
curl
ca-certificates
xz-utils
zstd
python3
python3-gi
python3-pil
libwayland-dev
libxkbcommon-dev
libxkbcommon-x11-0
libvulkan-dev
libfontconfig-dev
libfreetype-dev
mesa-vulkan-drivers
xvfb
xdotool
xclip
dbus
dbus-daemon
dbus-bin
ibus
ibus-libpinyin
gir1.2-ibus-1.0
fonts-dejavu-core
fonts-droid-fallback
fonts-liberation
fonts-noto-cjk
fonts-noto-color-emoji
fonts-noto-core
fonts-noto-mono
fonts-ubuntu
fonts-urw-base35
"

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends $system_packages >/dev/null
echo "Versions the stored images depend on:"
dpkg-query -W -f '  ${Package} ${Version}\n' mesa-vulkan-drivers libfreetype6 libfontconfig1 fonts-noto-color-emoji \
    fonts-noto-cjk fonts-noto-core fonts-dejavu-core

git config --global --add safe.directory "$repository_root"

cargo_home=${CARGO_HOME:-$HOME/.cargo}
if ! command -v rustup >/dev/null 2>&1; then
    curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
fi
PATH=$cargo_home/bin:$PATH
(cd "$repository_root" && rustup toolchain install --no-self-update)
[ -z "${GITHUB_PATH:-}" ] || echo "$cargo_home/bin" >>"$GITHUB_PATH"

archive_name="cargo-nextest-$nextest_version-x86_64-unknown-linux-gnu.tar.gz"
download_folder=$(mktemp -d)
trap 'rm -rf "$download_folder"' EXIT
curl -sSfL -o "$download_folder/$archive_name" \
    "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$nextest_version/$archive_name"
echo "$nextest_sha256  $download_folder/$archive_name" | sha256sum --check --quiet
tar -xzf "$download_folder/$archive_name" -C "$download_folder"
install -m 0755 "$download_folder/cargo-nextest" "$cargo_home/bin/cargo-nextest"
echo "Setup for the checks done"
