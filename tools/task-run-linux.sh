# Sourced by the tasks that run the real program on Linux, after they set repository_root, so that two runs at once
# never share a folder, a screen, a bus or a runtime folder, and a window that never shows fails a run instead of
# hanging it.
#
# new_run_folder <area> makes <worktree scratch folder>/<area>/<time>-<process>/ and prints its path, under
# /var/tmp/notebook-rust/worktrees/<checkout>/ (tools/worktree-scratch-folder.sh). It first removes
# the run folders of that area more than a day old, which runs before it left; each folder it removes it names in
# full, and it never touches a folder of another name.
#
# find_window <display> <title> prints the id of the first window on that X display whose whole title is <title>,
# looking again every tenth of a second, and fails after WINDOW_LOOKUP_SECONDS, naming the title and the display.
#
# focus_window <display> <window> gives that window the keyboard's focus and fails after WINDOW_LOOKUP_SECONDS
# when the focus never arrives.

. "$repository_root/tools/worktree-scratch-folder.sh"
TASK_RUNS_ROOT=$worktree_scratch_folder
WINDOW_LOOKUP_SECONDS=10
RUN_FOLDER_KEPT_MINUTES=1440

new_run_folder() {
    area_folder="$TASK_RUNS_ROOT/$1"
    mkdir -p "$area_folder"
    find "$area_folder" -mindepth 1 -maxdepth 1 -type d -regextype posix-extended \
        -regex '.*/[0-9]{8}-[0-9]{6}-[0-9]+' -mmin +"$RUN_FOLDER_KEPT_MINUTES" -exec rm -rf {} +
    run_folder_path="$area_folder/$(date +%Y%m%d-%H%M%S)-$$"
    mkdir "$run_folder_path"
    echo "$run_folder_path"
}

find_window() {
    lookup_display=$1
    lookup_title=$2
    lookup_tries=0
    while :; do
        found_window=$(DISPLAY="$lookup_display" xdotool search --name "^$lookup_title\$" 2>/dev/null | head -n 1)
        if [ -n "$found_window" ]; then
            echo "$found_window"
            return 0
        fi
        lookup_tries=$((lookup_tries + 1))
        if [ "$lookup_tries" -ge $((WINDOW_LOOKUP_SECONDS * 10)) ]; then
            echo "no window titled \"$lookup_title\" was found on the display $lookup_display within" \
                "$WINDOW_LOOKUP_SECONDS s" >&2
            return 1
        fi
        sleep 0.1
    done
}

focus_window() {
    DISPLAY="$1" timeout "$WINDOW_LOOKUP_SECONDS" xdotool windowfocus --sync "$2" || {
        echo "the window $2 on the display $1 did not take the keyboard's focus within $WINDOW_LOOKUP_SECONDS s" >&2
        return 1
    }
}
