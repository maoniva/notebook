use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;
use crate::speed_budgets;

pub const MEASUREMENT: Measurement = Measurement {
    name: "unchanged-frame",
    summary: "draws frames in which nothing changed over the large generated library with both sidebars open, 1,000 times",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "unchanged-frame.log";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(
        Command::new(root.join(measuring::UNCHANGED_FRAMES_PROGRAM))
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!("A frame in which nothing changed: the app's part of each, in milliseconds\n");
    let times = Sorted::new(
        log.values_of_every("unchanged frame", &["ms"])?
            .into_iter()
            .flatten()
            .collect(),
    );
    let budget = speed_budgets::UNCHANGED_FRAME.limit;
    let at_rank = times.at_rank(budget.fraction());
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    println!(
        "| unchanged frame | {} | {:.3} | {at_rank:.3} | {:.3} |\n",
        times.count(),
        times.median(),
        times.largest()
    );
    Ok(measuring::report_against_budget(
        &speed_budgets::UNCHANGED_FRAME,
        &format!(
            "{} in {} within {at_rank:.3} ms",
            budget.count, budget.out_of
        ),
        (times.count() > 0).then_some(at_rank),
    ))
}
