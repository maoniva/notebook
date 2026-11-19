#!/bin/bash
set -euo pipefail
source /var/tmp/notebook-rust/ticket-10/scripts/env.sh
S=$NB_ROOT/scripts
out=$NB_ROOT/results/smoke
rm -rf "$out"; mkdir -p "$out"
bash $S/scenario.sh install
bash $S/scenario.sh keyboards "en_US@sw=QWERTY;hw=Automatic" "emoji@sw=Emoji"
bash $S/scenario.sh launch ${1:+NB_REFERENCE=textview}
bash $S/hid.sh tap:330,100 wait:1.5 maybe:Continue
sleep 1.5
bash $S/scenario.sh notify select 983
sleep 0.6
bash $S/hid.sh "soft: hello"
bash $S/scenario.sh dump "$out/state"
bash $S/scenario.sh shot "$out/shot.png"
xcrun simctl spawn "$NB_UDID" log show --last 1m --predicate 'process == "NotebookRustHost"' --style compact 2>/dev/null | tail -20 > "$out/log.txt" || true
cat "$out/state.json" | head -c 300; echo
