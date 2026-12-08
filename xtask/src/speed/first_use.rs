use std::path::Path;
use std::thread;
use std::time::Duration;

use super::Measurement;
use super::logs::{LAUNCH_STARTED, Log, PresentedFrame, WALL_CLOCK, logs_starting};
use super::measuring::{self, RunningProgram, VirtualScreen};
use super::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};
use super::statistics::Sorted;
use crate::speed_budgets::{
    BudgetLimit as _, COLD_OPEN_AFTER_INSTALL_MILLISECONDS,
    FIRST_USE_LATER_LAUNCH_SLOWEST_FRAME_MILLISECONDS, FIRST_USE_SLOWEST_FRAME_MILLISECONDS,
};

pub const MEASUREMENT: Measurement = Measurement {
    name: "first-use",
    summary: "launches the program as after an install and again later, each time opening, scrolling, typing and \
              opening each sidebar, in the arrangement for a first use the program keeps",
    take: take_kept,
    report: report_kept,
    in_each_note_order: false,
};

pub const ARRANGEMENTS_MEASUREMENT: Measurement = Measurement {
    name: "first-use-arrangements",
    summary: "takes first-use in each arrangement for a first use: nothing, the warm-up, the kept pipelines and \
              both",
    take: take_every_arrangement,
    report: report_every_arrangement,
    in_each_note_order: false,
};

const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";
const KEPT: &str = "kept";
const ARRANGEMENTS: [&str; 4] = ["nothing", "warm-up", "kept-pipelines", "both"];
const LAUNCHES: usize = 5;
const AFTER_AN_INSTALL: &str = "after-install";
const LATER_LAUNCH: &str = "later-launch";
const OPEN_NOTES_SIDEBAR: &str = "ctrl+1";
const OPEN_INFO_SIDEBAR: &str = "ctrl+2";
const TYPED: &str = "the quick brown fox";
const MILLISECONDS_BETWEEN_KEYS: u32 = 60;
const WHEEL_TURNS: u32 = 3;
const CLICKS_PER_TURN: u32 = 40;
const MILLISECONDS_BETWEEN_CLICKS: u32 = 4;
const WAIT_AFTER_THE_FIRST_FRAME: Duration = Duration::from_secs(1);
const WAIT_AFTER_A_STEP: Duration = Duration::from_millis(500);
const STEP_STARTED: &str = "first use step started";
const WARM_UP_ENDED: &str = "warm-up ended";
const PROGRAM_COMPILED: &str = "program compiled";
const PROGRAMS_NAMED: &str = "compiled programs named";
const USE_ENDED: &str = "first use ended";
const STEPS: [&str; 4] = [
    "turning the wheel",
    "typing",
    "opening and closing the notes sidebar",
    "opening and closing the info sidebar",
];

fn take_kept(root: &Path, folder: &Path, _note_order: Option<&str>) -> Result<(), String> {
    take(root, folder, &[KEPT])
}

fn take_every_arrangement(
    root: &Path,
    folder: &Path,
    _note_order: Option<&str>,
) -> Result<(), String> {
    take(root, folder, &ARRANGEMENTS)
}

fn take(root: &Path, folder: &Path, arrangements: &[&str]) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    let mut screen = VirtualScreen::start(root, folder)?;
    let quiet = measuring::QuietLease::acquire()?;
    for arrangement in arrangements {
        screen.set_program_environment(if *arrangement == KEPT {
            Vec::new()
        } else {
            vec![(FIRST_USE_VARIABLE.to_owned(), (*arrangement).to_owned())]
        });
        for number in 1..=LAUNCHES {
            for kind in [AFTER_AN_INSTALL, LATER_LAUNCH] {
                measuring::copy_large_library(root, &library, None)?;
                measuring::save_viewport_anchor(root, &library, LONG_NOTE, BLOCK_IN_LONG_NOTE)?;
                measuring::wait_before_launch();
                if kind == AFTER_AN_INSTALL {
                    screen.empty_caches()?;
                }
                let log = folder.join(format!("{arrangement}-{kind}-{number:02}.log"));
                use_for_the_first_time(root, &mut screen, &library, &log)?;
            }
        }
    }
    quiet.release()
}

fn use_for_the_first_time(
    root: &Path,
    screen: &mut VirtualScreen,
    library: &Path,
    log: &Path,
) -> Result<(), String> {
    let program = screen.launch(root, library, log)?;
    program.wait_for_first_frame()?;
    thread::sleep(WAIT_AFTER_THE_FIRST_FRAME);
    let used = use_each_part(screen, &program);
    screen.end_input();
    program.stop();
    used
}

