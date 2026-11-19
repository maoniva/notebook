#!/bin/sh
# Composes text with a real input method, IBus with its Chinese pinyin engine, in the real program on the small
# generated library: under a virtual X screen, where IBus answers through XIM, and under a headless GNOME session on
# Wayland, where it answers through text-input-v3. Each runs on a session bus, IBus and settings of its own under
# the output folder, so the desktop's own session is never touched. The keys "n i h a o" and space compose and
# commit 你好 at the caret. The program's frame log records what the host tells the input method after each change,
# and the check passes when the surrounding text it was told, which is the text of the blocks around the caret,
# holds 你好. Run it through `livetree task input-method`, with `x11` or `wayland` after `--` to run one.
#
# Usage: tools/input-method-linux.sh [x11|wayland ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
output_root=/var/tmp/notebook-rust/input-method
committed_text="你好"

if [ "${1:-}" = "--inside" ]; then
    session=$2
    output_folder=$output_root/$session
    program=$repository_root/target/release/notebook-desktop
    started_pids=""
    stop_started() {
        for pid in $started_pids; do kill "$pid" 2>/dev/null || true; done
    }
    trap stop_started EXIT INT TERM
    wait_until() {
        waited=0
        until sh -c "$1" >/dev/null 2>&1; do
            sleep 0.5
            waited=$((waited + 1))
            [ "$waited" -lt 60 ] || { echo "on $session: $2" >&2; exit 1; }
        done
    }
    case "$session" in
        x11)
            unset WAYLAND_DISPLAY
            display_number_file="$output_folder/display-number"
            Xvfb -displayfd 3 -screen 0 1280x960x24 -nolisten tcp 3>"$display_number_file" \
                2>"$output_folder/xvfb.log" &
            started_pids="$started_pids $!"
            wait_until "[ -s '$display_number_file' ]" "Xvfb did not start"
            export DISPLAY=":$(cat "$display_number_file")" XMODIFIERS=@im=ibus XDG_SESSION_TYPE=x11
            ibus-daemon --xim --panel disable --replace >"$output_folder/ibus-daemon.log" 2>&1 &
            started_pids="$started_pids $!"
            wait_until "ibus address" "IBus did not start"
            sleep 1
            ;;
        wayland)
            unset DISPLAY
            export WAYLAND_DISPLAY=notebook-input-method XDG_SESSION_TYPE=wayland
            gnome-shell --wayland --headless --no-x11 --virtual-monitor 1280x960 \
                --wayland-display "$WAYLAND_DISPLAY" >"$output_folder/gnome-shell.log" 2>&1 &
            started_pids="$started_pids $!"
            wait_until "[ -S '$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY' ] && ibus address" "GNOME and IBus did not start"
            sleep 3
            ;;
    esac
    wait_until "ibus engine libpinyin; ibus engine | grep -qx libpinyin" "IBus did not take the pinyin engine"
    NOTEBOOK_FRAME_LOG=1 "$program" "$output_folder/library.sqlite" 2>"$output_folder/frames.log" &
    started_pids="$started_pids $!"
    wait_until "grep -q 'frame 1 presented' '$output_folder/frames.log'" "the program presented no frame"
    sleep 1
    case "$session" in
        x11)
            xdotool search --sync --name "^Notebook Rust$" windowfocus --sync
            sleep 0.5
            for key in n i h a o; do xdotool key "$key"; sleep 0.3; done
            sleep 0.5
            xdotool key space
            ;;
        wayland)
            python3 "$repository_root/tools/press-keys-wayland.py" Escape sleep1 n i h a o sleep0.5 space
            ;;
    esac
    sleep 1
    exit 0
fi

cd "$repository_root"
cargo build --locked --release -p notebook-desktop -p notebook-test-support --bin notebook-desktop \
    --bin generate-library

if [ "$#" -eq 0 ]; then
    set -- x11 wayland
fi
failed=0
for session in "$@"; do
    output_folder=$output_root/$session
    rm -rf "$output_folder"
    mkdir -p "$output_folder/config" "$output_folder/runtime" "$output_folder/data" "$output_folder/cache"
    chmod 700 "$output_folder/runtime"
    target/release/generate-library small --path "$output_folder/library.sqlite"
    status=0
    env XDG_CONFIG_HOME="$output_folder/config" XDG_RUNTIME_DIR="$output_folder/runtime" \
        XDG_DATA_HOME="$output_folder/data" XDG_CACHE_HOME="$output_folder/cache" \
        dbus-run-session -- "$0" --inside "$session" || status=$?
    told=$(grep "^input method" "$output_folder/frames.log" | tail -n 1 || true)
    if [ "$status" -eq 0 ] && grep "^input method" "$output_folder/frames.log" |
        grep -q "surrounding text \"[^\"]*$committed_text"; then
        echo "On $session: $committed_text was committed. The last the input method was told: $told"
    else
        echo "On $session: $committed_text never reached the text. The last the input method was told: $told" >&2
        failed=1
    fi
    echo "Logs: $output_folder"
done
exit "$failed"
