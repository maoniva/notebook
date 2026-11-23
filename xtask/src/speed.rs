mod budgets;
mod cold_open;
mod logs;
mod measuring;
mod note_list;
mod notebook_switching;
mod pulling;
mod reading;
mod saving;
mod scrolling;
mod search;
mod slice_writing;
mod statistics;
mod toolbar;
mod typing;
mod virtual_screen;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// A measurement that `cargo xtask speed <name>` takes and holds to its budget.
pub struct Measurement {
    /// The name on the command line.
    pub name: &'static str,
    /// What it measures, in one line.
    pub summary: &'static str,
    /// Takes the measurement, writing its logs into the folder.
    pub take: fn(&Path, &Path) -> Result<(), String>,
    /// Reads the logs in the folder and reports them against the budgets in the workspace's architecture document.
    /// Returns whether every measurement is within its budget.
    pub report: fn(&Path, &Path) -> Result<bool, String>,
}

/// Every measurement, in the order `cargo xtask speed` with no name takes them.
pub const ALL: &[Measurement] = &[
    cold_open::MEASUREMENT,
    scrolling::MEASUREMENT,
    reading::MEASUREMENT,
    typing::MEASUREMENT,
    toolbar::MEASUREMENT,
    saving::MEASUREMENT,
    slice_writing::MEASUREMENT,
    pulling::MEASUREMENT,
    note_list::MEASUREMENT,
    notebook_switching::MEASUREMENT,
    search::MEASUREMENT,
];

/// The usage of `cargo xtask speed`, with the list of measurements.
pub fn usage() -> String {
    let mut usage = "usage: cargo xtask speed [measurement...] [--logs <folder>]\n\n\
                     Without --logs, it builds the programs, measures and keeps the logs under \
                     /var/tmp/notebook-rust/speed/<worktree>/<measurement>.\n\
                     With --logs, it reports the logs already in <folder>/<measurement>.\n\nmeasurements:\n"
        .to_owned();
    for measurement in ALL {
        writeln!(usage, "  {:<10} {}", measurement.name, measurement.summary).unwrap_or_default();
    }
    usage
}

/// Runs `cargo xtask speed` with the arguments after `speed`.
pub fn run(root: &Path, arguments: &[String]) -> ExitCode {
    let Some((names, logs_folder)) = read_arguments(arguments) else {
        eprint!("{}", usage());
        return ExitCode::FAILURE;
    };
    let mut selected = Vec::new();
    for name in &names {
        let Some(measurement) = ALL.iter().find(|measurement| measurement.name == name) else {
            eprint!("there is no measurement named {name}\n\n{}", usage());
            return ExitCode::FAILURE;
        };
        selected.push(measurement);
    }
    if selected.is_empty() {
        selected = ALL.iter().collect();
    }
    match measure_and_report(root, &selected, logs_folder.as_deref()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            println!("cannot measure: {message}");
            ExitCode::FAILURE
        }
    }
}

fn read_arguments(arguments: &[String]) -> Option<(Vec<String>, Option<PathBuf>)> {
    let mut names = Vec::new();
    let mut logs_folder = None;
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        if argument == "--logs" {
            logs_folder = Some(PathBuf::from(arguments.next()?));
        } else if argument.starts_with('-') {
            return None;
        } else {
            names.push(argument.clone());
        }
    }
    Some((names, logs_folder))
}

fn measure_and_report(
    root: &Path,
    selected: &[&Measurement],
    logs_folder: Option<&Path>,
) -> Result<bool, String> {
    let measuring = logs_folder.is_none();
    let logs_folder =
        logs_folder.map_or_else(|| measuring::logs_folder(root), |folder| root.join(folder));
    if measuring {
        measuring::build_programs(root)?;
    }
    let mut within_budgets = true;
    for (index, measurement) in selected.iter().enumerate() {
        let folder = logs_folder.join(measurement.name);
        if measuring {
            measuring::empty_folder(&folder)?;
            (measurement.take)(root, &folder)?;
        }
        if index > 0 {
            println!();
        }
        within_budgets &= (measurement.report)(root, &folder)?;
    }
    if measuring {
        println!("\nLogs: {}", logs_folder.display());
    }
    Ok(within_budgets)
}
