use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use crate::speed_budgets;

pub const MEASUREMENT: Measurement = Measurement {
    name: "animation",
    summary: "moves a box on a spring on the kit's animation page of the test app, 40 times",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "animation.log";

fn take(root: &Path, folder: &Path, _: Option<&str>) -> Result<(), String> {
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(Command::new(root.join(measuring::ANIMATION_PROGRAM)).stdout(log))?;
    quiet.release()
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "A frame with one animation running: the app's part of each frame while the box moves, in milliseconds\n"
    );
    measuring::report_times_of_every("animation frame", &log, &speed_budgets::ANIMATION_FRAME)
}
