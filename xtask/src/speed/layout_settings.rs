use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;
use crate::speed_budgets;

pub const MEASUREMENT: Measurement = Measurement {
    name: "layout-settings",
    summary: "changes each setting the notes are laid out at in the settings pane over the large generated library",
    take,
    report,
    in_each_note_order: false,
};

const SETTINGS: [&str; 7] = [
    "font",
    "weight",
    "line height",
    "text width",
    "paragraph spacing",
    "first line indent",
    "list item spacing",
];
const LOG_FILE: &str = "layout-settings.log";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    let log_path = folder.join(LOG_FILE);
    let log = File::create(&log_path)
        .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
    let quiet = measuring::QuietLease::acquire()?;
    measuring::wait_before_launch();
    measuring::run_to_end(
        Command::new(root.join(measuring::LAYOUT_SETTINGS_PROGRAM))
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "Changing a setting the notes are laid out at: the app's part of each change in the settings pane and the \
         frame that lays the notes out at it, in milliseconds\n"
    );
    println!("| Setting | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    let budget = speed_budgets::CHANGING_A_LAYOUT_SETTING.limit;
    let mut measured = Vec::new();
    for setting in SETTINGS {
        let times = Sorted::new(
            log.values_of_every(&format!("change layout setting {setting}"), &["ms"])?
                .into_iter()
                .flatten()
                .collect(),
        );
        let at_rank = times.at_rank(budget.fraction());
        println!(
            "| {setting} | {} | {:.2} | {at_rank:.2} | {:.2} |",
            times.count(),
            times.median(),
            times.largest()
        );
        measured.push((setting, (times.count() > 0).then_some(at_rank)));
    }
    println!();
    let mut verdicts = Vec::new();
    for (setting, at_rank) in measured {
        verdicts.push(measuring::report_against_budget(
            &speed_budgets::CHANGING_A_LAYOUT_SETTING,
            &format!(
                "{setting} {} in {} within {:.2} ms",
                budget.count,
                budget.out_of,
                at_rank.unwrap_or(f64::NAN)
            ),
            at_rank,
        ));
    }
    Ok(measuring::Verdict::all(verdicts))
}
