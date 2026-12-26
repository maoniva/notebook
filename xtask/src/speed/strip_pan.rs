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
    measuring::run_into_log(
        Command::new(root.join(measuring::LAYER_SCENARIOS_PROGRAM))
            .arg(SCENARIO)
            .arg(&library),
        &folder.join(LOG_FILE),
    )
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
