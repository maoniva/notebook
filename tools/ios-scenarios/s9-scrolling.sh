#!/bin/bash
# A real pan scrolls the notebook view with a caret and then with a selected word, and holds it there while a
# screenshot is taken, then lets go: the caret and the selection handles must stay on their text in every shot.
# Only the app runs it; the shots are looked at, as there is no reference to compare them with. Each pan starts on
# the first line, away from the caret, so that it scrolls and does not move the caret.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s9-scrolling"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s9-scrolling \
  "at:45:tap" sleep:1 shot:caret \
  "bgshot:3,$out/app-caret-pulled-down.png" "pan:5:200:0.2,0.6,4" sleep:1.5 shot:caret-let-go \
  "bgshot:3,$out/app-caret-pushed-up.png" "pan:5:-200:0.2,0.6,4" sleep:1.5 shot:caret-let-go-again \
  "at:50:dtap" sleep:1 shot:word \
  "bgshot:3,$out/app-word-pulled-down.png" "pan:5:200:0.2,0.6,4" sleep:1.5 shot:word-let-go \
  "bgshot:3,$out/app-word-pushed-up.png" "pan:5:-200:0.2,0.6,4" sleep:1.5 shot:word-let-go-again
