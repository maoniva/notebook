#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
SCENARIO_KEYBOARDS="ja_JP-Romaji@sw=QWERTY-Japanese;hw=Automatic" bash "$here/run-scenario.sh" s5-japanese \
  select:983 "soft:nihongo" sleep:1 shot:marked dump:marked \
  label:日本語 sleep:1 shot:committed dump:committed \
  "soft:kyouha" sleep:1 shot:segment dump:segment candidate:0 sleep:1 dump:segment-chosen \
  "soft:iitenki" sleep:1 shot:continued-marked candidate:0 sleep:1 shot:continued dump:continued
SCENARIO_KEYBOARDS="ja_JP-Kana@sw=Kana;hw=Automatic" bash "$here/run-scenario.sh" s5-kana \
  select:983 "soft:なな" sleep:1 "soft:ははははは" sleep:1 "soft:わわわ" sleep:1 shot:marked dump:marked \
  candidate:0 sleep:1 shot:committed dump:committed
