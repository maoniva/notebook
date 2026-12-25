use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;
use crate::speed_budgets::{self, ShareWithin, SpeedBudget};

pub const MEASUREMENT: Measurement = Measurement {
    name: "layout-settings",
    summary: "changes each setting the notes are laid out at in the settings pane, and drags one over the appearance preview, over the large \
              generated library",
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

struct TimedChange {
    name: &'static str,
    logged_as: String,
    budget: &'static SpeedBudget<ShareWithin>,
}

fn timed_changes() -> Vec<TimedChange> {
    let mut changes: Vec<TimedChange> = SETTINGS
        .into_iter()
        .map(|setting| TimedChange {
            name: setting,
            logged_as: format!("change layout setting {setting}"),
            budget: &speed_budgets::CHANGING_A_LAYOUT_SETTING,
        })
        .collect();
    changes.push(TimedChange {
        name: "line height, over the appearance preview",
        logged_as: "drag over appearance preview".to_owned(),
        budget: &speed_budgets::DRAGGING_OVER_THE_APPEARANCE_PREVIEW,
    });
    changes
}

fn report(folder: &Path) -> Result<measuring::Verdict, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    println!(
        "Changing a setting the notes are laid out at: the app's part of each change in the settings pane and the \
         frame that lays the notes out at it, in milliseconds\n"
    );
    println!("| Setting | Times | Median | Budget's share within | Slowest |");
    println!("|---|---|---|---|---|");
    let mut measured = Vec::new();
    for change in timed_changes() {
        let times = Sorted::new(
            log.values_of_every(&change.logged_as, &["ms"])?
                .into_iter()
                .flatten()
                .collect(),
        );
        let at_rank = times.at_rank(change.budget.limit.fraction());
        println!(
            "| {} | {} | {:.2} | {at_rank:.2} | {:.2} |",
            change.name,
            times.count(),
            times.median(),
            times.largest()
        );
        measured.push((change, (times.count() > 0).then_some(at_rank)));
    }
    println!();
    let mut verdicts = Vec::new();
    for (change, at_rank) in measured {
        let limit = change.budget.limit;
        verdicts.push(measuring::report_against_budget(
            change.budget,
            &format!(
                "{} {} in {} within {:.2} ms",
                change.name,
                limit.count,
                limit.out_of,
                at_rank.unwrap_or(f64::NAN)
            ),
            at_rank,
        ));
    }
    Ok(measuring::Verdict::all(verdicts))
}
