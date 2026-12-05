#!/bin/sh
# Opens the real program on the small generated library on the graphics card, under a headless GNOME session on
# this machine's graphics card, scrolls it with the wheel, and composes text with a real input method, IBus with its
# Chinese pinyin engine: as an X11 window through Xwayland, where IBus answers through XIM, and as a Wayland window,
# where it answers through text-input-v3. Each runs on a session bus, IBus and settings of its own under the run's
# folder, /var/tmp/notebook-rust/worktrees/<checkout>/input-method/<time>-<process>/<x11 or wayland>/, and a short
# runtime folder of its own, which holds IBus's cache and its socket, so the desktop's own session and another run at
# once are never touched. Keys and the wheel go through Mutter's RemoteDesktop
# interface, the compositor's own input path. The keys "n i h a o" and space compose and commit 你好 at the caret.
# The check passes when the frame log says the frames were drawn on the graphics card, not the software driver, by
# the field software_driver=false that FrameLog writes right after the times of the last "graphics card ready" line,
# with no "drawing with the software driver" line; a frame was presented after the wheel turned, with the caret
# moved by the scroll in what the host told the input method; the surrounding text the input method was told, the
# text of the blocks around the caret, holds 你好; and Alt+Shift+Up, the key for moving blocks up that GNOME leaves
# to the window, moves the empty block that Return made after the block ending in 你好 to before that block, so the
# text the input method is told ends in 你好 and no longer in the empty block after it. Then the script
# emoji-are-whole-characters runs in the driven window on the same window system, through the script driver, and
# passes when its frame is like its stored image, drawn on the processor, under the counted pixel rule, and its frame
# log says the graphics card drew it: colour emoji from Noto Color Emoji, drawn by FreeType on the graphics card.
# Run it through `livetree task input-method`, with `x11` or `wayland` after `--` to run one.
#
# Usage: tools/input-method-linux.sh [x11|wayland ...]
set -eu

repository_root=$(cd "$(dirname "$0")/.." && pwd)
tools_folder=$repository_root/tools
. "$tools_folder/protected-data-folders.sh"
runtime_folders=/var/tmp/notebook-rust/runtime
committed_text="你好"
emoji_scripts=emoji-are-whole-characters
script_driver=$repository_root/target/debug/notebook-script-driver
scripts_folder=$repository_root/crates/notebook-test-support/scripts

if [ "${1:-}" = "--inside" ]; then
    session=$2
    output_folder=$3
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
    unset DISPLAY
    export WAYLAND_DISPLAY=notebook-input-method XDG_SESSION_TYPE=wayland
    no_x11=--no-x11
    [ "$session" = x11 ] && no_x11=
    gsettings set org.gnome.desktop.interface enable-hot-corners false
    gnome-shell --wayland --headless $no_x11 --virtual-monitor 1280x960 \
        --wayland-display "$WAYLAND_DISPLAY" >"$output_folder/gnome-shell.log" 2>&1 &
    started_pids="$started_pids $!"
    wait_until "[ -S '$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY' ] && ibus address | grep -q '^unix:'" \
        "GNOME and IBus did not start"
    sleep 3
    wait_until "ibus engine libpinyin; ibus engine | grep -qx libpinyin" "IBus did not take the pinyin engine"
    case "$session" in
        x11)
            wait_until "grep -q 'Using public X11 display' '$output_folder/gnome-shell.log'" "Xwayland did not start"
            DISPLAY=$(sed -n 's/.*Using public X11 display \(:[0-9]*\),.*/\1/p' "$output_folder/gnome-shell.log")
            XAUTHORITY=$(ls "$XDG_RUNTIME_DIR"/.mutter-Xwaylandauth.* | head -n 1)
            IBUS_ADDRESS=$(ibus address)
            unset WAYLAND_DISPLAY
            export DISPLAY XAUTHORITY IBUS_ADDRESS XMODIFIERS=@im=ibus XDG_SESSION_TYPE=x11
            ;;
    esac
    NOTEBOOK_FRAME_LOG=1 "$program" "$output_folder/library.sqlite" 2>"$output_folder/frames.log" &
    started_pids="$started_pids $!"
    wait_until "grep -q 'frame 1 presented' '$output_folder/frames.log'" "the program presented no frame"
    sleep 1
    mkfifo "$output_folder/input"
    python3 "$repository_root/tools/remote-desktop-input.py" --lines <"$output_folder/input" \
        >"$output_folder/input-done" &
    started_pids="$started_pids $!"
    exec 4>"$output_folder/input"
    sent=0
    send() {
        echo "$1" >&4
        sent=$((sent + 1))
        wait_until "[ \$(grep -c done '$output_folder/input-done') -ge $sent ]" "the input did not do $1"
    }
    send "keys Escape sleep1 pointer640,480,1280,960"
    wc -l <"$output_folder/frames.log" >"$output_folder/lines-before-wheel"
    send "keys wheel-up1 sleep1"
    wc -l <"$output_folder/frames.log" >"$output_folder/lines-after-wheel"
    send "keys n i h a o sleep0.5 space sleep1 Return sleep0.5"
    wc -l <"$output_folder/frames.log" >"$output_folder/lines-before-move"
    send "keys alt+shift+Up"
    sleep 1
    for script in $emoji_scripts; do
        script_status=0
        NOTEBOOK_DRAWN_IMAGES_FOLDER="$output_folder/drawn-images" \
            "$script_driver" "$scripts_folder/$script.script" "$output_folder/$script" \
            2>"$output_folder/$script-output.txt" || script_status=$?
        echo "$script_status" >"$output_folder/$script-status"
    done
    exit 0
