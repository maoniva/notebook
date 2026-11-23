//! Runs many generated multi-device runs: `run-generated-runs [<first-seed> <seeds> <length>]`, by default seeds 1000
//! to 1299 of 60 entries each, past the fixed seeds the test program runs.
//!
//! It runs the schedule of each seed from `first-seed` on, `seeds` of them, each of `length` entries, and writes a
//! line for each seed that passes. Each that fails is shrunk to its shortest failing schedule, which is written out
//! as a script with its seed; the program then goes on with the next seed, and exits with a failure once all have
//! run if any failed.
//!
//! Each seed runs in a program of its own, this one started again with `--once` or `--shrunk` before the seed and
//! the length, so that a run that never ends is stopped after [`RUN_LIMIT`], or its shrinking after
//! [`SHRINKING_LIMIT`], and fails with its seed while the seeds after it still run.

use std::io::Read as _;
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use notebook_test_support::GeneratedRun;

const DEFAULT_SEEDS: [u64; 3] = [1000, 300, 60];

/// How long one run of a seed's schedule may take; one takes a few seconds.
const RUN_LIMIT: Duration = Duration::from_secs(120);

/// How long shrinking a failing seed's schedule may take, each of its runs a few seconds.
const SHRINKING_LIMIT: Duration = Duration::from_secs(1200);

const POLL_INTERVAL: Duration = Duration::from_millis(100);

enum Ended {
    Passed,
    Failed(String),
    Stopped,
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        Some(mode @ ("--once" | "--shrunk")) => run_one_seed(mode, &arguments[1..]),
        _ => run_seeds(&arguments),
    }
}

fn numbers_of(arguments: &[String]) -> Option<Vec<u64>> {
    arguments.iter().map(|word| word.parse().ok()).collect()
}

fn run_one_seed(mode: &str, arguments: &[String]) -> ExitCode {
    let numbers = numbers_of(arguments);
    let Some(&[seed, length]) = numbers.as_deref() else {
        eprintln!("usage: run-generated-runs {mode} <seed> <length>");
        return ExitCode::from(2);
    };
    let run = GeneratedRun {
        seed,
        length: usize::try_from(length).unwrap_or(usize::MAX),
        last_steps: Vec::new(),
    };
    let result = if mode == "--once" {
        run.run_unshrunk()
    } else {
        run.run()
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            println!("{failure}");
            ExitCode::FAILURE
        }
    }
}

fn run_seeds(arguments: &[String]) -> ExitCode {
    let numbers = if arguments.is_empty() {
        Some(DEFAULT_SEEDS.to_vec())
    } else {
        numbers_of(arguments)
    };
    let Some([first_seed, seeds, length]) = numbers.as_deref() else {
        eprintln!("usage: run-generated-runs [<first-seed> <seeds> <length>]");
        return ExitCode::from(2);
    };
    let mut failed = 0;
    for seed in *first_seed..first_seed + seeds {
        let line = match run_in_its_own_program("--once", seed, *length, RUN_LIMIT) {
            Ended::Passed => format!("seed {seed}: passed"),
            Ended::Stopped => format!(
                "seed {seed}: fails, as its run did not end within {} s",
                RUN_LIMIT.as_secs()
            ),
            Ended::Failed(_) => {
                match run_in_its_own_program("--shrunk", seed, *length, SHRINKING_LIMIT) {
                    Ended::Failed(report) => report,
                    Ended::Passed => {
                        format!("seed {seed}: fails, and passes when run again to shrink it")
                    }
                    Ended::Stopped => format!(
                        "seed {seed}: fails, and shrinking it did not end within {} s",
                        SHRINKING_LIMIT.as_secs()
                    ),
                }
            }
        };
        if !line.ends_with(": passed") {
            failed += 1;
        }
        println!("{}", line.trim_end());
    }
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        eprintln!("run-generated-runs: {failed} of {seeds} seeds failed");
        ExitCode::FAILURE
    }
}

fn run_in_its_own_program(mode: &str, seed: u64, length: u64, limit: Duration) -> Ended {
    let program = std::env::current_exe().unwrap_or_else(|_| "run-generated-runs".into());
    let child = Command::new(program)
        .args([mode.to_owned(), seed.to_string(), length.to_string()])
        .stdout(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => {
            return Ended::Failed(format!("seed {seed}: its program did not start: {error}"));
        }
    };
    let report = read_in_the_background(&mut child);
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let report = report.join().unwrap_or_default();
                return if status.success() {
                    Ended::Passed
                } else if report.trim().is_empty() {
                    Ended::Failed(format!("seed {seed}: its program ended with {status}"))
                } else {
                    Ended::Failed(report)
                };
            }
            Ok(None) if started.elapsed() < limit => std::thread::sleep(POLL_INTERVAL),
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Ended::Stopped;
            }
        }
    }
}

fn read_in_the_background(child: &mut Child) -> std::thread::JoinHandle<String> {
    let mut output = child.stdout.take();
    std::thread::spawn(move || {
        let mut report = String::new();
        if let Some(output) = output.as_mut() {
            let _ = output.read_to_string(&mut report);
        }
        report
    })
}
