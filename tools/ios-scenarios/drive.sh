#!/bin/bash
# Runs one scenario's steps against the app (mode "app") or the platform's own UITextView (mode "ref"), saving each
# dump and screenshot to <out>/<mode>-<name>. After launching, it taps the top of the screen, which focuses the text,
# and dismisses the keyboard's first-use sheet if one shows; with SCENARIO_KEYBOARD_DOWN set it leaves out the tap, so
# the scenario starts with the keyboard down, as a person finds it at launch.
#
# kinds:<name>[:<across>] saves what lies under each point down a line of the window: its middle, or <across> points
# from its left, or with @<offset> through the text offset's place. labels:<name> saves the accessibility labels and
# frames of what is on the upper part of the screen, as hid.sh's menu prints them, and everylabel:<name> those of the whole
# screen. away:<seconds> puts Safari in front
# of the app that long, then brings the app, still running, back. awayfor:<seconds> does it for 2 seconds, in which the
# app's clock moves on by <seconds>, so that no scenario waits out a long time away.
# drift:<name>:<offset>:<from>:<to> taps the place of an offset, the finger going down <from> points under its middle
# and lifting <to> points under it. Before the tap it saves both places to <mode>-drift-<name>.txt, and what lies down
# the line through them as kinds:<name> does.
# row:<kind>:<n>:<down> taps the nth run of that kind down the middle of the window, <down> of its height from its top,
# from 0 to 1, as for a row of a menu of the app's.
# panacross:<kind>:<n>:<across>:<dy>:<timing> pans <dy> points from <across> points from the window's left, at the height
# of that run's middle.
# dragnear:<offset>:<dx>:<dy>:<timing>:<down> drags <down> points down from <dx>,<dy> points beside the place of a text
# offset as it stands, timed as hid.sh's timeddrag is.
# logged:<name> saves what the app has written to SCENARIO_STDERR since it was launched, so that a check can tell what a
# later step brought.
# alert:<name> saves what iOS's alert on the screen holds to <mode>-alert-<name>.json, null when none shows, and
# alertreplace:<text> puts text over the selection of its field, as dictation does, with no key.
# touchtiming:start starts timing the fingers, when the app is told of them, its frames and the platform's menus, and
# touchtiming:end writes them to <mode>-scrolled-touch-timing-fingers.txt and <mode>-scrolled-touch-timing.txt.
# labelleft:<across>,<label> taps what has that accessibility label with its middle less than <across> points from the
# window's left, and fails where nothing does.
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
if [ -n "${SCENARIO_KEYBOARD_DOWN:-}" ]; then
  bash "$here/hid.sh" maybe:Continue
else
  bash "$here/hid.sh" tap:330,100 wait:1.5 maybe:Continue
