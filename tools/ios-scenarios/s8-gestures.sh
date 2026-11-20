#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bash "$here/run-scenario.sh" s8-gestures \
  "at:1150:dtap" sleep:1 shot:word dump:word \
  "at:1100:tap" sleep:1 shot:tap dump:tap \
  "at:1150:ttap" sleep:1 shot:paragraph dump:paragraph \
  "at:1060:hold:0.8" sleep:1 shot:held dump:held
