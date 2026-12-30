#!/bin/bash
# go.sh <batch>: from Linux, builds and runs a batch on the Mac and brings the results back
here="$(cd "$(dirname "$0")" && pwd)"
rsync -a "$here/" avinoam.local:/var/tmp/notebook-rust/native-views-runs/probe/
ssh avinoam.local "cd /var/tmp/notebook-rust/native-views && . tools/mac-env.sh; P=/var/tmp/notebook-rust/native-views-runs/probe; sh \$P/build.sh && livetree simulator run --light --wait -- bash \$P/run.sh \$P/$1" 2>&1 | tail -${2:-15} | cut -c1-600
rsync -a avinoam.local:/var/tmp/notebook-rust/native-views-runs/results/ /var/tmp/notebook-rust/native-views/results/
