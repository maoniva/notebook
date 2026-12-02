use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::budgets;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;

pub const MEASUREMENT: Measurement = Measurement {
    name: "saving",
    summary: "saves 3 unsaved blocks of the 8,200-block note of the large generated library, 100 times",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "saving.log";
const BUDGET_ROW: &str = "Saving 3 unsaved blocks";
pub const LONG_NOTE: u32 = 121;
pub const BLOCK_IN_LONG_NOTE: u32 = 4100;

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    measuring::save_viewport_anchor(root, &library, LONG_NOTE, BLOCK_IN_LONG_NOTE)?;
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(
        Command::new(root.join(measuring::SAVING_PROGRAM))
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let times: Vec<f64> = log
        .values_of_every("save", &["ms"])?
        .into_iter()
        .flatten()
        .collect();
    let first = times.first().copied().unwrap_or(0.0);
    let saves = Sorted::new(times);
    let budget = budgets::share_within(root, BUDGET_ROW)?;
    let at_rank = saves.at_rank(budget.fraction());
    println!(
        "Saving: 3 unsaved blocks of the 8,200-block note at a time, with the viewport anchor, waiting for storage \
         to answer, in milliseconds\n"
    );
    println!(
        "| Saves | First | Median | {} in {} within | Slowest |",
        budget.count, budget.out_of
    );
    println!("|---|---|---|---|---|");
    println!(
        "| {} | {first:.2} | {:.2} | {at_rank:.2} | {:.2} |\n",
        saves.count(),
        saves.median(),
        saves.largest()
    );
    measuring::report_against_budget(
        root,
        BUDGET_ROW,
        &measuring::Reported {
            measured: format!(
                "{} in {} within {at_rank:.2} ms",
                budget.count, budget.out_of
            ),
            within: saves.count() > 0 && at_rank <= budget.milliseconds,
            budget: format!("{} ms", budget.milliseconds),
        },
    )
}
