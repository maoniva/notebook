#!/bin/sh
# Installs what the checks of .github/workflows/checks.yml need into the Ubuntu container a job runs in, as root:
# the system packages, the fonts this machine has, so that text falls back to the same faces as on the owner's
# Linux machine, rustup with the toolchain of rust-toolchain.toml, and cargo-nextest. The packages come from Ubuntu's
# archive as it stood on archive_snapshot (snapshot.ubuntu.com), when it held the Linux machine's Mesa and FreeType,
# since the archive itself moves on: on 9 December 2026 it held Mesa 26.2.4 where the Linux machine has 26.0.8. A
# pin above every other source takes what the job installed from the archive of today, git before the checkout, back
# to the snapshot's versions, so the two never mix. The snapshot service answers some requests with 500 or 502, so
# every fetch is tried again. It
# prints the versions of Mesa, FreeType and the fonts, which the stored images and the end-to-end frames depend on,
# and fails when Mesa or FreeType is not the release named below. Move the snapshot and the releases together with
# the Linux machine's own update.
#
# Usage: tools/setup-ci-linux.sh
set -eu

archive_snapshot=20261201T000000Z
mesa_release=26.0.8
freetype_release=2.14.2

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/install-nextest.sh"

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
cat >/etc/apt/sources.list.d/ubuntu.sources <<SOURCES
Types: deb
URIs: https://snapshot.ubuntu.com/ubuntu/$archive_snapshot
Suites: resolute resolute-updates resolute-security
Components: main universe
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
SOURCES
rm -f /etc/apt/sources.list
cat >/etc/apt/preferences.d/archive-snapshot <<PREFERENCES
Package: *
Pin: origin snapshot.ubuntu.com
Pin-Priority: 1001
PREFERENCES
cat >/etc/apt/apt.conf.d/80-snapshot-retries <<RETRIES
Acquire::Retries "8";
Acquire::Retries::Delay::Maximum "30";
RETRIES
index_tries=0
until apt-get update -qq; do
    index_tries=$((index_tries + 1))
    [ "$index_tries" -lt 4 ] || { echo "the snapshot's package lists could not be read" >&2; exit 1; }
    echo "snapshot.ubuntu.com failed to serve a package list; trying again" >&2
    sleep 20
done
apt-get dist-upgrade -y -qq --allow-downgrades >/dev/null
apt-get install -y -qq --no-install-recommends $system_packages >/dev/null
echo "Versions the stored images depend on:"
dpkg-query -W -f '  ${Package} ${Version}\n' mesa-vulkan-drivers libfreetype6 libfontconfig1 fonts-noto-color-emoji \
    fonts-noto-cjk fonts-noto-core fonts-dejavu-core
refuse_other_release() {
    found_release=$(dpkg-query -W -f '${Version}' "$1" | sed 's/^[0-9]*://; s/[-+].*//')
    [ "$found_release" = "$2" ] || {
        echo "$1 is release $found_release here, where the Linux machine has $2; update both together" >&2
        exit 1
    }
}
refuse_other_release mesa-vulkan-drivers "$mesa_release"
refuse_other_release libfreetype6 "$freetype_release"

git config --global --add safe.directory "$repository_root"

cargo_home=${CARGO_HOME:-$HOME/.cargo}
if ! command -v rustup >/dev/null 2>&1; then
    curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
fi
PATH=$cargo_home/bin:$PATH
(cd "$repository_root" && rustup toolchain install --no-self-update)
[ -z "${GITHUB_PATH:-}" ] || echo "$cargo_home/bin" >>"$GITHUB_PATH"

install_nextest "$cargo_home/bin"
echo "Setup for the checks done"
