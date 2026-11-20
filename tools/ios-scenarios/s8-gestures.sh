#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bash "$here/run-scenario.sh" s8-gestures \
  "at:479:dtap" sleep:1 shot:word dump:word \
  "at:445:tap" sleep:1 shot:tap dump:tap \
  "at:479:ttap" sleep:1 shot:paragraph dump:paragraph \
  "at:514:hold:0.8" sleep:1 shot:held dump:held \
  "soft:x" sleep:0.5 dump:typed-over-held
