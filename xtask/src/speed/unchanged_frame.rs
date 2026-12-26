use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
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
    measuring::run_into_log(
        Command::new(root.join(measuring::UNCHANGED_FRAMES_PROGRAM)).arg(&library),
        &folder.join(LOG_FILE),
    )
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!("A frame in which nothing changed: the app's part of each, in milliseconds\n");
    measuring::report_times_of_every("unchanged frame", &log, &speed_budgets::UNCHANGED_FRAME)
}