fn use_each_part(screen: &mut VirtualScreen, program: &RunningProgram) -> Result<(), String> {
    screen.point_at_the_window()?;
    let [wheel, typing, notes_sidebar, info_sidebar] = STEPS;
    start_step(program, wheel)?;
    for _ in 0..WHEEL_TURNS {
        screen.send_input(&format!(
            "wheel down {CLICKS_PER_TURN} {MILLISECONDS_BETWEEN_CLICKS}"
        ))?;
    }
    thread::sleep(WAIT_AFTER_A_STEP);
    start_step(program, typing)?;
    screen.send_input(&format!("type {MILLISECONDS_BETWEEN_KEYS} {TYPED}"))?;
    thread::sleep(WAIT_AFTER_A_STEP);
    for (step, keys) in [
        (notes_sidebar, OPEN_NOTES_SIDEBAR),
        (info_sidebar, OPEN_INFO_SIDEBAR),
    ] {
        start_step(program, step)?;
        for _ in 0..2 {
            screen.send_input(&format!("keys {keys}"))?;
            thread::sleep(WAIT_AFTER_A_STEP);
        }
    }
    program.write_to_log(&format!(
        "{USE_ENDED}: {WALL_CLOCK}={:.3}",
        measuring::unix_milliseconds()
    ))
}

fn start_step(program: &RunningProgram, step: &str) -> Result<(), String> {
    program.write_to_log(&format!(
        "{STEP_STARTED}: {WALL_CLOCK}={:.3} step=\"{step}\"",
        measuring::unix_milliseconds()
    ))
}

struct Launch {
    cold_open: f64,
    slowest_frame: f64,
    compiled_after_the_warm_up: CompiledAfterTheWarmUp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CompiledAfterTheWarmUp {
    NoWarmUp,
    NotSeen,
    Named(Vec<String>),
}

impl CompiledAfterTheWarmUp {
    fn of(log: &Log) -> Self {
        if !log.has(WARM_UP_ENDED) {
            Self::NoWarmUp
        } else if !log.has(PROGRAMS_NAMED) {
            Self::NotSeen
        } else {
            Self::Named(log.quoted_after(WARM_UP_ENDED, PROGRAM_COMPILED, "name"))
        }
    }

    fn joined(launches: impl Iterator<Item = Self>) -> Self {
        launches.fold(Self::NoWarmUp, |joined, launch| match (joined, launch) {
            (Self::NotSeen, _) | (_, Self::NotSeen) => Self::NotSeen,
            (Self::Named(mut names), Self::Named(more)) => {
                names.extend(more);
                names.sort();
                names.dedup();
                Self::Named(names)
            }
            (Self::Named(names), Self::NoWarmUp) | (Self::NoWarmUp, Self::Named(names)) => {
                Self::Named(names)
            }
            (Self::NoWarmUp, Self::NoWarmUp) => Self::NoWarmUp,
        })
    }

    fn words(&self) -> Option<String> {
        match self {
            Self::NoWarmUp => None,
            Self::NotSeen => Some("not seen".to_owned()),
            Self::Named(names) if names.is_empty() => Some("none".to_owned()),
            Self::Named(names) => Some(names.join("; ")),
        }
    }
}

fn read_launch(log: &Log) -> Result<Launch, String> {
    let launch_started = log.value(LAUNCH_STARTED, WALL_CLOCK)?;
    let frames = log.presented_frames()?;
    let first = frames
        .first()
        .ok_or_else(|| format!("{LAUNCH_STARTED} is followed by no frame presented"))?;
    let mut bounds: Vec<f64> = log
        .values_of_every(STEP_STARTED, &[WALL_CLOCK])?
        .into_iter()
        .flatten()
        .collect();
    if bounds.len() != STEPS.len() {
        return Err(format!(
            "{}: {} steps of a first use started, not {}",
            log.path().display(),
            bounds.len(),
            STEPS.len()
        ));
    }
    bounds.push(log.value(USE_ENDED, WALL_CLOCK)?);
    for (step, window) in STEPS.iter().zip(bounds.windows(2)) {
        let drew = frames
            .iter()
            .any(|frame| frame.presented_at > window[0] && frame.presented_at <= window[1]);
        if !drew {
            return Err(format!("{}: {step} drew no frame", log.path().display()));
        }
    }
    let slowest_frame = frames
        .iter()
        .skip(1)
        .map(PresentedFrame::whole_frame)
        .fold(0.0, f64::max);
    Ok(Launch {
        cold_open: first.presented_at - launch_started,
        slowest_frame,
        compiled_after_the_warm_up: CompiledAfterTheWarmUp::of(log),
    })
}

struct Cell {
    cold_open: Sorted,
    slowest_frame: Sorted,
    compiled_after_the_warm_up: CompiledAfterTheWarmUp,
}

fn read_cell(folder: &Path, arrangement: &str, kind: &str) -> Result<Cell, String> {
    let logs = logs_starting(folder, &format!("{arrangement}-{kind}-"))?;
    if logs.is_empty() {
        return Err(format!(
            "{} holds no {arrangement}-{kind}-*.log",
            folder.display()
        ));
    }
    let launches = logs
        .iter()
        .map(read_launch)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Cell {
        cold_open: Sorted::new(launches.iter().map(|launch| launch.cold_open).collect()),
        slowest_frame: Sorted::new(launches.iter().map(|launch| launch.slowest_frame).collect()),
        compiled_after_the_warm_up: CompiledAfterTheWarmUp::joined(
            launches
                .iter()
                .map(|launch| launch.compiled_after_the_warm_up.clone()),
        ),
    })
}

