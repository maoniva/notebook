use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::budgets;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;

pub const MEASUREMENT: Measurement = Measurement {
    name: "note-list",
    summary: "scrolls the note list of the large generated library and goes to notes from it",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "note-list.log";
const SCROLLING_BUDGET_ROW: &str = "Scrolling the note list";
const GOING_BUDGET_ROW: &str = "Going to a note from the note list";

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

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "The note list: the app's part of each frame as the wheel turns it a row at a time from its end to its \
         start, and of each press on a row that goes to its note, in milliseconds\n"
    );
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    let scrolling = report_one(root, &log, "note list frame", SCROLLING_BUDGET_ROW)?;
    let going = report_one(root, &log, "go to note", GOING_BUDGET_ROW)?;
    println!();
    let within_scrolling = measuring::report_against_budget(
        SCROLLING_BUDGET_ROW,
        &scrolling.measured,
        scrolling.within,
        &scrolling.budget,
    );
    let within_going = measuring::report_against_budget(
        GOING_BUDGET_ROW,
        &going.measured,
        going.within,
        &going.budget,
    );
    Ok(within_scrolling && within_going)
}

pub struct Reported {
    pub measured: String,
    pub within: bool,
    pub budget: String,
}

pub fn report_one(root: &Path, log: &Log, moment: &str, row: &str) -> Result<Reported, String> {
    let times = Sorted::new(
        log.values_of_every(moment, &["ms"])?
            .into_iter()
            .flatten()
            .collect(),
    );
    let budget = budgets::share_within(root, row)?;
    let at_rank = times.at_rank(budget.fraction());
    println!(
        "| {moment} | {} | {:.2} | {at_rank:.2} | {:.2} |",
        times.count(),
        times.median(),
        times.largest()
    );
    Ok(Reported {
        measured: format!(
            "{} in {} within {at_rank:.2} ms",
            budget.count, budget.out_of
        ),
        within: times.count() > 0 && at_rank <= budget.milliseconds,
        budget: format!(
            "{} in {} within {} ms",
            budget.count, budget.out_of, budget.milliseconds
        ),
    })
}
