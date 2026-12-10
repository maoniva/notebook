#!/bin/sh
# Builds the image the checks of .github/workflows/checks.yml run in (tools/ci-image/Dockerfile), as root: the system
# packages, the fonts this machine has, so that text falls back to the same faces as on the owner's Linux machine,
# Valgrind, for the instruction counts of #621, rustup with the toolchain of rust-toolchain.toml, and cargo-nextest.
# Mesa's packages come at the Linux machine's version, mesa_version, from Ubuntu's archive as it stood on
# archive_snapshot (snapshot.ubuntu.com), since the archive itself moves on: on 9 December 2026 it held Mesa 26.2.4
# where the Linux machine has 26.0.8. Everything else comes from the archive of today, since the snapshot service is
# slow and answers many requests with 500, 502 or 503. A failed fetch, an index among them, makes apt-get fail, and a
# failed apt-get runs again, up to 10 times a minute apart; the image is built again only when what builds it changes.
# It prints the versions of Mesa, FreeType and the fonts, which the stored images and the end-to-end frames depend on,
# and fails when Mesa or FreeType is not the release named below. Move them together with the Linux machine's own
# update.
#
# Usage: tools/setup-ci-linux.sh, run by `docker build`; the image sets RUSTUP_HOME, CARGO_HOME and PATH.
set -eu

archive_snapshot=20261201T000000Z
mesa_version=26.0.8-1ubuntu0.3
mesa_packages="mesa-vulkan-drivers mesa-libgallium libgl1-mesa-dri libegl-mesa0 libglx-mesa0 libgbm1"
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
valgrind
"

export DEBIAN_FRONTEND=noninteractive
cat >/etc/apt/apt.conf.d/80-retries <<RETRIES
Acquire::Retries "8";
Acquire::Retries::Delay::Maximum "30";
RETRIES
try_apt() {
    apt_tries=0
    until apt-get "$@"; do
        apt_tries=$((apt_tries + 1))
        [ "$apt_tries" -lt 10 ] || { echo "apt-get $1 failed $apt_tries times" >&2; exit 1; }
        echo "apt-get $1 failed; trying again with what it fetched" >&2
        sleep 60
    done
}
try_apt update -qq --error-on=any
try_apt install -y -qq --no-install-recommends ca-certificates >/dev/null
cat >/etc/apt/sources.list.d/archive-snapshot.sources <<SOURCES
Types: deb
URIs: https://snapshot.ubuntu.com/ubuntu/$archive_snapshot
Suites: resolute-updates
Components: main
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
SOURCES
{
    echo "Package: *"
    echo "Pin: origin snapshot.ubuntu.com"
    echo "Pin-Priority: 100"
    echo
    echo "Package: $mesa_packages"
    echo "Pin: version $mesa_version"
    echo "Pin-Priority: 1001"
} >/etc/apt/preferences.d/mesa-of-the-linux-machine
try_apt update -qq --error-on=any
try_apt install -y -qq --no-install-recommends $system_packages >/dev/null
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

cargo_home=${CARGO_HOME:-$HOME/.cargo}
curl -sSf --retry 8 https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
PATH=$cargo_home/bin:$PATH
(cd "$repository_root" && rustup toolchain install --no-self-update)
install_nextest "$cargo_home/bin"
echo "Setup for the checks done"