fi

cd "$repository_root"
cargo build --locked --release -p notebook-desktop -p notebook-test-support --bin notebook-desktop \
    --bin generate-library
cargo build --locked -p notebook-script-driver --bin notebook-script-driver

if [ "$#" -eq 0 ]; then
    set -- x11 wayland
fi
. "$repository_root/tools/task-run-linux.sh"
run_folder=$(new_run_folder input-method)
failed=0
for session in "$@"; do
    output_folder=$run_folder/$session
    use_scratch_data_home "$output_folder/data"
    mkdir -p "$output_folder/config" "$output_folder/data" "$runtime_folders"
    runtime_folder=$(mktemp -d "$runtime_folders/input-method.XXXXXX")
    target/release/generate-library small --path "$output_folder/library.sqlite"
    status=0
    env XDG_CONFIG_HOME="$output_folder/config" XDG_RUNTIME_DIR="$runtime_folder" \
        XDG_CACHE_HOME="$runtime_folder/cache" \
        dbus-run-session -- "$0" --inside "$session" "$output_folder" || status=$?
    rm -rf "$runtime_folder"
    frames=$output_folder/frames.log
    told=$(grep "^input method" "$frames" | tail -n 1 || true)
    drawn_on=$(grep "^graphics card ready: " "$frames" | tail -n 1 || true)
    software_driver=$(printf "%s\n" "$drawn_on" | sed -n \
        's/^graphics card ready: since_start_ms=[0-9.]* unix_ms=[0-9.]* software_driver=\([a-z]*\) .*/\1/p')
    if [ "$status" -eq 0 ] && [ "$software_driver" = false ] &&
        ! grep -q "^drawing with the software driver: " "$frames"; then
        echo "On $session: drawn on the graphics card: $drawn_on"
    else
        echo "On $session: not drawn on the graphics card: the last graphics card made ready says" \
            "software_driver=${software_driver:-<no such field after its times>}: ${drawn_on:-none was}" >&2
        failed=1
    fi
    before=$(cat "$output_folder/lines-before-wheel" 2>/dev/null || echo 0)
    after=$(cat "$output_folder/lines-after-wheel" 2>/dev/null || echo 0)
    caret_before=$(head -n "$before" "$frames" | grep "caret area" | tail -n 1 | sed 's/.*caret area //')
    while_scrolling=$(sed -n "$((before + 1)),${after}p" "$frames")
    caret_after=$(echo "$while_scrolling" | grep "caret area" | tail -n 1 | sed 's/.*caret area //')
    if echo "$while_scrolling" | grep -q " presented:" && [ -n "$caret_after" ] &&
        [ "$caret_after" != "$caret_before" ]; then
        echo "On $session: the wheel scrolled; the caret area went from $caret_before to $caret_after"
    else
        echo "On $session: the wheel scrolled nothing; the caret area stayed at $caret_before" >&2
        failed=1
    fi
    if [ "$status" -eq 0 ] && grep "^input method" "$frames" |
        grep -q "surrounding text \"[^\"]*$committed_text"; then
        echo "On $session: $committed_text was committed. The last the input method was told: $told"
    else
        echo "On $session: $committed_text never reached the text. The last the input method was told: $told" >&2
        failed=1
    fi
    before_move=$(cat "$output_folder/lines-before-move" 2>/dev/null || echo 0)
    told_before_move=$(head -n "$before_move" "$frames" | grep "^input method" | tail -n 1 || true)
    told_after_move=$(sed -n "$((before_move + 1)),\$p" "$frames" | grep "^input method" | tail -n 1 || true)
    if [ "$status" -eq 0 ] && printf "%s" "$told_before_move" | grep -qF "$committed_text\\n\", cursor" &&
        printf "%s" "$told_after_move" | grep -qF "$committed_text\", cursor"; then
        echo "On $session: Alt+Shift+Up moved the empty block before $committed_text. Told: $told_after_move"
    else
        echo "On $session: Alt+Shift+Up moved no block. Told before: $told_before_move; after: $told_after_move" >&2
        failed=1
    fi
    for script in $emoji_scripts; do
        script_status=$(cat "$output_folder/$script-status" 2>/dev/null || echo "none")
        script_log=$output_folder/$script/frame-log.txt
        script_drawn_on=$(grep "^graphics card ready: " "$script_log" 2>/dev/null | tail -n 1 || true)
        if [ "$script_status" = 0 ] && printf "%s" "$script_drawn_on" | grep -q " software_driver=false " &&
            ! grep -q "^drawing with the software driver: " "$script_log"; then
            echo "On $session: $script passed on the graphics card: $script_drawn_on"
            grep "^frame like " "$output_folder/$script-output.txt" | sed "s/^/On $session: /" || true
        else
            echo "On $session: $script did not pass on the graphics card (status $script_status):" \
                "${script_drawn_on:-no graphics card was made ready}; report: $output_folder/$script/report.txt, output: $output_folder/$script-output.txt" >&2
            failed=1
        fi
    done
    echo "Logs: $output_folder"
done
exit "$failed"
