#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bash "$here/run-scenario.sh" s1-typing \
  select:1146 "soft:Fresh " shot:start dump:start \
  "soft:\n" dump:return \
  select:1012 "soft:also " dump:middle \
  select:984 "soft:⌫" dump:join \
  select:983 "soft: And more" shot:end dump:end \
  select:159 "soft:⌫⌫⌫" dump:flags \
  select:95 "soft:⌫" dump:family \
  select:63 "soft:⌫⌫⌫⌫⌫⌫⌫⌫" shot:emoji dump:emoji-tail
