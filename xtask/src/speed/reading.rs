use std::fs::File;
use std::path::Path;
use std::process::Command;

use super::Measurement;
use super::budgets;
use super::logs::Log;
use super::measuring;
use super::statistics::Sorted;

pub const MEASUREMENT: Measurement = Measurement {
    name: "reading",
    summary: "reads the large generated library on the storage thread, one screen of blocks at a time",
    take,
    report,
    in_each_note_order: false,
};

const BUDGET_ROW: &str = "Reading one screen of blocks from storage";
const LAUNCHES: [(&str, &str); 2] = [
    ("first-launch.log", "First launch"),
    ("later-launch.log", "Later launch"),
];

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    let quiet = measuring::QuietLease::acquire()?;
    for (log_name, _) in LAUNCHES {
        measuring::wait_before_launch();
        let log_path = folder.join(log_name);
        let log = File::create(&log_path)
            .map_err(|error| format!("cannot make {}: {error}", log_path.display()))?;
        measuring::run_to_end(
            Command::new(root.join(measuring::READING_PROGRAM))
                .arg(&library)
                .stdout(log),
        )?;
    }
    quiet.release()
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let mut screen_reads = Vec::new();
    println!("Reading: the large generated library on the storage thread, in milliseconds\n");
    println!(
        "| Launch | Open | Launch read | Screen reads | Median | 95 in 100 within | Slowest |"
    );
    println!("|---|---|---|---|---|---|---|");
    for (log_name, launch) in LAUNCHES {
        let log = Log::read(&folder.join(log_name))?;
        let reads = Sorted::new(
            log.values_of_every("screen read", &["ms"])?
                .into_iter()
                .flatten()
                .collect(),
        );
        println!(
            "| {launch} | {:.1} | {:.1} | {} | {:.2} | {:.2} | {:.2} |",
            log.value("open", "ms")?,
            log.value("launch read", "ms")?,
            reads.count(),
            reads.median(),
            reads.at_rank(0.95),
            reads.largest()
        );
        screen_reads.extend(
            log.values_of_every("screen read", &["ms"])?
                .into_iter()
                .flatten(),
        );
    }
    let budget = budgets::share_within(root, BUDGET_ROW)?;
    let reads = Sorted::new(screen_reads);
    let at_rank = reads.at_rank(budget.fraction());
    println!();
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
