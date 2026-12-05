#!/bin/sh
# Runs the listener that the iPhone's measuring build posts its numbers to, on Linux, and shares that build.
#
# `listen` starts tools/measuring-listener.py as the systemd user unit notebook-rust-iphone-measuring, on this
# machine's tailnet address and port 47490, over plain HTTP, which only the tailnet reaches. It outlives the shell
# and a logout, since linger is on, and does not come back after a restart. Each post is written to
# /var/tmp/notebook-rust/iphone-measuring/. `status` says whether it runs and lists what it stored, `address` prints
# what the build is told to post to, and `stop` stops it.
#
# `share` builds the measuring build, notebook-ios-measuring, told the listener's address, and shares it as
# com.maoniva.notebook.measuring with the large generated library through `tools/share-iphone.sh --measuring`, on a
# Serve port of its own, so the build of the app that is shared stays shared. `share --stop` and `share --status`
# take that share down and say what it is.
#
# Usage: tools/iphone-measuring.sh listen | status | address | stop | share [--stop | --status]
set -eu

unit=notebook-rust-iphone-measuring
port=47490
folder=/var/tmp/notebook-rust/iphone-measuring
repository_root=$(cd "$(dirname "$0")/.." && pwd)
usage="usage: $0 listen | status | address | stop | share [--stop | --status]"

tailnet_address() {
    tailscale ip -4 2>/dev/null | head -n 1
}

listener_address() {
    address=$(tailnet_address)
    [ -n "$address" ] || { echo "This machine has no tailnet address: is Tailscale up?" >&2; exit 1; }
    printf '%s:%s\n' "$address" "$port"
}

case "${1:-}" in
    listen)
        address=$(listener_address)
        address=${address%:*}
        mkdir -p "$folder/bin"
        cp "$repository_root/tools/measuring-listener.py" "$folder/bin/"
        systemctl --user stop "$unit" 2>/dev/null || true
        systemctl --user reset-failed "$unit" 2>/dev/null || true
        systemd-run --user --quiet --collect --unit="$unit" -p StandardInput=null \
            -p StandardOutput="append:$folder/listener.log" -p StandardError="append:$folder/listener.log" \
            python3 "$folder/bin/measuring-listener.py" listen "$address" "$port" "$folder"
        for attempt in 1 2 3 4 5; do
            if [ "$(curl -fsS --max-time 3 "http://$address:$port/" 2>/dev/null)" = listening ]; then
                echo "Listening on http://$address:$port, storing in $folder; stop it with: $0 stop"
                exit 0
            fi
            sleep 1
        done
        echo "The listener did not answer on http://$address:$port; see $folder/listener.log" >&2
        exit 1
        ;;
    status)
        if systemctl --user is-active --quiet "$unit"; then
            echo "Listening on http://$(tailnet_address):$port"
        else
            echo "The listener is not running."
        fi
        ls -l "$folder"/*.json 2>/dev/null || echo "Nothing is stored in $folder yet."
        ;;
    address)
        listener_address
        ;;
    stop)
        systemctl --user stop "$unit" 2>/dev/null || true
        echo "Stopped the listener. What it stored stays in $folder."
        ;;
    share)
        shift
        case "${1:-}" in
            --stop | --status) exec "$repository_root/tools/share-iphone.sh" --measuring - "$1" ;;
            '')
                listener=$(listener_address)
                exec "$repository_root/tools/share-iphone.sh" --measuring "$listener"
                ;;
            *) echo "$usage" >&2; exit 2 ;;
        esac
        ;;
    *)
        echo "$usage" >&2
        exit 2
        ;;
esac
