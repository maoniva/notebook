use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;
use crate::speed_budgets;

pub const MEASUREMENT: Measurement = Measurement {
    name: "sidebars",
    summary: "opens and closes the info sidebar and the notes sidebar over the large generated library",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "sidebars.log";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    measuring::run_into_log(
        Command::new(root.join(measuring::SIDEBARS_PROGRAM)).arg(&library),
        &folder.join(LOG_FILE),
    )
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "Opening and closing a sidebar: the app's part of each frame while a sidebar slides, in milliseconds\n"
    );
    let times = Sorted::new(
        log.values_of_every("sidebar frame", &["ms"])?
            .into_iter()
            .flatten()
            .collect(),
    );
    let budget = speed_budgets::SIDEBARS.limit;
    let at_rank = times.at_rank(budget.fraction());
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    println!(
        "| sidebar frame | {} | {:.2} | {at_rank:.2} | {:.2} |\n",
        times.count(),
        times.median(),
        times.largest()
    );
    Ok(measuring::report_against_budget(
        &speed_budgets::SIDEBARS,
        &format!(
            "{} in {} within {at_rank:.2} ms",
            budget.count, budget.out_of
        ),
        (times.count() > 0).then_some(at_rank),
    ))
}
