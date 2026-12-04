use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::budgets;
use super::logs::Log;
use super::measuring;
use super::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};
use super::statistics::Sorted;

pub const MEASUREMENT: Measurement = Measurement {
    name: "slice-writing",
    summary: "applies remote changes of 4, 8, 16 and 32 changed blocks of the 8,200-block note on the storage \
              thread, 100 of each",
    take,
    report,
    in_each_note_order: false,
};

const LOG_FILE: &str = "slice-writing.log";
const BUDGET_ROW: &str = "Writing a remote change of one slice";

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
        Command::new(root.join(measuring::SLICE_WRITING_PROGRAM))
            .arg(&library)
            .stdout(log),
    )?;
    quiet.release()
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let budgeted = log.value("budgeted slice", "blocks")?;
    let changes = log.values_of_every("slice", &["ms", "blocks"])?;
    let mut sizes: Vec<f64> = Vec::new();
    for change in &changes {
        if let [_, blocks] = change.as_slice()
            && !sizes.contains(blocks)
        {
            sizes.push(*blocks);
        }
    }
    let budget = budgets::share_within(root, BUDGET_ROW)?;
    println!(
        "Writing a remote change: one ApplyRemoteChange of changed blocks of the 8,200-block note with the sync \
         engine's receipt, on the storage thread, waiting for its reply, in milliseconds; the slice size is {budgeted}\n"
    );
    println!(
        "| Blocks | Changes | First | Median | {} in {} within | Slowest |",
        budget.count, budget.out_of
    );
    println!("|---|---|---|---|---|---|");
    let mut budgeted_at_rank = None;
    for size in sizes {
        let times: Vec<f64> = changes
            .iter()
            .filter_map(|change| match change.as_slice() {
                [ms, blocks] if blocks.total_cmp(&size).is_eq() => Some(*ms),
                _ => None,
            })
            .collect();
        let first = times.first().copied().unwrap_or(0.0);
        let writes = Sorted::new(times);
        let at_rank = writes.at_rank(budget.fraction());
        if size.total_cmp(&budgeted).is_eq() {
            budgeted_at_rank = Some(at_rank);
        }
        println!(
            "| {size} | {} | {first:.2} | {:.2} | {at_rank:.2} | {:.2} |",
            writes.count(),
            writes.median(),
            writes.largest()
        );
    }
    println!();
    let at_rank = budgeted_at_rank
        .ok_or_else(|| format!("the log holds no change of {budgeted} blocks, the slice size"))?;
    measuring::report_against_budget(
        root,
        BUDGET_ROW,
        &measuring::Reported {
            measured: format!(
                "{} in {} within {at_rank:.2} ms",
                budget.count, budget.out_of
            ),
            within: at_rank <= budget.milliseconds,
            budget: format!("{} ms", budget.milliseconds),
        },
    )
}
