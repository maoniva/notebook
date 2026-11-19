#!/bin/bash
set -euo pipefail
source "/var/tmp/notebook-rust/ticket-10/scripts/env.sh"
mode="$1"
shift
data() {
  xcrun simctl get_app_container "$NB_UDID" "$NB_BUNDLE" data
}
notify() {
  if [ -n "${2:-}" ]; then
    xcrun simctl spawn "$NB_UDID" notifyutil -s "com.avinoam.nbrust.ticket10.$1" "$2"
  fi
  xcrun simctl spawn "$NB_UDID" notifyutil -p "com.avinoam.nbrust.ticket10.$1"
}
case "$mode" in
  launch)
    nb_boot
    idb connect "$NB_UDID" >/dev/null
    xcrun simctl terminate "$NB_UDID" "$NB_BUNDLE" 2>/dev/null || true
    keyboard="$HOME/Library/Developer/CoreSimulator/Devices/$NB_UDID/data/Library/Keyboard"
    xcrun simctl spawn "$NB_UDID" launchctl kill TERM system/com.apple.TextInput.kbd 2>/dev/null || xcrun simctl spawn "$NB_UDID" launchctl stop com.apple.TextInput.kbd 2>/dev/null || true
    rm -rf "$keyboard/AutocorrectionRejections.db" "$keyboard/en-dynamic.lm" "$keyboard/mul-dynamic.lm" "$keyboard/"user_model_database.sqlite*
    xcrun simctl spawn "$NB_UDID" defaults write com.apple.keyboard.preferences HardwareKeyboardLastSeen -bool false
    sleep 1
    rm -f "$(data)/Documents/"*.json "$(data)/Documents/"*.txt 2>/dev/null || true
    environment=(SIMCTL_CHILD_NB_CALLS=1)
    for pair in "$@"; do environment+=("SIMCTL_CHILD_$pair"); done
    env "${environment[@]}" xcrun simctl launch "$NB_UDID" "$NB_BUNDLE" >/dev/null
    sleep 3
    ;;
  notify) notify "$@" ;;
  dump)
    notify dump
    sleep 0.6
    cp "$(data)/Documents/state.json" "$1.json"
    cp "$(data)/Documents/calls.txt" "$1.calls.txt" 2>/dev/null || true
    ;;
  shot) xcrun simctl io "$NB_UDID" screenshot "$1" >/dev/null 2>&1 ;;
  hid) bash "$NB_ROOT/scripts/hid.sh" "$@" ;;
  keyboards)
    xcrun simctl spawn "$NB_UDID" defaults write -g AppleKeyboards -array "$@"
    ;;
  install)
    nb_boot
    xcrun simctl install "$NB_UDID" "$NB_APP"
    ;;
esac
