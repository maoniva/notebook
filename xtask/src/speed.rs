mod animation;
mod cold_open;
mod first_use;
mod key_parts;
mod layout_settings;
pub mod logs;
pub mod measuring;
mod note_list;
mod notebook_switching;
mod pulling;
mod reading;
pub mod saving;
pub mod scenario_frames;
mod scrolling;
mod search;
mod sidebars;
mod slice_writing;
pub mod statistics;
mod strip_pan;
mod toolbar;
mod typing;
mod unchanged_frame;
pub mod virtual_screen;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// A measurement that `cargo xtask speed <name>` takes and holds to its budget.
pub struct Measurement {
    /// The name on the command line.
    pub name: &'static str,
    /// What it measures, in one line.
    pub summary: &'static str,
    /// Takes the measurement, writing its logs into the folder, on a copy of the large generated library with the
    /// note order named, or none.
    pub take: fn(&Path, &Path, Option<&str>) -> Result<(), String>,
    /// Reads the logs in the folder and reports them against their budgets in `xtask/src/speed_budgets.rs`.
    /// Returns the verdict of its budgets.
    pub report: fn(&Path) -> Result<measuring::Verdict, String>,
    /// Whether it holds its budgets in each note order, so that a run with no note order named takes it once in
    /// each, into a folder of its own named after the order.
    pub in_each_note_order: bool,
}

/// Every measurement, in the order `cargo xtask speed` with no name takes them.
pub const ALL: &[Measurement] = &[
    cold_open::MEASUREMENT,
    scrolling::MEASUREMENT,
    strip_pan::MEASUREMENT,
    reading::MEASUREMENT,
    typing::MEASUREMENT,
    toolbar::MEASUREMENT,
    saving::MEASUREMENT,
    slice_writing::MEASUREMENT,
    pulling::MEASUREMENT,
    note_list::MEASUREMENT,
    notebook_switching::MEASUREMENT,
    layout_settings::MEASUREMENT,
    search::MEASUREMENT,
    sidebars::MEASUREMENT,
    animation::MEASUREMENT,
    unchanged_frame::MEASUREMENT,
    first_use::MEASUREMENT,
];

/// The measurements taken only when named, after those of [`ALL`].
pub const ONLY_WHEN_NAMED: &[Measurement] = &[first_use::ARRANGEMENTS_MEASUREMENT];

/// The usage of `cargo xtask speed`, with the list of measurements.
pub fn usage() -> String {
    let mut usage = "usage: cargo xtask speed [measurement...] [--logs <folder>]\n\n\
                     Without --logs, it builds the programs, measures and keeps the logs under \
                     /var/tmp/notebook-rust/speed/<worktree>/<measurement>.\n\
                     With --logs, it reports the logs already in <folder>/<measurement>, or in a folder of each note \
                     order in it.\n\nmeasurements:\n"
        .to_owned();
    for measurement in ALL.iter().chain(ONLY_WHEN_NAMED) {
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
        let Some(measurement) = ALL
            .iter()
            .chain(ONLY_WHEN_NAMED)
            .find(|measurement| measurement.name == name)
        else {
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
    let named_order = std::env::var(measuring::NOTE_ORDER_VARIABLE).ok();
    let mut within_budgets = true;
    for (index, measurement) in selected.iter().enumerate() {
        let folder = logs_folder.join(measurement.name);
        if index > 0 {
            println!();
        }
        let mut orders: Vec<Option<&str>> =
            if measurement.in_each_note_order && named_order.is_none() {
                measuring::NOTE_ORDERS
                    .iter()
                    .copied()
                    .filter(|order| measuring || folder.join(order).is_dir())
                    .map(Some)
                    .collect()
            } else {
                Vec::new()
            };
        let in_each = !orders.is_empty();
        if orders.is_empty() {
            orders.push(named_order.as_deref());
        }
        for (order_index, note_order) in orders.iter().copied().enumerate() {
            let folder = note_order
                .filter(|_| in_each)
                .map_or_else(|| folder.clone(), |order| folder.join(order));
            if measuring {
                measuring::empty_folder(&folder)?;
                (measurement.take)(root, &folder, note_order)?;
            }
            if let Some(order) = note_order.filter(|_| in_each) {
                if order_index > 0 {
                    println!();
                }
                println!("In the {order} note order:\n");
            }
            within_budgets &= (measurement.report)(&folder)?.passes();
        }
    }
    if measuring {
        println!("\nLogs: {}", logs_folder.display());
    }
    Ok(within_budgets)
}
