#!/bin/bash
set -euo pipefail
source "/var/tmp/notebook-rust/ticket-10/scripts/env.sh"
out="$1"
mode="$2"
shift 2
mkdir -p "$out"
case " $* " in *" rec:"*) nb_sim_lock ;; esac
scenario="$NB_ROOT/scripts/scenario.sh"
environment=()
[ "$mode" = ref ] && environment+=(NB_REFERENCE=textview)
[ -n "${NB_EXTRA:-}" ] && environment+=($NB_EXTRA)
bash "$scenario" keyboards ${NB_KEYBOARDS:-"en_US@sw=QWERTY;hw=Automatic"} "emoji@sw=Emoji"
bash "$scenario" launch ${environment[@]+"${environment[@]}"}
[ -n "${NB_NOTAP:-}" ] || bash "$NB_ROOT/scripts/hid.sh" tap:330,100 wait:1.5 maybe:Continue
sleep 1.5
data="$(xcrun simctl get_app_container "$NB_UDID" "$NB_BUNDLE" data)"
point() {
  bash "$scenario" notify locate "$1"
  sleep 0.4
  cut -d, -f1,2 "$data/Documents/point.txt"
}
shifted() {
  python3 -c "import sys; x, y = map(float, sys.argv[1].split(',')); print(f'{x:.1f},{y + float(sys.argv[2]):.1f}')" "$1" "${2:-0}"
}
pill_point() {
  bash "$scenario" dump "$out/.pill" >/dev/null
  python3 -c "import json, sys; f = json.load(open(sys.argv[1]))['pill'][int(sys.argv[2]) + 1]; print(f'{f[0] + f[2] / 2:.1f},{f[1] + f[3] / 2:.1f}')" "$out/.pill.json" "$1"
}
pending=()
held=()
hold_shot() {
  held=()
  local count=${#pending[@]}
  if [ "$count" -gt 0 ] && [[ "${pending[$((count - 1))]}" == bgshot:* ]]; then
    held=("${pending[$((count - 1))]}")
    unset "pending[$((count - 1))]"
  fi
  flush
}
flush() {
  if [ "${#pending[@]}" -gt 0 ]; then
    bash "$NB_ROOT/scripts/hid.sh" "${pending[@]}"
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
      hold_shot
      IFS=: read -r offset gesture extra <<<"$argument"
      p="$(point "$offset")"
      pending+=(${held[@]+"${held[@]}"} "$gesture:$p${extra:+,$extra}") ;;
    dragto)
      hold_shot
      IFS=: read -r from to timing dy <<<"$argument"
      a="$(shifted "$(point "$from")" "${dy:-0}")"
      b="$(shifted "$(point "$to")" "${dy:-0}")"
      pending+=(${held[@]+"${held[@]}"} "drag:$timing,$a,$b") ;;
    dragxy)
      hold_shot
      IFS=: read -r from target timing dy <<<"$argument"
      a="$(shifted "$(point "$from")" "${dy:-0}")"
      pending+=(${held[@]+"${held[@]}"} "drag:$timing,$a,$target") ;;
    pill) flush; pending+=("tap:$(pill_point "$argument")") ;;
    range) flush; bash "$scenario" notify range "$(( ${argument%-*} * 4294967296 + ${argument#*-} ))"; sleep 0.6 ;;
    pbcopy) flush; printf %s "$argument" | xcrun simctl pbcopy "$NB_UDID" ;;
    readpaste) flush; bash "$scenario" notify readpaste; sleep 1.5 ;;
    reveal | bold | focus) flush; bash "$scenario" notify "$verb" "$argument"; sleep 0.6 ;;
    midshot) pending+=("bgshot:${argument%%,*},$out/$mode-${argument#*,}.png") ;;
    menu) flush; sleep 0.8; bash "$NB_ROOT/scripts/hid.sh" menu maybe:Forward menu maybe:Forward menu > "$out/$mode-$argument.menu.txt" ;;
    rec)
      flush
      if [ "$argument" = stop ]; then
        kill -INT "$recorder"; wait "$recorder" || true
      else
        uptime > "$out/$mode-$argument.load.txt"
        xcrun simctl io "$NB_UDID" recordVideo --codec h264 --force "$out/$mode-$argument.mp4" 2>/dev/null &
        recorder=$!; sleep 2
      fi ;;
    lines) flush; bash "$scenario" notify lines "$argument"; sleep 1.5; cp "$data/Documents/lines.txt" "$out/$mode-lines.txt" ;;
    note) flush; bash "$scenario" notify "$argument"; sleep 0.8 ;;
    swipe) flush; IFS=, read -r x1 y1 x2 y2 secs <<<"$argument"; idb ui swipe --udid "$NB_UDID" "$x1" "$y1" "$x2" "$y2" --duration "$secs"; sleep 2.5 ;;
    enclose) flush; bash "$scenario" notify enclose "$argument"; sleep 0.6; cat "$data/Documents/enclose.txt" >> "$out/$mode-enclose.txt" ;;
    ax) flush; bash "$scenario" notify ax; sleep 0.8; cp "$data/Documents/ax.txt" "$out/$mode-ax-$argument.txt" ;;
    axmove) flush; bash "$scenario" notify axmove "$argument"; sleep 0.6 ;;
    stats) flush; bash "$scenario" notify stats; sleep 0.8; cp "$data/Documents/stats.txt" "$out/$mode-stats-$argument.txt" 2>/dev/null || true ;;
    closest) flush; cp "$argument" "$data/Documents/points.txt"; bash "$scenario" notify closest; sleep 2; cp "$data/Documents/closest.txt" "$out/$mode-closest.txt" ;;
    shot) flush; sleep 0.4; bash "$scenario" shot "$out/$mode-$argument.png" ;;
    dump) flush; bash "$scenario" dump "$out/$mode-$argument" ;;
    *) pending+=("$step") ;;
  esac
done
flush
bash "$scenario" dump "$out/$mode-final"
xcrun simctl terminate "$NB_UDID" "$NB_BUNDLE" 2>/dev/null || true
