#!/bin/sh
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)

system_packages="
build-essential
pkg-config
libwayland-dev
libxkbcommon-dev
libvulkan-dev
mesa-vulkan-drivers
xdotool
xclip
xvfb
ffmpeg
dbus-daemon
ibus
ibus-libpinyin
gnome-shell
python3-gi
python3-pil
clang
llvm
zip
openssl
curl
"

nextest_version=0.9.152
nextest_sha256=d039b43c3e0958441b6ad0a39c8884d018b3d2e8fb9928f209074b1100b5e17a
mutants_version=27.1.0
mutants_sha256=dfe6dc37d0342c891d2829b5a695aa57c2d0edecef7e7d0399a30cc6e206411e
rcodesign_version=0.29.0
rcodesign_sha256=dbe85cedd8ee4217b64e9a0e4c2aef92ab8bcaaa41f20bde99781ff02e600002

missing_packages=""
for package in $system_packages; do
    if ! dpkg-query -W -f='${Status}' "$package" 2>/dev/null | grep -q "install ok installed"; then
        missing_packages="$missing_packages $package"
    fi
done
if [ -n "$missing_packages" ]; then
    echo "Installing system packages:$missing_packages"
    sudo apt-get -o DPkg::Lock::Timeout=600 update
    sudo apt-get -o DPkg::Lock::Timeout=600 install -y $missing_packages
else
    echo "System packages: all present"
fi

if ! command -v rustup >/dev/null 2>&1; then
    echo "rustup is missing: install it from https://rustup.rs and run this script again" >&2
    exit 1
fi
(cd "$repository_root" && rustup toolchain install --no-self-update)

cargo_bin="${CARGO_HOME:-$HOME/.cargo}/bin"
installed_nextest=$(cd "$repository_root" && cargo nextest --version 2>/dev/null | sed -n "s/^release: //p" || true)
if [ "$installed_nextest" = "$nextest_version" ]; then
    echo "cargo-nextest $nextest_version: present"
else
    echo "Installing cargo-nextest $nextest_version"
    archive_name="cargo-nextest-$nextest_version-x86_64-unknown-linux-gnu.tar.gz"
    download_folder=$(mktemp -d)
    trap 'rm -rf "$download_folder"' EXIT
    curl -sSfL -o "$download_folder/$archive_name" \
        "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-$nextest_version/$archive_name"
    echo "$nextest_sha256  $download_folder/$archive_name" | sha256sum --check --quiet
    tar -xzf "$download_folder/$archive_name" -C "$download_folder"
    install -m 0755 "$download_folder/cargo-nextest" "$cargo_bin/cargo-nextest"
fi

installed_mutants=$(cargo mutants --version 2>/dev/null | sed -n "s/^cargo-mutants //p" || true)
if [ "$installed_mutants" = "$mutants_version" ]; then
    echo "cargo-mutants $mutants_version: present"
else
    echo "Installing cargo-mutants $mutants_version, which livetree task mutants runs"
    mutants_archive=cargo-mutants-x86_64-unknown-linux-gnu.tar.gz
    mutants_download_folder=$(mktemp -d)
    trap 'rm -rf "${download_folder:-}" "$mutants_download_folder"' EXIT
    curl -sSfL -o "$mutants_download_folder/$mutants_archive" \
        "https://github.com/sourcefrog/cargo-mutants/releases/download/v$mutants_version/$mutants_archive"
    echo "$mutants_sha256  $mutants_download_folder/$mutants_archive" | sha256sum --check --quiet
    tar -xzf "$mutants_download_folder/$mutants_archive" -C "$mutants_download_folder"
    install -m 0755 "$mutants_download_folder/cargo-mutants" "$cargo_bin/cargo-mutants"
fi

installed_rcodesign=$(rcodesign --version 2>/dev/null | sed -n "s/^apple-codesign //p" || true)
if [ "$installed_rcodesign" = "$rcodesign_version" ]; then
    echo "rcodesign $rcodesign_version: present"
