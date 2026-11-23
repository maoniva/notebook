//! Runs many generated multi-device runs: `run-generated-runs [<first-seed> <seeds> <length>]`, by default seeds 1000
//! to 1299 of 60 entries each, past the fixed seeds the test program runs.
//!
//! It runs the schedule of each seed from `first-seed` on, `seeds` of them, each of `length` entries, and writes a
//! line for each seed that passes. Each that fails is shrunk to its shortest failing schedule, which is written out
//! as a script with its seed; the program then goes on with the next seed, and exits with a failure once all have
//! run if any failed.

use std::process::ExitCode;

use notebook_test_support::GeneratedRun;

const DEFAULT_SEEDS: [u64; 3] = [1000, 300, 60];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let numbers: Option<Vec<u64>> = if arguments.is_empty() {
        Some(DEFAULT_SEEDS.to_vec())
    } else {
        arguments.iter().map(|word| word.parse().ok()).collect()
    };
    let Some([first_seed, seeds, length]) = numbers.as_deref() else {
        eprintln!("usage: run-generated-runs [<first-seed> <seeds> <length>]");
        return ExitCode::from(2);
    };
    let mut failed = 0;
    for seed in *first_seed..first_seed + seeds {
        let run = GeneratedRun {
            seed,
            length: usize::try_from(*length).unwrap_or(usize::MAX),
            last_steps: Vec::new(),
        };
        match run.run() {
            Ok(()) => println!("seed {seed}: passed"),
            Err(failure) => {
                failed += 1;
                println!("{failure}");
            }
        }
    }
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        eprintln!("run-generated-runs: {failed} of {seeds} seeds failed");
        ExitCode::FAILURE
    }
}
