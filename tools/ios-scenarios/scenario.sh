#!/bin/bash
# One step of a scenario against the app in the simulator: install, launch, notify, move-clock-on, dump or shot. With SCENARIO_LANGUAGES
# set, such as "en-US de-DE", the app is launched as for a person who prefers those languages, in that order.
# keyboards sets AppleKeyboardsExpanded too: a simulator just made lacks it, and iOS then ignores the list of keyboards.
set -euo pipefail
source "$(dirname "$0")/env.sh"
step="$1"
shift
data() {
  xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data
}
case "$step" in
  install)
    xcrun simctl install "$SCENARIO_UDID" "$1"
    ;;
  uninstall)
    xcrun simctl uninstall "$SCENARIO_UDID" "$SCENARIO_BUNDLE"
    ;;
  keyboards)
    xcrun simctl spawn "$SCENARIO_UDID" defaults write -g AppleKeyboards -array "$@"
    xcrun simctl spawn "$SCENARIO_UDID" defaults write -g AppleKeyboardsExpanded -int 1
    ;;
  launch)
    mode="$1"
    idb connect "$SCENARIO_UDID" >/dev/null
    idb set hardware-keyboard disable --udid "$SCENARIO_UDID" >/dev/null
    xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
    keyboard="$HOME/Library/Developer/CoreSimulator/Devices/$SCENARIO_UDID/data/Library/Keyboard"
    xcrun simctl spawn "$SCENARIO_UDID" launchctl kill TERM system/com.apple.TextInput.kbd 2>/dev/null || true
    rm -rf "$keyboard/AutocorrectionRejections.db" "$keyboard/en-dynamic.lm" "$keyboard/mul-dynamic.lm" "$keyboard/"user_model_database.sqlite*
    xcrun simctl spawn "$SCENARIO_UDID" defaults write com.apple.keyboard.preferences HardwareKeyboardLastSeen -bool false
    if [ -n "${SCENARIO_LANGUAGES:-}" ]; then
      xcrun simctl spawn "$SCENARIO_UDID" defaults write "$SCENARIO_BUNDLE" AppleLanguages -array $SCENARIO_LANGUAGES
    else
      xcrun simctl spawn "$SCENARIO_UDID" defaults delete "$SCENARIO_BUNDLE" AppleLanguages 2>/dev/null || true
    fi
    sleep 1
    documents="$(data)/Documents"
    mkdir -p "$documents"
    rm -f "$documents/"*.json "$documents/"*.txt "$documents/scenario.sqlite"*
    cp "$SCENARIO_NOTE" "$documents/note.txt"
    cp "$SCENARIO_LIBRARY" "$documents/scenario.sqlite"
    # The scenarios' offsets were worked out at a text size of 13, and on iOS the app opens at 17 when the library
    # holds no text size of the person's, so the copy holds 13. The scenario library must be of version 16 or later,
    # which holds device_settings: generate it with the current build.
    sqlite3 "$documents/scenario.sqlite" "DELETE FROM device_settings WHERE notebook_row IS NULL AND setting = 'text_size'; INSERT INTO device_settings (notebook_row, setting, value) VALUES (NULL, 'text_size', 13)"
    environment=(SIMCTL_CHILD_NOTEBOOK_SCENARIO=1 "SIMCTL_CHILD_NOTEBOOK_SCENARIO_CLOCK_MOVED_ON=$documents/clock-moved-on.txt")
    [ "$mode" = ref ] && environment+=("SIMCTL_CHILD_NOTEBOOK_TEXT_VIEW_REFERENCE=$documents/note.txt")
    [ "$mode" = ref ] && [ -n "${SCENARIO_REFERENCE_ABOVE_KEYBOARD:-}" ] &&
      environment+=(SIMCTL_CHILD_NOTEBOOK_TEXT_VIEW_REFERENCE_ABOVE_KEYBOARD=1)
    env "${environment[@]}" xcrun simctl launch ${SCENARIO_STDERR:+--stderr="$SCENARIO_STDERR-$mode.txt"} "$SCENARIO_UDID" "$SCENARIO_BUNDLE" "$documents/scenario.sqlite" >/dev/null
    sleep 3
    ;;
  notify)
    printf '%s' "${2:-}" > "$(data)/Documents/scenario-argument.txt"
    xcrun simctl spawn "$SCENARIO_UDID" notifyutil -p "com.maoniva.notebook.scenario.$1"
    ;;
  move-clock-on)
    moved_on="$(data)/Documents/clock-moved-on.txt"
    before="$(cat "$moved_on" 2>/dev/null || echo 0)"
    printf '%s' "$((before + $1))" > "$moved_on"
    ;;
  dump)
    rm -f "$(data)/Documents/state.json"
    for _ in 1 2 3 4 5; do
      bash "$0" notify dump
      sleep 0.6
      [ ! -e "$(data)/Documents/state.json" ] || break
    done
    [ -e "$(data)/Documents/state.json" ] || { echo "the app wrote no state.json when asked for its state" >&2; exit 1; }
    cp "$(data)/Documents/state.json" "$1.json"
    ;;
  shot)
    xcrun simctl io "$SCENARIO_UDID" screenshot "$1" >/dev/null 2>&1
    ;;
  *)
    echo "unknown step $step" >&2
    exit 2
    ;;
esac
