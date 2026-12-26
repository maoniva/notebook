#!/bin/bash
# Shows misspelled words in the app and in UITextView in the leased simulator, for each pair of the text view's
# spellCheckingType and autocorrectionType named, as <spelling>-<correcting>. The bundle is notebook-ios-scenarios
# built with text-view-traits.patch, and the library is made from note.txt with generate-library --text. On the Mac:
#   livetree simulator run --light --wait -- bash docs/research/spelling/underlines.sh <bundle> <library> \
#     yes-yes yes-no no-yes no-no default-default
set -u
here="$(cd "$(dirname "$0")" && pwd)"
scenarios="$here/../../../tools/ios-scenarios"
export SCENARIO_LIBRARY="$2" SCENARIO_NOTE="$here/note.txt"
export SCENARIO_RESULTS="${SCENARIO_RESULTS:-/var/tmp/notebook-rust/spelling/results}"
export SCENARIO_STDERR="$HOME/Library/Caches/notebook-spelling"
bash "$scenarios/scenario.sh" install "$1"
trap 'bash "$scenarios/scenario.sh" uninstall; rm -f "$SCENARIO_STDERR"-*.txt' EXIT
shift 2
for traits in "$@"; do
  export SIMCTL_CHILD_NOTEBOOK_TRY_SPELL="${traits%-*}" SIMCTL_CHILD_NOTEBOOK_TRY_CORRECT="${traits#*-}"
  rm -f "$SCENARIO_STDERR"-*.txt
  bash "$scenarios/run-scenario.sh" "$traits" \
    sleep:1 shot:opened select:221 "soft: recieve" sleep:1 shot:typing "soft: " sleep:1.5 shot:finished \
    "soft:xqzvk " sleep:1.5 shot:typed dump:typed \
    at:226:tap sleep:1.5 shot:typed-tapped menu at:226:tap sleep:1.5 shot:typed-tapped-again menu at:20:tap sleep:1.5 \
    at:142:tap sleep:1.5 shot:opened-tapped menu at:20:tap sleep:1.5 shot:opened-left \
    at:142:tap sleep:1.5 at:142:tap sleep:1.5 shot:opened-tapped-again menu maybe:receive sleep:1 shot:chosen dump:chosen \
    undo sleep:1 shot:undone dump:undone at:176:dtap sleep:1.5 shot:selected menu
  for mode in ref app; do cp "$SCENARIO_STDERR-$mode.txt" "$SCENARIO_RESULTS/$traits/$mode-calls.txt" 2>/dev/null; done
done