else
    echo "Installing rcodesign $rcodesign_version, which signs the iPhone app on Linux"
    archive_folder="apple-codesign-$rcodesign_version-x86_64-unknown-linux-musl"
    releases=https://github.com/indygreg/apple-platform-rs/releases/download
    rcodesign_download_folder=$(mktemp -d)
    trap 'rm -rf "${download_folder:-}" "${mutants_download_folder:-}" "$rcodesign_download_folder"' EXIT
    curl -sSfL -o "$rcodesign_download_folder/$archive_folder.tar.gz" \
        "$releases/apple-codesign%2F$rcodesign_version/$archive_folder.tar.gz"
    echo "$rcodesign_sha256  $rcodesign_download_folder/$archive_folder.tar.gz" | sha256sum --check --quiet
    tar -xzf "$rcodesign_download_folder/$archive_folder.tar.gz" -C "$rcodesign_download_folder"
    install -m 0755 "$rcodesign_download_folder/$archive_folder/rcodesign" "$cargo_bin/rcodesign"
fi

node_major_wanted=24
pnpm_version=$(sed -n 's/.*"packageManager": "pnpm@\([0-9.]*\)".*/\1/p' "$repository_root/services/sync/package.json")
node_major=$(node --version 2>/dev/null | sed -n 's/^v\([0-9]*\)\..*/\1/p' || true)
if [ -z "$node_major" ] || [ "$node_major" -lt "$node_major_wanted" ]; then
    echo "Node $node_major_wanted or later is missing, which the sync Worker needs: install it, for example with nvm, and run this script again" >&2
    exit 1
fi
if [ "$(pnpm --version 2>/dev/null || true)" = "$pnpm_version" ]; then
    echo "pnpm $pnpm_version: present"
else
    echo "Installing pnpm $pnpm_version, which runs the sync Worker's tests"
    npm install --global --silent "pnpm@$pnpm_version"
fi

primary_checkout=$(dirname "$(git -C "$repository_root" rev-parse --path-format=absolute --git-common-dir)")
trim_folder=$HOME/.local/share/notebook-rust-builds
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$trim_folder"
systemd_user_folder=${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user
mkdir -p "$trim_folder" "$systemd_user_folder"
install -m 0755 "$repository_root/tools/trim-build-folders.py" "$trim_folder/trim-build-folders.py"
cat >"$systemd_user_folder/notebook-rust-trim-build-folders.service" <<EOF
[Unit]
Description=Trim the build folders of notebook-rust's checkouts

[Service]
Type=oneshot
Nice=19
IOSchedulingClass=idle
ExecStart=/usr/bin/python3 $trim_folder/trim-build-folders.py --repository $primary_checkout
EOF
cat >"$systemd_user_folder/notebook-rust-trim-build-folders.timer" <<EOF
[Unit]
Description=Trim the build folders of notebook-rust's checkouts every day

[Timer]
OnCalendar=*-*-* 04:00
RandomizedDelaySec=30m
Persistent=true

[Install]
WantedBy=timers.target
EOF
systemctl --user daemon-reload
systemctl --user enable --now notebook-rust-trim-build-folders.timer >/dev/null 2>&1
echo "Build folders are trimmed every day at 04:00 (notebook-rust-trim-build-folders.timer)"

. "$repository_root/tools/skia-binaries.sh"
fetch_skia_binaries
set_skia_binaries_url "${CARGO_HOME:-$HOME/.cargo}/config.toml"

git -C "$repository_root" config core.hooksPath .githooks
echo "Pushes to main and phase branches run livetree task verify first, or only the docs checks for a push of Markdown files, and the real Worker's tests of notebook-sync-net for a push that changes sync code (.githooks/pre-push)"
echo "Commits are refused when the message keeps git's list of conflicted files, or when a stored image or a script's expect line changes without a line Expected value: saying why (.githooks/commit-msg)"

echo "Setup done"
