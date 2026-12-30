# Sourced by the tools that open windows of ours on the Mac, to keep them out of the owner's way: the windows open on
# the display the owner marked for agents and never on the owner's own, and a step that takes the keyboard waits until
# nobody uses the Mac. After `. tools/mac-agent-display.sh`:
#
# - `on_agent_display [--exclusive] "$0" "$@"` runs the calling tool again inside a `livetree task` that leases that
#   display, unless it already runs inside one, and exports HOST_WINDOW_REGION, which the macOS host opens its
#   windows in, from the lease's LIVETREE_DISPLAY_REGION.
# - `run_on_agent_display <command> [argument ...]` runs a command that opens one window and checks, with
#   `livetree display check`, that its window is on the leased display; it stops the command and fails when it is
#   not, and fails a command that succeeded before its window was seen there. Otherwise its exit status is the
#   command's, so a command that ends with another status, such as a script not run on this host, keeps it.
# - `wait_until_the_mac_is_unused [minutes]` is for a step that takes the keyboard (docs/machines.md, "What an agent
#   cannot do there"): it returns once nobody has touched the Mac for 10 minutes, and fails when that has not come
#   within the minutes given, 30 unless told, so that the step is left out.

on_agent_display() {
    exclusive=
    if [ "${1:-}" = --exclusive ]; then
        exclusive=--exclusive
        shift
    fi
    if [ -z "${LIVETREE_DISPLAY_REGION:-}" ]; then
        if [ -n "${NOTEBOOK_AGENT_DISPLAY_ASKED:-}" ]; then
            echo "livetree ran this without a display lease, as it does inside another livetree task: run it outside one" >&2
            exit 1
        fi
        NOTEBOOK_AGENT_DISPLAY_ASKED=1
        export NOTEBOOK_AGENT_DISPLAY_ASKED
        exec livetree task --requires-display agent $exclusive -- "$@"
    fi
    if [ "${LIVETREE_DISPLAY_MODE:-}" != agent ]; then
        echo "the leased display is not the one marked for agents: LIVETREE_DISPLAY_MODE=${LIVETREE_DISPLAY_MODE:-}" >&2
        exit 1
    fi
    HOST_WINDOW_REGION=$LIVETREE_DISPLAY_REGION
    export HOST_WINDOW_REGION
}

run_on_agent_display() {
    "$@" &
    command_pid=$!
    placed=no
    tries=0
    while [ "$tries" -lt 50 ] && kill -0 "$command_pid" 2>/dev/null; do
        if livetree display check --pid "$command_pid" --json 2>/dev/null |
            grep -q "\"uuid\": \"$LIVETREE_DISPLAY_UUID\""; then
            placed=yes
            break
        fi
        tries=$((tries + 1))
        sleep 0.1
    done
    if [ "$placed" = no ] && kill -0 "$command_pid" 2>/dev/null; then
        echo "the window of $1 is not on the leased display; stopping it" >&2
        kill "$command_pid"
        wait "$command_pid" || true
        return 1
    fi
    command_status=0
    wait "$command_pid" || command_status=$?
    if [ "$placed" = no ] && [ "$command_status" -eq 0 ]; then
        echo "the window of $1 ended before it could be checked on the leased display" >&2
        return 1
    fi
    return "$command_status"
}

wait_until_the_mac_is_unused() {
    waits_left=$((${1:-30} * 2))
    while :; do
        idle_nanoseconds=$(ioreg -c IOHIDSystem | sed -n 's/.*"HIDIdleTime" = \([0-9][0-9]*\).*/\1/p' | head -n 1)
        [ "${idle_nanoseconds:-0}" -le 600000000000 ] || return 0
        [ "$waits_left" -gt 0 ] || break
        waits_left=$((waits_left - 1))
        sleep 30
    done
    echo "the Mac is in use: leave out the step that takes the keyboard, and say it was not tried" >&2
    return 1
}
