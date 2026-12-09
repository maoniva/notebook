#!/bin/sh
# The sync Worker in services/sync, on its own toolchain of Node, pnpm and wrangler (ADR 0018). `test` installs the
# locked packages, checks the types and runs the Worker's own tests under Miniflare; `dev` starts the Worker under
# `wrangler dev` on 127.0.0.1, with its state in <worktree scratch folder>/sync-worker/<run>/; `contract` starts the
# Worker's test build the same way on a free port and runs against it the contract scenarios of `sync-test-server`,
# the tests of `notebook-sync-net` that need it (the scenarios through the network client, and its sync threads), and,
# when it is given no arguments to pass on, two real desktop programs syncing through it
# (tools/sync-two-programs-linux.sh); `network-client` starts one Worker the same way and runs against it only the
# tests of `notebook-sync-net` that need it, with no display, which a pull request that changes sync code runs
# (.github/workflows/checks.yml).
# Run it through `livetree task sync-worker-test`, `sync-worker-dev`, `sync-worker` and `sync-worker-network-client`.
#
# Usage: tools/sync-worker.sh test [vitest argument ...]
#        tools/sync-worker.sh dev [--run <name>] [--port <port>]
#        tools/sync-worker.sh contract [cargo nextest argument ...]
#        tools/sync-worker.sh network-client [cargo nextest argument ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
. "$repository_root/tools/worktree-scratch-folder.sh"
worker_folder="$repository_root/services/sync"
state_root=$worktree_scratch_folder/sync-worker

# The process groups of the Workers this run started. Each Worker runs as pnpm, wrangler under it and workerd under
# that, so a Worker is stopped by signalling its whole group; stopping pnpm alone leaves wrangler and workerd running.
worker_groups=""

stop_workers() {
    for group in $worker_groups; do
        kill -TERM "-$group" 2>/dev/null || true
    done
    for group in $worker_groups; do
        waited=0
        while kill -0 "-$group" 2>/dev/null && [ "$waited" -lt 20 ]; do
            sleep 0.25
            waited=$((waited + 1))
        done
        kill -KILL "-$group" 2>/dev/null || true
    done
    worker_groups=""
}

# The step running against the Workers, which a signal stops too.
step_pid=""

# Stops the Workers on every way out: an exit, and a signal, which the shell's exit trap alone does not see.
stop_on_signal() {
    if [ -n "$step_pid" ]; then
        kill -TERM "$step_pid" 2>/dev/null || true
    fi
    exit "$1"
}
trap stop_workers EXIT
trap 'stop_on_signal 130' INT
trap 'stop_on_signal 143' TERM
trap 'stop_on_signal 129' HUP

# Runs the command given and waits for it in the background, since the shell takes a signal's trap only once a command
# in the foreground ends, and gives its status.
run_step() {
    "$@" &
    step_pid=$!
    status=0
    wait "$step_pid" || status=$?
    step_pid=""
    return "$status"
}

# Runs the command given in the Worker's folder, in a process group of its own, in the background, with its output
# to the file given, and sets worker_pid, which is also the group's id. A watcher stops the group once this script is
# gone, even when it was killed with no chance to trap, as by SIGKILL. It watches the group's first process, which is
# there from the start, where the group itself is made only once setsid runs.
start_in_group() {
    log=$1
    shift
    setsid sh -c 'cd "$0" && exec "$@"' "$worker_folder" "$@" >"$log" 2>&1 </dev/null &
    worker_pid=$!
    worker_groups="$worker_groups $worker_pid"
    script_pid=$$
    (
        trap '' INT HUP
        while kill -0 "$script_pid" 2>/dev/null && kill -0 "$worker_pid" 2>/dev/null; do
            sleep 1
        done
        kill -TERM "-$worker_pid" 2>/dev/null || true
        sleep 5
        kill -KILL "-$worker_pid" 2>/dev/null || true
    ) >/dev/null 2>&1 </dev/null &
}

usage() {
    sed -n 's/^# Usage: //p; s/^#        /       /p' "$0" >&2
    exit 2
}

