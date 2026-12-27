# The recordings of the native sheet prototype

Not for `main`; the findings are in `docs/research/ios-native-sheet.md` there.

- The library: `livetree task -- cargo run -q -p notebook-test-support --bin generate-library -- small --path /var/tmp/notebook-rust/965/small.sqlite`
- The simulator: the one `livetree simulator run --light --wait` leased, on iOS 26.5 (`xcrun simctl list devices booted`); `hid.sh labels` gave the app 402 by 874 points.
- `try.sh <steps>` runs a steps file. `first.sh` to `fourth.sh` (recordings 0 to 3) ran with the host's outer scroll view as the sheet's scroller, but for steps named `plain`; `fifth.sh` and `sixth.sh` (4 and 5) with a child scroll view; `seventh.sh` (6 and 7) with the slider's rule too.
- `recordings.tar.gz` holds each step's line for each refresh, and `readings.txt` what `read.py` prints of them.
- Negative frame counts are of a sheet that closed: its counters read 0 once it is gone.
