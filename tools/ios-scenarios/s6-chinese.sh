#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
SCENARIO_KEYBOARDS="zh_Hans-Pinyin@sw=Pinyin-Simplified;hw=Automatic" bash "$here/run-scenario.sh" s6-chinese \
  select:983 "soft:nihao" sleep:1 shot:marked dump:marked label:你好 sleep:1 shot:committed dump:committed \
  "soft:womenshipengyou" sleep:1 shot:long dump:long label:我们 sleep:1 shot:first-segment dump:first-segment \
  candidate:0 sleep:1 shot:second-segment dump:second-segment candidate:0 sleep:1 shot:done dump:done
