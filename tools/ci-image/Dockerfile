# The image the jobs of .github/workflows/checks.yml run in, all but `image` and `commit-messages`: Ubuntu 26.04 with the system packages, Mesa at the
# Linux machine's version, the fonts, the toolchain of rust-toolchain.toml and cargo-nextest, all installed by
# tools/setup-ci-linux.sh. The `image` job builds it only when the registry lacks the tag that the hash of this file,
# that script, tools/install-nextest.sh and rust-toolchain.toml names, so a run of the checks downloads nothing from
# Ubuntu's archive.
FROM ubuntu:resolute-20261123
LABEL org.opencontainers.image.source=https://github.com/maoniva/notebook
ENV RUSTUP_HOME=/usr/local/rustup \
    CARGO_HOME=/usr/local/cargo \
    PATH=/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
COPY rust-toolchain.toml /image/
COPY tools/setup-ci-linux.sh tools/install-nextest.sh /image/tools/
RUN /image/tools/setup-ci-linux.sh \
    && rm -rf /image /var/lib/apt/lists/* /etc/apt/sources.list.d/archive-snapshot.sources
