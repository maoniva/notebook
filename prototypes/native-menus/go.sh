#!/bin/bash
# go.sh <batch>: from Linux, builds and runs a batch and brings the results back
rsync -a /var/tmp/notebook-rust/native-menus/probe/ avinoam.local:/var/tmp/notebook-rust/native-menus-runs/probe/
ssh avinoam.local "cd /var/tmp/notebook-rust/native-menus && . tools/mac-env.sh; P=/var/tmp/notebook-rust/native-menus-runs/probe; sh \$P/build.sh && livetree simulator run --light --wait -- bash \$P/run.sh \$P/$1" 2>&1 | tail -30 | cut -c1-3000
rsync -a avinoam.local:/var/tmp/notebook-rust/native-menus-runs/results/ /var/tmp/notebook-rust/native-menus/results/
