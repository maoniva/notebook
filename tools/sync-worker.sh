#!/bin/sh
# The sync Worker in services/sync, on its own toolchain of Node, pnpm and wrangler (ADR 0018). `test` installs the
# locked packages, checks the types and runs the Worker's own tests under Miniflare; `dev` starts the Worker under
# `wrangler dev` on 127.0.0.1, with its state in /var/tmp/notebook-rust/sync-worker/<run>/; `contract` starts the
# Worker's test build the same way on a free port and runs against it the contract scenarios of `sync-test-server`,
# the tests of `notebook-sync-net` that need it (the scenarios through the network client, and its sync threads), and,
# when it is given no arguments to pass on, two real desktop programs syncing through it
# (tools/sync-two-programs-linux.sh).
# Run it through `livetree task sync-worker-test`, `sync-worker-dev` and `sync-worker`.
#
# Usage: tools/sync-worker.sh test [vitest argument ...]
#        tools/sync-worker.sh dev [--run <name>] [--port <port>]
#        tools/sync-worker.sh contract [cargo nextest argument ...]
set -eu

worker_folder="$(cd "$(dirname "$0")/.." && pwd)/services/sync"
state_root=/var/tmp/notebook-rust/sync-worker

usage() {
    sed -n 's/^# Usage: //p; s/^#        /       /p' "$0" >&2
    exit 2
}

install_packages() {
    if ! command -v pnpm >/dev/null 2>&1; then
        echo "sync-worker: pnpm is not on PATH; tools/setup-linux.sh installs Node and pnpm" >&2
        exit 1
    fi
    pnpm --dir "$worker_folder" install --frozen-lockfile --reporter=silent
}

run_tests() {
    install_packages
    pnpm --dir "$worker_folder" run typecheck
    pnpm --dir "$worker_folder" exec vitest run "$@"
}

run_dev() {
    run_name=$(date -u +%Y%m%dT%H%M%SZ)-$$
    port=8787
    while [ $# -gt 0 ]; do
        case "$1" in
            --run) run_name=$2; shift 2 ;;
            --port) port=$2; shift 2 ;;
            *) usage ;;
        esac
    done
    state="$state_root/$run_name"
    mkdir -p "$state"
    install_packages
    echo "sync-worker: http://127.0.0.1:$port, state in $state"
    cd "$worker_folder"
    exec pnpm exec wrangler dev --local --ip 127.0.0.1 --port "$port" --persist-to "$state" \
        --show-interactive-dev-session=false
}

free_port() {
    python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'
}

run_contract() {
    repository="$(cd "$(dirname "$0")/.." && pwd)"
    state="$state_root/contract-$(date -u +%Y%m%dT%H%M%SZ)-$$"
    port=$(free_port)
    mkdir -p "$state"
    install_packages
    (
        cd "$worker_folder"
        exec pnpm exec wrangler dev test/Worker/Entry.ts --local --ip 127.0.0.1 --port "$port" \
            --persist-to "$state/objects" --show-interactive-dev-session=false
    ) >"$state/wrangler.log" 2>&1 &
    worker=$!
    trap 'kill "$worker" 2>/dev/null; wait "$worker" 2>/dev/null' EXIT
    waited=0
    until curl -sf "http://127.0.0.1:$port/health" >/dev/null 2>&1; do
        if ! kill -0 "$worker" 2>/dev/null || [ "$waited" -ge 120 ]; then
            echo "sync-worker: the Worker did not answer on 127.0.0.1:$port; its log is $state/wrangler.log" >&2
            exit 1
        fi
        sleep 0.5
        waited=$((waited + 1))
    done
    echo "sync-worker: the Worker's test build on http://127.0.0.1:$port, state in $state"
    cd "$repository"
    if NOTEBOOK_SYNC_WORKER="http://127.0.0.1:$port" cargo nextest run --locked --profile sync-worker \
        -p sync-test-server -p notebook-sync-net "$@" \
        && { [ $# -gt 0 ] || tools/sync-two-programs-linux.sh "http://127.0.0.1:$port" "$state/two-programs"; }; then
        kill "$worker" 2>/dev/null
        wait "$worker" 2>/dev/null || true
        trap - EXIT
        rm -rf "$state"
    else
        echo "sync-worker: the contract failed against the Worker; its state and log are kept in $state" >&2
        exit 1
    fi
}

[ $# -gt 0 ] || usage
command_name=$1
shift
case "$command_name" in
    test) run_tests "$@" ;;
    dev) run_dev "$@" ;;
    contract) run_contract "$@" ;;
    *) usage ;;
esac
