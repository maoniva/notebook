#!/bin/sh
# The sync Worker in services/sync, on its own toolchain of Node, pnpm and wrangler (ADR 0018). `test` installs the
# locked packages, checks the types and runs the Worker's own tests under Miniflare; `dev` starts the Worker under
# `wrangler dev` on 127.0.0.1, with its state in /var/tmp/notebook-rust/sync-worker/<run>/. Run it through
# `livetree task sync-worker-test` and `livetree task sync-worker-dev`.
#
# Usage: tools/sync-worker.sh test [vitest argument ...]
#        tools/sync-worker.sh dev [--run <name>] [--port <port>]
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

[ $# -gt 0 ] || usage
command_name=$1
shift
case "$command_name" in
    test) run_tests "$@" ;;
    dev) run_dev "$@" ;;
    *) usage ;;
esac