fn spread(values: &Sorted) -> String {
    format!(
        "{:.1} ({:.1} to {:.1})",
        values.median(),
        values.smallest(),
        values.largest()
    )
}

struct Row {
    arrangement: &'static str,
    after_an_install: Cell,
    later_launch: Cell,
}

fn read_row(folder: &Path, arrangement: &'static str) -> Result<Row, String> {
    Ok(Row {
        arrangement,
        after_an_install: read_cell(folder, arrangement, AFTER_AN_INSTALL)?,
        later_launch: read_cell(folder, arrangement, LATER_LAUNCH)?,
    })
}

fn print_rows(rows: &[Row]) -> Vec<measuring::Verdict> {
    print_header();
    for row in rows {
        println!(
            "| {} | {} | {} | {} | {} |",
            row.arrangement,
            spread(&row.after_an_install.cold_open),
            spread(&row.after_an_install.slowest_frame),
            spread(&row.later_launch.cold_open),
            spread(&row.later_launch.slowest_frame)
        );
    }
    println!();
    for row in rows {
        if let Some(compiled) = row.after_an_install.compiled_after_the_warm_up.words() {
            println!(
                "{}: compiled after the warm-up, after an install: {compiled}",
                row.arrangement
            );
        }
    }
    rows.iter().map(verdict_of).collect()
}

fn print_header() {
    println!(
        "First use: the median of the launches in milliseconds, with the fastest and the slowest\n\n\
         | Arrangement | Cold open after an install | Slowest frame after the first, after an install | Cold open, \
         later launch | Slowest frame after the first, later launch |\n\
         |---|---|---|---|---|"
    );
}

fn verdict_of(row: &Row) -> measuring::Verdict {
    let (arrangement, after_an_install) = (row.arrangement, &row.after_an_install);
    measuring::Verdict::all([
        measuring::report_shown_as(
            &COLD_OPEN_AFTER_INSTALL_MILLISECONDS,
            &format!("{arrangement}: the cold open after an install"),
            &format!("{:.1} ms", after_an_install.cold_open.median()),
            after_an_install.cold_open.median(),
        ),
        measuring::report_shown_as(
            &FIRST_USE_SLOWEST_FRAME_MILLISECONDS,
            &format!("{arrangement}: the slowest frame after the first, after an install"),
            &format!("{:.1} ms", after_an_install.slowest_frame.largest()),
            after_an_install.slowest_frame.largest(),
        ),
        measuring::report_shown_as(
            &FIRST_USE_LATER_LAUNCH_SLOWEST_FRAME_MILLISECONDS,
            &format!("{arrangement}: the slowest frame after the first, later launch"),
            &format!("{:.1} ms", row.later_launch.slowest_frame.largest()),
            row.later_launch.slowest_frame.largest(),
        ),
    ])
}

fn report_kept(folder: &Path) -> Result<measuring::Verdict, String> {
    let rows = [read_row(folder, KEPT)?];
    Ok(measuring::Verdict::all(print_rows(&rows)))
}

fn report_every_arrangement(folder: &Path) -> Result<measuring::Verdict, String> {
    let rows = ARRANGEMENTS
        .iter()
        .map(|arrangement| read_row(folder, arrangement))
        .collect::<Result<Vec<_>, _>>()?;
    let verdicts = print_rows(&rows);
    let simplest = rows
        .iter()
        .zip(&verdicts)
        .find(|(row, _)| holds_every_budget(row));
    match simplest {
        Some((row, _)) => println!(
            "\nThe simplest arrangement that holds every budget: {}",
            row.arrangement
        ),
        None => println!("\nNo arrangement holds every budget"),
    }
    Ok(measuring::Verdict::any(verdicts))
}

fn holds_every_budget(row: &Row) -> bool {
    let after_an_install = &row.after_an_install;
    COLD_OPEN_AFTER_INSTALL_MILLISECONDS
        .limit
        .holds(after_an_install.cold_open.median())
        && FIRST_USE_SLOWEST_FRAME_MILLISECONDS
            .limit
            .holds(after_an_install.slowest_frame.largest())
        && FIRST_USE_LATER_LAUNCH_SLOWEST_FRAME_MILLISECONDS
            .limit
            .holds(row.later_launch.slowest_frame.largest())
}
