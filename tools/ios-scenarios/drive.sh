#!/bin/bash
# Runs one scenario's steps against the app (mode "app") or the platform's own UITextView (mode "ref"), saving each
# dump and screenshot to <out>/<mode>-<name>.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$1"
mode="$2"
shift 2
mkdir -p "$out"
scenario="$here/scenario.sh"
bash "$scenario" keyboards ${SCENARIO_KEYBOARDS:-"en_US@sw=QWERTY;hw=Automatic"} "emoji@sw=Emoji"
bash "$scenario" launch "$mode"
bash "$here/hid.sh" tap:330,100 wait:1.5 maybe:Continue
sleep 1.5
data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
point() {
  bash "$scenario" notify locate "$1"
  sleep 0.4
  cut -d, -f1,2 "$data/Documents/point.txt"
}
shifted() {
  python3 -I -c "import sys; x, y = map(float, sys.argv[1].split(',')); print(f'{x:.1f},{y + float(sys.argv[2]):.1f}')" "$1" "${2:-0}"
}
pending=()
flush() {
  if [ "${#pending[@]}" -gt 0 ]; then
    bash "$here/hid.sh" "${pending[@]}"
    pending=()
  fi
}
for step in "$@"; do
  verb="${step%%:*}"
  argument="${step#*:}"
  case "$verb" in
    select) flush; bash "$scenario" notify select "$argument"; sleep 0.6 ;;
    undo | redo) flush; bash "$scenario" notify "$verb"; sleep 0.6 ;;
    sleep) flush; sleep "$argument" ;;
    at)
      flush
      IFS=: read -r offset gesture extra <<<"$argument"
      pending+=("$gesture:$(point "$offset")${extra:+,$extra}") ;;
    dragto)
      flush
      IFS=: read -r from to timing dy <<<"$argument"
      pending+=("drag:$timing,$(shifted "$(point "$from")" "${dy:-0}"),$(shifted "$(point "$to")" "${dy:-0}")") ;;
    pan)
      flush
      IFS=: read -r from dy timing <<<"$argument"
      start="$(point "$from")"
      pending+=("drag:$timing,$start,$(shifted "$start" "$dy")") ;;
    shot) flush; sleep 0.4; bash "$scenario" shot "$out/$mode-$argument.png" ;;
    dump) flush; bash "$scenario" dump "$out/$mode-$argument" ;;
    *) pending+=("$step") ;;
  esac
done
flush
bash "$scenario" dump "$out/$mode-final"
xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
