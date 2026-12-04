use std::path::Path;

use super::Measurement;
use super::budgets;
use super::logs::{LAUNCH_STARTED, Log, logs_starting};
use super::measuring::{self, VirtualScreen};
use super::statistics::Sorted;

pub const MEASUREMENT: Measurement = Measurement {
    name: "cold-open",
    summary: "launches the program on the large generated library, from process start to the first frame",
    take,
    report,
    in_each_note_order: true,
};

const LATER_LAUNCHES: usize = 10;
const FIRST_LAUNCHES: usize = 10;
const LAUNCHES_AFTER_A_REBOOT: usize = 5;
const LAUNCHES_AFTER_AN_INSTALL: usize = 5;

struct LaunchKind {
    log_prefix: &'static str,
    column: &'static str,
    budget_row: &'static str,
}

const KINDS: [LaunchKind; 4] = [
    LaunchKind {
        log_prefix: "after-install",
        column: "After an install",
        budget_row: "Cold open on Linux, the first launch after an install",
    },
    LaunchKind {
        log_prefix: "first-launch",
        column: "First launch",
        budget_row: "Cold open on Linux, the first launch on a library file",
    },
    LaunchKind {
        log_prefix: "later-launch",
        column: "Later launch",
        budget_row: "Cold open on Linux, a later launch",
    },
    LaunchKind {
        log_prefix: "after-reboot",
        column: "After a reboot",
        budget_row: "Cold open on Linux after a reboot, with the page cache dropped",
    },
];

const STEPS: [&str; 7] = [
    "Start to main",
    "Opening the library file and making the app",
    "Event loop",
    "Window",
    "Until the first frame starts",
    "First frame: the app, with the launch read",
    "First frame: drawing on the graphics card and presenting",
];

struct Launch {
    steps: [f64; 7],
    total: f64,
}

fn read_launch(log: &Log) -> Result<Launch, String> {
    let launch_started = log.value(LAUNCH_STARTED, "unix_ms")?;
    let program_started = log.value("program started", "unix_ms")?;
    let app_made = log.value("app made", "unix_ms")?;
    let event_loop_made = log.value("event loop made", "unix_ms")?;
    let window_opened = log.value("window opened", "unix_ms")?;
    let first_frame = log
        .presented_frames()?
        .first()
        .copied()
        .ok_or_else(|| format!("{LAUNCH_STARTED} is followed by no frame presented"))?;
    Ok(Launch {
        steps: [
            program_started - launch_started,
            app_made - program_started,
            event_loop_made - app_made,
            window_opened - event_loop_made,
            first_frame.started_at() - window_opened,
            first_frame.app,
            first_frame.drawing,
        ],
        total: first_frame.presented_at - launch_started,
    })
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let launches = KINDS
        .iter()
        .map(|kind| read_launches(folder, kind))
        .collect::<Result<Vec<_>, _>>()?;
    println!("Cold open: the median of each step, in milliseconds\n");
    let columns: Vec<&str> = KINDS.iter().map(|kind| kind.column).collect();
    println!("| Step | {} |", columns.join(" | "));
    println!("|---|{}", "---|".repeat(KINDS.len()));
    for (index, step) in STEPS.iter().enumerate() {
        let medians: Vec<String> = launches
            .iter()
            .map(|kind| {
                let times = kind.iter().map(|launch| launch.steps[index]).collect();
                format!("{:.1}", Sorted::new(times).median())
            })
            .collect();
        println!("| {step} | {} |", medians.join(" | "));
    }
    let totals: Vec<Sorted> = launches
        .iter()
        .map(|kind| Sorted::new(kind.iter().map(|launch| launch.total).collect()))
        .collect();
    print_totals(&totals);
    let mut within_budgets = true;
    for (kind, total) in KINDS.iter().zip(&totals) {
        let budget = budgets::milliseconds(root, kind.budget_row)?;
        within_budgets &= measuring::report_against_budget(
            root,
            kind.budget_row,
            &measuring::Reported {
                measured: format!("{:.1} ms", total.median()),
                within: total.median() <= budget,
                budget: format!("{budget} ms"),
            },
        )?;
    }
    Ok(within_budgets)
}

fn read_launches(folder: &Path, kind: &LaunchKind) -> Result<Vec<Launch>, String> {
    let logs = logs_starting(folder, kind.log_prefix)?;
    if logs.is_empty() {
        return Err(format!(
            "{} holds no {}-*.log",
            folder.display(),
            kind.log_prefix
        ));
    }
    logs.iter().map(read_launch).collect()
}

fn print_totals(totals: &[Sorted]) {
    let total_cells: Vec<String> = totals
        .iter()
        .map(|total| {
            format!(
                "**{:.1}** ({:.1} to {:.1})",
                total.median(),
                total.smallest(),
                total.largest()
            )
        })
        .collect();
    println!(
        "| **Total** (fastest to slowest) | {} |",
        total_cells.join(" | ")
    );
    let counts: Vec<String> = totals
        .iter()
        .map(|total| total.count().to_string())
        .collect();
    println!("| Launches | {} |\n", counts.join(" | "));
}

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let screen = VirtualScreen::start(root, folder)?;
    let first_library = folder.join("first-launch.sqlite");
    let later_library = folder.join("later-launch.sqlite");
    measuring::copy_large_library(root, &later_library, note_order)?;
    let quiet = measuring::QuietLease::acquire()?;
    screen.launch_until_first_frame(root, &later_library, &folder.join("warm-up.log"))?;
    for number in 1..=FIRST_LAUNCHES.max(LATER_LAUNCHES) {
        if number <= FIRST_LAUNCHES {
            measuring::copy_large_library(root, &first_library, note_order)?;
            measuring::wait_before_launch();
            screen.launch_until_first_frame(
                root,
                &first_library,
                &folder.join(format!("first-launch-{number:02}.log")),
            )?;
        }
        if number <= LATER_LAUNCHES {
            measuring::wait_before_launch();
            screen.launch_until_first_frame(
                root,
                &later_library,
                &folder.join(format!("later-launch-{number:02}.log")),
            )?;
        }
    }
    for number in 1..=LAUNCHES_AFTER_AN_INSTALL {
        measuring::wait_before_launch();
        screen.empty_caches()?;
        screen.launch_until_first_frame(
            root,
            &later_library,
            &folder.join(format!("after-install-{number:02}.log")),
        )?;
    }
    for number in 1..=LAUNCHES_AFTER_A_REBOOT {
        measuring::wait_before_launch();
        measuring::drop_page_cache()?;
        screen.launch_until_first_frame(
            root,
            &later_library,
            &folder.join(format!("after-reboot-{number:02}.log")),
        )?;
    }
    quiet.release()
}
