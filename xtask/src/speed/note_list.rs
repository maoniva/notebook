use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;
use crate::speed_budgets::{self, ShareWithin, SpeedBudget};

pub const MEASUREMENT: Measurement = Measurement {
    name: "note-list",
    summary: "scrolls the note list of the large generated library and goes to notes from it",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "note-list.log";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(
        Command::new(root.join(measuring::NOTE_LIST_PROGRAM))
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "The note list: the app's part of each frame as the wheel turns it a row at a time from its end to its \
         start, and of each press on a row that goes to its note, in milliseconds\n"
    );
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    let scrolling = report_one(&log, "note list frame", &speed_budgets::NOTE_LIST_SCROLLING)?;
    let going = report_one(&log, "go to note", &speed_budgets::GOING_TO_A_NOTE)?;
    println!();
    Ok(measuring::Verdict::all([
        scrolling.report(&speed_budgets::NOTE_LIST_SCROLLING),
        going.report(&speed_budgets::GOING_TO_A_NOTE),
    ]))
}

/// The time at a budget's rank of one moment of a log, printed as a row of the table and not yet reported against the
/// budget.
pub struct RankedTimes {
    words: String,
    at_rank: Option<f64>,
}

impl RankedTimes {
    pub fn report(&self, budget: &SpeedBudget<ShareWithin>) -> measuring::Verdict {
        measuring::report_against_budget(budget, &self.words, self.at_rank)
    }
}

pub fn report_one(
    log: &Log,
    moment: &str,
    speed_budget: &SpeedBudget<ShareWithin>,
) -> Result<RankedTimes, String> {
    let times = Sorted::new(
        log.values_of_every(moment, &["ms"])?
            .into_iter()
            .flatten()
            .collect(),
    );
    let budget = speed_budget.limit;
    let at_rank = times.at_rank(budget.fraction());
    println!(
        "| {moment} | {} | {:.2} | {at_rank:.2} | {:.2} |",
        times.count(),
        times.median(),
        times.largest()
    );
    Ok(RankedTimes {
        words: format!(
            "{} in {} within {at_rank:.2} ms",
            budget.count, budget.out_of
        ),
        at_rank: (times.count() > 0).then_some(at_rank),
    })
}
