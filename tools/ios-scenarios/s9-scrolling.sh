#!/bin/bash
# A real pan scrolls the notebook view with a caret and then with a selected word, and holds it there while a
# screenshot is taken, then lets go: the caret and the selection handles must stay on their text in every shot.
# Only the app runs it; the shots are looked at, as there is no reference to compare them with. S9_CARET and S9_WORD
# are offsets of the input text inside words, and S9_PAN one away from them that each pan starts at, so that it
# scrolls and moves neither the caret nor a handle; the defaults suit short-note.txt. The large generated library's
# input text starts with an empty block, and 14, 9 and 100 suit it.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
source "$here/env.sh"
out="$SCENARIO_RESULTS/s9-scrolling"
SCENARIO_MODES=app bash "$here/run-scenario.sh" s9-scrolling \
  "at:${S9_CARET:-12}:tap" sleep:1 shot:caret dump:caret \
  "bgshot:3,$out/app-caret-pulled-down.png" "pan:${S9_PAN:-1}:200:0.2,0.6,4" sleep:1.5 shot:caret-let-go dump:caret-let-go \
  "bgshot:3,$out/app-caret-pushed-up.png" "pan:${S9_PAN:-1}:-200:0.2,0.6,4" sleep:1.5 shot:caret-let-go-again \
  "at:${S9_WORD:-24}:dtap" sleep:1 shot:word dump:word \
  "bgshot:3,$out/app-word-pulled-down.png" "pan:${S9_PAN:-1}:200:0.2,0.6,4" sleep:1.5 shot:word-let-go dump:word-let-go \
  "bgshot:3,$out/app-word-pushed-up.png" "pan:${S9_PAN:-1}:-200:0.2,0.6,4" sleep:1.5 shot:word-let-go-again
