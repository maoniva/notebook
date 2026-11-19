#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bash "$here/run-scenario.sh" s2-autocorrect \
  select:983 "soft: teh" shot:teh-typed "soft: " shot:teh-space dump:teh \
  "soft:dont im here" dump:words \
  "soft:  " shot:double-space dump:double-space \
  "soft:next " dump:capital \
  "soft:it's \"quoted\" " shot:quotes dump:quotes
