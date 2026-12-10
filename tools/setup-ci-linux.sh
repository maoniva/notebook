#!/bin/sh
# Installs what the checks of .github/workflows/checks.yml need into the Ubuntu container a job runs in, as root:
# the system packages, the fonts this machine has, so that text falls back to the same faces as on the owner's
# Linux machine, rustup with the toolchain of rust-toolchain.toml, and cargo-nextest. Mesa's packages come at the
# Linux machine's version, mesa_version, from Ubuntu's archive as it stood on archive_snapshot (snapshot.ubuntu.com),
# since the archive itself moves on: on 9 December 2026 it held Mesa 26.2.4 where the Linux machine has 26.0.8.
# Everything else comes from the archive of today, since the snapshot service is slow and answers some requests with
# 500, 502 or 503: on 9 December 2026 fetching every package from it took an hour and failed. A failed fetch is
# tried again. It prints the versions of Mesa, FreeType and the fonts, which the stored images and the end-to-end
# frames depend on, and fails when Mesa or FreeType is not the release named below. Move them together with the
# Linux machine's own update. With --instruction-counts it installs only what `cargo xtask instruction-counts` needs,
# for the job of that name: the packages that build the test host's program, the fonts, and Valgrind, with no Mesa
# and nothing that draws or shows a window, so it fetches nothing from the snapshot.
#
# Usage: tools/setup-ci-linux.sh [--instruction-counts]
set -eu

case "${1:-}" in
    "") for_instruction_counts=no ;;
    --instruction-counts) for_instruction_counts=yes ;;
    *) echo "usage: tools/setup-ci-linux.sh [--instruction-counts]" >&2; exit 2 ;;
esac

archive_snapshot=20261201T000000Z
mesa_version=26.0.8-1ubuntu0.3
mesa_packages="mesa-vulkan-drivers mesa-libgallium libgl1-mesa-dri libegl-mesa0 libglx-mesa0 libgbm1"
mesa_release=26.0.8
freetype_release=2.14.2

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/install-nextest.sh"

building_packages="
build-essential
pkg-config
clang
git
curl
ca-certificates
xz-utils
zstd
python3
libfontconfig-dev
libfreetype-dev
"

font_packages="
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

display_packages="
python3-gi
python3-pil
libwayland-dev
libxkbcommon-dev
libxkbcommon-x11-0
libvulkan-dev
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
        [ "$apt_tries" -lt 4 ] || { echo "apt-get $1 failed $apt_tries times" >&2; exit 1; }
        echo "apt-get $1 failed; trying again with what it fetched" >&2
        sleep 20
    done
}
install_for_instruction_counts() {
    try_apt update -qq
    try_apt install -y -qq --no-install-recommends $building_packages $font_packages valgrind >/dev/null
    valgrind --version
}

install_for_the_checks() {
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
    try_apt update -qq
    try_apt install -y -qq --no-install-recommends $building_packages $font_packages $display_packages >/dev/null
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
}

if [ "$for_instruction_counts" = yes ]; then
    install_for_instruction_counts
else
    install_for_the_checks
fi

git config --global --add safe.directory "$repository_root"

cargo_home=${CARGO_HOME:-$HOME/.cargo}
if ! command -v rustup >/dev/null 2>&1; then
    curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain none
fi
PATH=$cargo_home/bin:$PATH
(cd "$repository_root" && rustup toolchain install --no-self-update)
[ -z "${GITHUB_PATH:-}" ] || echo "$cargo_home/bin" >>"$GITHUB_PATH"

[ "$for_instruction_counts" = yes ] || install_nextest "$cargo_home/bin"
echo "Setup for the checks done"
