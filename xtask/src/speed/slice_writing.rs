use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::budgets;
use super::logs::Log;
use super::measuring;
use super::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};
use super::statistics::Sorted;

pub const MEASUREMENT: Measurement = Measurement {
    name: "slice-writing",
    summary: "writes 32 changed blocks of the 8,200-block note in one save on the storage thread, 100 times",
    take,
    report,
};

const LOG_FILE: &str = "slice-writing.log";
const BUDGET_ROW: &str = "Writing a slice of 32 blocks";

fn take(root: &Path, folder: &Path) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library)?;
    measuring::save_viewport_anchor(root, &library, LONG_NOTE, BLOCK_IN_LONG_NOTE)?;
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(
        Command::new(root.join(measuring::SLICE_WRITING_PROGRAM))
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let times: Vec<f64> = log
        .values_of_every("slice", &["ms"])?
        .into_iter()
        .flatten()
        .collect();
    let first = times.first().copied().unwrap_or(0.0);
    let writes = Sorted::new(times);
    let budget = budgets::share_within(root, BUDGET_ROW)?;
    let at_rank = writes.at_rank(budget.fraction());
    println!(
        "Writing a slice: 32 changed blocks of the 8,200-block note in one save, on the storage thread with the \
         change queue's triggers, waiting for its reply, in milliseconds\n"
    );
    println!(
        "| Writes | First | Median | {} in {} within | Slowest |",
        budget.count, budget.out_of
    );
    println!("|---|---|---|---|---|");
    println!(
        "| {} | {first:.2} | {:.2} | {at_rank:.2} | {:.2} |\n",
        writes.count(),
        writes.median(),
        writes.largest()
    );
    Ok(measuring::report_against_budget(
        BUDGET_ROW,
        &format!(
            "{} in {} within {at_rank:.2} ms",
            budget.count, budget.out_of
        ),
        writes.count() > 0 && at_rank <= budget.milliseconds,
        &format!("{} ms", budget.milliseconds),
    ))
}
