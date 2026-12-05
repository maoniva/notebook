use std::path::Path;
use std::thread;
use std::time::Duration;

use super::Measurement;
use super::logs::{LAUNCH_STARTED, Log, logs_starting};
use super::measuring::{self, RunningProgram, VirtualScreen};
use super::saving::{BLOCK_IN_LONG_NOTE, LONG_NOTE};
use super::statistics::Sorted;
use crate::speed_budgets::{
    COLD_OPEN_AFTER_INSTALL_MILLISECONDS, FIRST_USE_SLOWEST_FRAME_MILLISECONDS,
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
    summary: "takes first-use in each arrangement for a first use: nothing, the warm-up frame, the kept pipelines \
              and both",
    take: take_every_arrangement,
    report: report_every_arrangement,
    in_each_note_order: false,
};

const FIRST_USE_VARIABLE: &str = "NOTEBOOK_FIRST_USE";
const KEPT: &str = "kept";
const ARRANGEMENTS: [&str; 4] = ["nothing", "warm-up-frame", "kept-pipelines", "both"];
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
    for _ in 0..WHEEL_TURNS {
        screen.send_input(&format!(
            "wheel down {CLICKS_PER_TURN} {MILLISECONDS_BETWEEN_CLICKS}"
        ))?;
    }
    thread::sleep(WAIT_AFTER_A_STEP);
    screen.send_input(&format!("type {MILLISECONDS_BETWEEN_KEYS} {TYPED}"))?;
    thread::sleep(WAIT_AFTER_A_STEP);
    for sidebar in [OPEN_NOTES_SIDEBAR, OPEN_INFO_SIDEBAR] {
        screen.send_input(&format!("keys {sidebar}"))?;
        thread::sleep(WAIT_AFTER_A_STEP);
        screen.send_input(&format!("keys {sidebar}"))?;
        thread::sleep(WAIT_AFTER_A_STEP);
    }
    program.write_to_log(&format!(
        "used: unix_ms={:.3} frames={}",
        measuring::unix_milliseconds(),
        program.presented_frames()
    ))
}

/// One launch: from its start to the first frame, and the slowest frame after the first.
struct Launch {
    cold_open: f64,
    slowest_frame: f64,
    frames: usize,
}

fn read_launch(log: &Log) -> Result<Launch, String> {
    let launch_started = log.value(LAUNCH_STARTED, "unix_ms")?;
    let frames = log.presented_frames()?;
    let first = frames
        .first()
        .ok_or_else(|| format!("{LAUNCH_STARTED} is followed by no frame presented"))?;
    let slowest_frame = frames
        .iter()
        .skip(1)
        .map(super::logs::PresentedFrame::whole_frame)
        .fold(0.0, f64::max);
    Ok(Launch {
        cold_open: first.presented_at - launch_started,
        slowest_frame,
        frames: frames.len(),
    })
}

struct Cell {
    cold_open: Sorted,
    slowest_frame: Sorted,
    fewest_frames: usize,
}

fn read_cell(folder: &Path, arrangement: &str, kind: &str) -> Result<Option<Cell>, String> {
    let logs = logs_starting(folder, &format!("{arrangement}-{kind}"))?;
    if logs.is_empty() {
        return Ok(None);
    }
    let launches = logs
        .iter()
        .map(read_launch)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(Cell {
        cold_open: Sorted::new(launches.iter().map(|launch| launch.cold_open).collect()),
        slowest_frame: Sorted::new(launches.iter().map(|launch| launch.slowest_frame).collect()),
        fewest_frames: launches
            .iter()
            .map(|launch| launch.frames)
            .min()
            .unwrap_or(0),
    }))
}

fn spread(values: &Sorted) -> String {
    format!(
        "{:.1} ({:.1} to {:.1})",
        values.median(),
        values.smallest(),
        values.largest()
    )
}

/// Prints one arrangement's row, and returns its cell after an install.
fn print_row(folder: &Path, arrangement: &str) -> Result<Cell, String> {
    let mut cells = Vec::new();
    for kind in [AFTER_AN_INSTALL, LATER_LAUNCH] {
        cells.push(
            read_cell(folder, arrangement, kind)?.ok_or_else(|| {
                format!("{} holds no {arrangement}-{kind}-*.log", folder.display())
            })?,
        );
    }
    let words: Vec<String> = cells
        .iter()
        .flat_map(|cell| [spread(&cell.cold_open), spread(&cell.slowest_frame)])
        .collect();
    println!(
        "| {arrangement} | {} | {} |",
        words.join(" | "),
        cells
            .iter()
            .map(|cell| cell.fewest_frames)
            .min()
            .unwrap_or(0)
    );
    Ok(cells.swap_remove(0))
}

fn print_header() {
    println!(
        "First use: the median of {LAUNCHES} launches in milliseconds, with the fastest and the slowest\n\n\
         | Arrangement | Cold open after an install | Slowest frame after the first, after an install | Cold open, \
         later launch | Slowest frame after the first, later launch | Fewest frames in a launch |\n\
         |---|---|---|---|---|---|"
    );
}

fn verdict_of(arrangement: &str, after_an_install: &Cell) -> measuring::Verdict {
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
    ])
}

fn report_kept(folder: &Path) -> Result<measuring::Verdict, String> {
    print_header();
    let after_an_install = print_row(folder, KEPT)?;
    println!();
    Ok(verdict_of(KEPT, &after_an_install))
}

/// Passes when some arrangement holds both budgets, so that one can be kept.
fn report_every_arrangement(folder: &Path) -> Result<measuring::Verdict, String> {
    print_header();
    let cells = ARRANGEMENTS
        .iter()
        .map(|arrangement| print_row(folder, arrangement))
        .collect::<Result<Vec<_>, _>>()?;
    println!();
    let verdicts: Vec<measuring::Verdict> = ARRANGEMENTS
        .iter()
        .zip(&cells)
        .map(|(arrangement, cell)| verdict_of(arrangement, cell))
        .collect();
    Ok(measuring::Verdict::any(verdicts))
}
