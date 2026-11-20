#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bash "$here/run-scenario.sh" s3-suggestions \
  select:983 "soft: beau" sleep:1 shot:partial dump:partial \
  label:beautiful sleep:1 shot:chosen dump:chosen \
  "soft:teh " sleep:0.5 dump:corrected "soft:⌫" sleep:1 shot:revert-offer dump:revert-offer
