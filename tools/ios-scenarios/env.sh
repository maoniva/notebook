# Sourced by the scenario scripts. The simulator is the one booted (livetree simulator holds one), unless
# SCENARIO_UDID names another; the app is the bundle tools/bundle-ios.sh made from notebook-ios-scenarios with the
# scenarios' identifier. With SCENARIO_STDERR set, each launch writes the program's standard error to <SCENARIO_STDERR>-<mode>.txt, which must lie
# under ~/Library/Caches.
scenarios_folder="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export SCENARIO_BUNDLE=com.maoniva.notebook.scenarios
export SCENARIO_RESULTS="${SCENARIO_RESULTS:-/var/tmp/notebook-rust/ios-scenarios}"
tools_folder="$(dirname "$scenarios_folder")"
. "$tools_folder/protected-data-folders.sh"
refuse_protected_data_folder "$SCENARIO_RESULTS"
export SCENARIO_NOTE="${SCENARIO_NOTE:-$scenarios_folder/note.txt}"
SCENARIO_UDID="${SCENARIO_UDID:-${LIVETREE_SIMULATOR_UDID:-}}"
if [ -z "$SCENARIO_UDID" ]; then
  SCENARIO_UDID="$(xcrun simctl list devices booted -j | python3 -I -c 'import json, sys; print(next(d["udid"] for ds in json.load(sys.stdin)["devices"].values() for d in ds if d["state"] == "Booted"))')"
fi
export SCENARIO_UDID

steps() {
  bash "$scenarios_folder/hid.sh" "$@" >/dev/null
}

launch_past_the_keyboards_tip() {
  bash "$scenarios_folder/scenario.sh" launch app
  steps maybe:Continue wait:1
}

# Films the screen into <path>.mp4 while the command after it runs.
film_while() {
  local path="$1" log="$1.log"
  shift
  xcrun simctl io "$SCENARIO_UDID" recordVideo --codec h264 --force "$path.mp4" >/dev/null 2>"$log" &
  local video=$!
  until grep -q "Recording started" "$log"; do sleep 0.1; done
  "$@"
  kill -INT "$video"
  wait "$video" || true
}

# Films the screen into <path>.mp4 while the steps after it run, and 1.5 s more.
film() {
  local path="$1"
  shift
  film_while "$path" steps wait:0.7 "$@" wait:1.5
}

# From here on the app runs on a copy of the library at <path> whose notes show the day they were written.
show_note_dates_in_a_copy_at() {
  cp "$SCENARIO_LIBRARY" "$1"
  sqlite3 "$1" "INSERT INTO synced_settings (notebook_row, setting, platform, value, changed)
    VALUES (NULL, 'note_date_shown', '', 'written', 1)"
  export SCENARIO_LIBRARY="$1"
}

# In the settings' sheet on an iPhone 17 Pro: a drag that brings its end nearer, and the date format's button once three
# of them brought the end. It must lie inside FORMAT of film_frames.py, that button's rectangle.
swipe_up_the_settings="drag:0.05,0.4,0.2,90,830,90,570"
date_format_button="270,626"

# Restarts the simulator's input server, which passes on Shift, Control, Option and Command only to the first launch of
# the app after it started, whatever holds the text input then. The keys themselves always arrive.
hear_modifiers_again() {
  xcrun simctl spawn "$SCENARIO_UDID" launchctl kill KILL user/foreground/com.apple.backboardd
  sleep 12
}
