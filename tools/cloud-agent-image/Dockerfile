# The image a cloud agent builds and tests in: the image of the checks (tools/ci-image/Dockerfile) with every crate from
# the registry fetched and compiled in /notebook/target, so that a new session compiles only the workspace's own
# crates. `.github/workflows/cloud-agent-image.yml` builds it, and `tools/cloud-agent.sh` runs commands in it.
ARG CHECKS_IMAGE
FROM ${CHECKS_IMAGE} AS compiled
ENV CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
WORKDIR /notebook
COPY . .
RUN cargo fetch --locked \
    && cargo clippy --locked --workspace --all-targets \
    && cargo nextest run --locked --workspace --no-run \
    && cargo build --locked --package xtask \
    && cargo clean --workspace \
    && du -sh target /usr/local/cargo/registry

FROM ${CHECKS_IMAGE}
ENV CARGO_PROFILE_DEV_DEBUG=0
RUN git config --system --add safe.directory /notebook
COPY --from=compiled /usr/local/cargo/registry /usr/local/cargo/registry
COPY --from=compiled /notebook/target /notebook/target
WORKDIR /notebook
