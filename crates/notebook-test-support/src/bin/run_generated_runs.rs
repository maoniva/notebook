//! Runs many generated multi-device runs: `run-generated-runs [<first-seed> <seeds> <length>]`, by default seeds 1000
//! to 1299 of 60 entries each, past the fixed seeds the test program runs.
//!
//! It runs the schedule of each seed from `first-seed` on, `seeds` of them, each of `length` entries, and writes a
//! line for each seed that passes. Each that fails is shrunk to its shortest failing schedule, which is written out
//! as a script with its seed; the program then goes on with the next seed, and exits with a failure once all have
//! run if any failed.
//!
//! Each seed runs in a program of its own, this one started again with `--once` or `--shrunk` before the seed and
//! the length, so that a run that never ends is stopped after 120 s, or its shrinking after 1,200 s,
//! and fails with its seed while the seeds after it still run.

use std::process::ExitCode;

use notebook_test_support::run_generated_runs;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    run_generated_runs(&arguments)
}
