use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::scenario_frames::ScenarioFrames;
use crate::speed_budgets;

pub const MEASUREMENT: Measurement = Measurement {
    name: "strip-pan",
    summary: "pans the strip of the large generated library, drawn on the graphics card off the screen at an \
              iPhone's size",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "strip-pan.log";
const SCENARIO: &str = "strip-pan";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(
        Command::new(root.join(measuring::LAYER_SCENARIOS_PROGRAM))
            .arg(SCENARIO)
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let drawings = ScenarioFrames::read(&log)?.drawings();
    println!(
        "The strip's pan: each frame's drawing, the main thread and the graphics card together, in milliseconds\n"
    );
    Ok(measuring::report_times(
        "strip pan frame",
        &drawings,
        &speed_budgets::STRIP_PAN,
    ))
}