fi
sleep 1.5
data="$(xcrun simctl get_app_container "$SCENARIO_UDID" "$SCENARIO_BUNDLE" data)"
point() {
  bash "$scenario" notify locate "$1"
  sleep 0.4
  echo "$1: $(cat "$data/Documents/point.txt")" >> "$out/$mode-points.txt"
  cut -d, -f1,2 "$data/Documents/point.txt"
}
placed() {
  bash "$scenario" notify place "$1"
  sleep 0.4
  echo "$1: $(cat "$data/Documents/point.txt")" >> "$out/$mode-points.txt"
  cut -d, -f1,2 "$data/Documents/point.txt"
}
place_of_kind() {
  if [ "$1" = Middle ]; then
    cut -d, -f1,2 "$data/Documents/point.txt"
    return
  fi
  bash "$scenario" notify kinds
  sleep 0.6
  cat "$data/Documents/kinds.txt" >> "$out/$mode-kinds.txt"
  python3 -I -c '
import sys
runs = [line.split(",") for line in open(sys.argv[1]).read().split()]
chosen = [run for run in runs if run[0] == sys.argv[2]]
if not chosen:
    raise SystemExit(f"nothing of kind {sys.argv[2]} down the middle: {runs}")
_, x, top, bottom = chosen[int(sys.argv[3])]
print(f"{float(x):.1f},{float(top) + (float(bottom) - float(top)) * float(sys.argv[4]):.1f}")' "$data/Documents/kinds.txt" "$1" "$2" "${3:-0.5}"
}
save_kinds() {
  bash "$scenario" notify kinds "$2"; sleep 0.6
  [ -e "$data/Documents/kinds.txt" ] || { echo "the app wrote no kinds.txt for step $step" >&2; exit 1; }
  cp "$data/Documents/kinds.txt" "$out/$mode-kinds-$1.txt"
}
place_across() {
  local place
  place="$(place_of_kind "$1" "$2")" || return
  echo "$3,${place#*,}"
}
shifted() {
  python3 -I -c "import sys; x, y = map(float, sys.argv[1].split(',')); print(f'{x:.1f},{y + float(sys.argv[2]):.1f}')" "$1" "${2:-0}"
}
beside() {
  python3 -I -c "import sys; x, y = map(float, sys.argv[1].split(',')); print(f'{x + float(sys.argv[2]):.1f},{y + float(sys.argv[3]):.1f}')" "$1" "$2" "$3"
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
    shake) flush; xcrun simctl spawn "$SCENARIO_UDID" notifyutil -p com.apple.UIKit.SimulatorShake; sleep 1 ;;
    sleep) flush; sleep "$argument" ;;
    away | awayfor)
      flush
      xcrun simctl launch "$SCENARIO_UDID" com.apple.mobilesafari >/dev/null
      if [ "$verb" = awayfor ]; then
        sleep 2
        bash "$scenario" move-clock-on "$argument"
      else
        sleep "$argument"
      fi
      xcrun simctl launch "$SCENARIO_UDID" "$SCENARIO_BUNDLE" >/dev/null
      sleep 1.5 ;;
    at)
      flush
      IFS=: read -r offset gesture extra <<<"$argument"
      pending+=("$gesture:$(point "$offset")${extra:+,$extra}") ;;
    drift)
      flush
      IFS=: read -r name offset from to <<<"$argument"
      start="$(point "$offset")"
      down="$(shifted "$start" "$from")"
      lift="$(shifted "$start" "$to")"
      echo "$down $lift" > "$out/$mode-drift-$name.txt"
      save_kinds "$name" "${start%%,*}"
      pending+=("drag:0.03,0.05,0.02,$down,$lift") ;;
    dragto)
      flush
      IFS=: read -r from to timing dy <<<"$argument"
      pending+=("drag:$timing,$(shifted "$(point "$from")" "${dy:-0}"),$(shifted "$(point "$to")" "${dy:-0}")") ;;
    tapbeside)
      flush
      bash "$scenario" notify caret; sleep 0.4
      bash "$here/hid.sh" "tap:$(python3 -I -c "import sys; x, y = map(float, sys.argv[1].split(',')[:2]); print(f'{x + float(sys.argv[2]):.1f},{y:.1f}')" "$(cat "$data/Documents/point.txt")" "$argument")" ;;
    caretdrag)
      flush
      IFS=: read -r name timing moves <<<"$argument"
      bash "$scenario" notify caret; sleep 0.4; start="$(cut -d, -f1,2 "$data/Documents/point.txt")"
      path="$(python3 -I -c "
import sys
x, y = map(float, sys.argv[1].split(','))
moves = [float(value) for value in sys.argv[2].split(',')]
print(','.join(f'{x + dx:.1f},{y + dy:.1f}' for dx, dy in zip(moves[::2], moves[1::2])))" "$start" "$moves")"
      bash "$here/hid.sh" "drag:$timing,$start,$path"
      sleep 1.5
      lift="$(echo "$path" | awk -F, '{print $(NF-1)","$NF}')"
      bash "$scenario" notify caret; sleep 0.4; ended="$(cut -d, -f1,2 "$data/Documents/point.txt")"
      bash "$scenario" notify nearest "$lift"; sleep 0.4; nearest="$(cut -d, -f1,2 "$data/Documents/point.txt")"
      echo "$name start=$start lift=$lift caret=$ended nearest=$nearest" >> "$out/$mode-drags.txt" ;;
    handledrag)
      flush
      IFS=: read -r name offset from timing moves <<<"$argument"
      stand() {
        bash "$scenario" dump "$out/$mode-$name-$1"
        bash "$scenario" notify scrolled "$name-$1"; sleep 0.4
        bash "$scenario" notify kinds; sleep 0.6; cp "$data/Documents/kinds.txt" "$out/$mode-kinds-$name-$1.txt"
      }
      stand before
      path="$(python3 -I -c "
