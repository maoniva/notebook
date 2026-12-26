use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;
use crate::speed_budgets;

pub const MEASUREMENT: Measurement = Measurement {
    name: "notebooks",
    summary: "switches between the large generated library's notebook and a second one",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "notebook-switching.log";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    measuring::run_into_log(
        Command::new(root.join(measuring::NOTEBOOK_SWITCHING_PROGRAM)).arg(&library),
        &folder.join(LOG_FILE),
    )
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "Switching notebooks: the app's part of each press on the other notebook in the notebook switcher's menu and \
         the frame after it, in milliseconds\n"
    );
    let times = Sorted::new(
        log.values_of_every("switch notebook", &["ms"])?
            .into_iter()
            .flatten()
            .collect(),
    );
    let budget = speed_budgets::SWITCHING_NOTEBOOKS.limit;
    let at_rank = times.at_rank(budget.fraction());
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    println!(
        "| switch notebook | {} | {:.2} | {at_rank:.2} | {:.2} |\n",
        times.count(),
        times.median(),
        times.largest()
    );
    Ok(measuring::report_against_budget(
        &speed_budgets::SWITCHING_NOTEBOOKS,
        &format!(
            "{} in {} within {at_rank:.2} ms",
            budget.count, budget.out_of
        ),
        (times.count() > 0).then_some(at_rank),
    ))
}
