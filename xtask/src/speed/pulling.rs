use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::note_list::report_one;
use super::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};

pub const MEASUREMENT: Measurement = Measurement {
    name: "saving-while-pulling",
    summary: "types and saves in the 8,200-block note on the test host while the sync engine pulls and applies \
              another device's library of 20,152 records",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "saving-while-pulling.log";
const MOMENTS: [(&str, &str); 3] = [
    ("key", "The work for one keystroke while a pull is applied"),
    ("save", "Saving while a pull is applied"),
    (
        "taking in",
        "Taking in the sync engine's messages while a pull is applied",
    ),
];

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
        Command::new(root.join(measuring::SAVING_WHILE_PULLING_PROGRAM))
            .arg(&library)
            .arg(folder.join("other-device.sqlite"))
            .stdout(log),
    )?;
    quiet.release()
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let pulled = log.value("pulled", "blocks")?;
    println!(
        "Typing and saving while a pull is applied: the app on the test host joins another device's library and \
         pulls it, holding {pulled} blocks after, while a letter is typed every 50 ms and a save comes due after \
         every 4; each letter with its frame, each save, and each wake that takes in the sync engine's messages, \
         writing its remote changes, with its frame, in milliseconds\n"
    );
    println!("| What | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    let mut reported = Vec::new();
    for (moment, row) in MOMENTS {
        reported.push((row, report_one(root, &log, moment, row)?));
    }
    println!();
    let mut within_every = true;
    for (row, one) in reported {
        within_every &=
            measuring::report_against_budget(row, &one.measured, one.within, &one.budget);
    }
    Ok(within_every)
}