import sys
x, y = map(float, sys.argv[1].split(','))
fx, fy = map(float, sys.argv[2].split(','))
moves = [0, 0] + [float(value) for value in sys.argv[3].split(',')]
print(','.join(f'{x + fx + dx:.1f},{y + fy + dy:.1f}' for dx, dy in zip(moves[::2], moves[1::2])))" "$(placed "$offset")" "$from" "$moves")"
      bash "$here/hid.sh" "drag:$timing,$path"
      sleep 1.5
      stand after
      bash "$here/hid.sh" keys > "$out/$mode-keys-$name.txt" ;;
    dragtoy)
      flush
      IFS=: read -r from y timing <<<"$argument"
      start="$(point "$from")"
      pending+=("drag:$timing,$start,${start%%,*},$y") ;;
    holdaty)
      flush
      IFS=: read -r from y approach hold jitter period <<<"$argument"
      start="$(placed "$from")"
      pending+=("glide:0.3,$approach,$hold,${jitter:-0},${period:-0},$start,${start%%,*},$y") ;;
    near)
      flush
      IFS=: read -r offset dx dy gesture extra <<<"$argument"
      pending+=("$gesture:$(beside "$(point "$offset")" "$dx" "$dy")${extra:+,$extra}") ;;
    dragnear)
      flush
      IFS=: read -r offset dx dy timing down <<<"$argument"
      start="$(beside "$(placed "$offset")" "$dx" "$dy")"
      pending+=("timeddrag:$timing,$start,$(shifted "$start" "$down")") ;;
    placeat)
      flush
      IFS=: read -r offset gesture <<<"$argument"
      pending+=("$gesture:$(placed "$offset")") ;;
    refshowat) flush; [ "$mode" = ref ] && { bash "$scenario" notify showat "$argument"; sleep 0.6; } ;;
    showat) flush; bash "$scenario" notify showat "$argument"; sleep 0.6 ;;
    pan)
      flush
      IFS=: read -r from dy timing <<<"$argument"
      start="$(point "$from")"
      pending+=("drag:$timing,$start,$(shifted "$start" "$dy")") ;;
    row)
      flush
      IFS=: read -r kind index down <<<"$argument"
      pending+=("tap:$(place_of_kind "$kind" "$index" "$down")") ;;
    on)
      flush
      IFS=: read -r kind index gesture extra <<<"$argument"
      pending+=("$gesture:$(place_of_kind "$kind" "$index")${extra:+,$extra}") ;;
    panon)
      flush
      IFS=: read -r kind index dy timing <<<"$argument"
      start="$(place_of_kind "$kind" "$index")"
      pending+=("drag:$timing,$start,$(shifted "$start" "$dy")") ;;
    tapacross)
      flush
      IFS=: read -r kind index across <<<"$argument"
      start="$(place_across "$kind" "$index" "$across")"
      pending+=("tap:$start") ;;
    panacross)
      flush
      IFS=: read -r kind index across dy timing <<<"$argument"
      start="$(place_across "$kind" "$index" "$across")"
      pending+=("drag:$timing,$start,$(shifted "$start" "$dy")") ;;
    sidewayson)
      flush
      IFS=: read -r kind index dx timing <<<"$argument"
      start="$(place_of_kind "$kind" "$index")"
      end="$(python3 -I -c "import sys; x, y = map(float, sys.argv[1].split(',')); print(f'{x + float(sys.argv[2]):.1f},{y:.1f}')" "$start" "$dx")"
      pending+=("drag:$timing,$start,$end") ;;
    show) flush; bash "$scenario" notify show "$argument"; sleep 0.6 ;;
    scrolled) flush; bash "$scenario" notify scrolled "$argument"; sleep 0.4 ;;
    logged) flush; cp "$SCENARIO_STDERR-$mode.txt" "$out/$mode-logged-$argument.txt" ;;
    record) flush; bash "$scenario" notify record "$argument" ;;
    touchtiming) flush; bash "$scenario" notify touchtiming "$argument"; sleep 0.6 ;;
    bgscrolled)
      flush
      IFS=, read -r delay name <<<"$argument"
      (sleep "$delay"; bash "$scenario" notify scrolled "$name") & ;;
    alert)
      flush
      rm -f "$data/Documents/alert.json"
      bash "$scenario" notify alert; sleep 0.6
      cp "$data/Documents/alert.json" "$out/$mode-alert-$argument.json" ;;
    alertreplace) flush; bash "$scenario" notify alertreplace "$argument"; sleep 0.6 ;;
    kinds)
      flush
      IFS=: read -r name across <<<"$argument"
      case "$across" in @*) across="$(placed "${across#@}" | cut -d, -f1)" ;; esac
      save_kinds "$name" "$across" ;;
    labels) flush; bash "$here/hid.sh" menu: > "$out/$mode-labels-$argument.txt" ;;
    everylabel) flush; bash "$here/hid.sh" labels > "$out/$mode-every-label-$argument.txt" ;;
    keyson) flush; bash "$here/hid.sh" keys > "$out/$mode-keys-$argument.txt" ;;
    shot) flush; sleep 0.4; bash "$scenario" shot "$out/$mode-$argument.png" ;;
    dump) flush; bash "$scenario" dump "$out/$mode-$argument" ;;
    *) pending+=("${step//\{mode\}/$mode}") ;;
  esac
done
flush
wait
bash "$scenario" dump "$out/$mode-final"
for reading in "$data/Documents/"scrolled-*.txt; do
  [ -e "$reading" ] && cp "$reading" "$out/$mode-$(basename "$reading")"
done
xcrun simctl terminate "$SCENARIO_UDID" "$SCENARIO_BUNDLE" 2>/dev/null || true
