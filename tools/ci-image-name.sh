#!/bin/sh
# Prints the name of the image the checks run in, from the files that build it, for .github/workflows/checks.yml and
# .github/workflows/cloud-agent-image.yml.
set -eu

cd "$(dirname "$0")/.."
tag=$(cat tools/ci-image/Dockerfile tools/setup-ci-linux.sh tools/install-nextest.sh rust-toolchain.toml |
    sha256sum | cut -c1-16)
echo "ghcr.io/maoniva/notebook/checks:$tag"
