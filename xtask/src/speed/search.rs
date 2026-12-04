use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::budgets;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;

pub const MEASUREMENT: Measurement = Measurement {
    name: "search",
    summary: "types searches into the notes sidebar's search field over the large generated library",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "search.log";
const BUDGET_ROW: &str = "Searching";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(
        Command::new(root.join(measuring::SEARCH_PROGRAM))
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "Searching: each letter typed into the search field, to the frame that shows the answer to its search, with \
         the search on the storage thread, in milliseconds\n"
    );
    let times = Sorted::new(
        log.values_of_every("search letter", &["ms"])?
            .into_iter()
            .flatten()
            .collect(),
    );
    let budget = budgets::share_within(root, BUDGET_ROW)?;
    let at_rank = times.at_rank(budget.fraction());
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    println!(
        "| search letter | {} | {:.2} | {at_rank:.2} | {:.2} |\n",
        times.count(),
        times.median(),
        times.largest()
    );
    measuring::report_against_budget(
        root,
        BUDGET_ROW,
        &measuring::Reported {
            measured: format!(
                "{} in {} within {at_rank:.2} ms",
                budget.count, budget.out_of
            ),
            within: times.count() > 0 && at_rank <= budget.milliseconds,
            budget: format!(
                "{} in {} within {} ms",
                budget.count, budget.out_of, budget.milliseconds
            ),
        },
    )
}