install_packages() {
    for tool in node pnpm; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            echo "sync-worker: $tool is not on PATH; run tools/setup-linux.sh, which installs Node and pnpm" >&2
            exit 1
        fi
    done
    if ! pnpm --dir "$worker_folder" install --frozen-lockfile --reporter=silent; then
        echo "sync-worker: pnpm could not install the Worker's locked packages in $worker_folder;" \
            "run tools/setup-linux.sh and try again" >&2
        exit 1
    fi
    if ! pnpm --dir "$worker_folder" exec wrangler --version >/dev/null 2>&1; then
        echo "sync-worker: wrangler does not run from $worker_folder after installing its packages;" \
            "run tools/setup-linux.sh and try again" >&2
        exit 1
    fi
}

run_tests() {
    install_packages
    pnpm --dir "$worker_folder" run typecheck
    NOTEBOOK_SYNC_WORKER_TESTS_FOLDER="$worktree_scratch_folder/sync-worker-tests" \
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
    start_in_group /dev/stdout pnpm exec wrangler dev --local --ip 127.0.0.1 --port "$port" \
        --persist-to "$state" --show-interactive-dev-session=false
    wait "$worker_pid"
}

free_port() {
    python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'
}

# Starts the Worker's test build on a free port with its state in the folder given, and sets worker_port and
# worker_pid, or exits saying where its log is.
start_test_worker() {
    worker_state=$1
    worker_port=$(free_port)
    mkdir -p "$worker_state"
    start_in_group "$worker_state/wrangler.log" pnpm exec wrangler dev test/Worker/Entry.ts \
        --local --ip 127.0.0.1 --port "$worker_port" --persist-to "$worker_state/objects" \
        --show-interactive-dev-session=false
    waited=0
    until curl -sf "http://127.0.0.1:$worker_port/health" >/dev/null 2>&1; do
        if ! kill -0 "$worker_pid" 2>/dev/null || [ "$waited" -ge 120 ]; then
            echo "sync-worker: the Worker did not answer on 127.0.0.1:$worker_port; its log is $worker_state/wrangler.log" >&2
            exit 1
        fi
        sleep 0.5
        waited=$((waited + 1))
    done
    echo "sync-worker: the Worker's test build on http://127.0.0.1:$worker_port, state in $worker_state"
}

# The contract scenarios name fixed libraries, so each run of them has a Worker of its own: one for
# `sync-test-server`'s client, and one for `notebook-sync-net`'s network client, its sync threads and the programs.
run_contract() {
    repository="$(cd "$(dirname "$0")/.." && pwd)"
    state="$state_root/contract-$(date -u +%Y%m%dT%H%M%SZ)-$$"
    install_packages
    start_test_worker "$state/plain-client"
    plain_client_port=$worker_port
    start_test_worker "$state/network-client"
    network_client_port=$worker_port
    cd "$repository"
    if run_step env NOTEBOOK_SYNC_WORKER="http://127.0.0.1:$plain_client_port" cargo nextest run --locked \
        --profile sync-worker --no-tests=pass -p sync-test-server "$@" \
        && run_step env NOTEBOOK_SYNC_WORKER="http://127.0.0.1:$network_client_port" cargo nextest run --locked \
            --profile sync-worker --no-tests=pass -p notebook-sync-net "$@" \
        && { [ $# -gt 0 ] || run_step tools/sync-two-programs-linux.sh "http://127.0.0.1:$network_client_port" \
            "$state/two-programs"; }; then
        stop_workers
        rm -rf "$state"
    else
        echo "sync-worker: the contract failed against the Worker; its state and log are kept in $state" >&2
        exit 1
    fi
}

# One Worker and `notebook-sync-net`'s tests against it, with no display: the step of `contract` a push that changes
# sync code runs.
run_network_client() {
    repository="$(cd "$(dirname "$0")/.." && pwd)"
    state="$state_root/network-client-$(date -u +%Y%m%dT%H%M%SZ)-$$"
    install_packages
    start_test_worker "$state"
    cd "$repository"
    if run_step env NOTEBOOK_SYNC_WORKER="http://127.0.0.1:$worker_port" cargo nextest run --locked \
        --profile sync-worker --no-tests=fail -p notebook-sync-net "$@"; then
        stop_workers
        rm -rf "$state"
    else
        echo "sync-worker: notebook-sync-net's tests failed against the Worker; its state and log are kept in $state" >&2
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
    network-client) run_network_client "$@" ;;
    *) usage ;;
esac
