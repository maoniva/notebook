use std::path::Path;
use std::thread;
use std::time::Duration;

use super::Measurement;
use super::budgets;
use super::logs::{Log, PresentedFrame};
use super::measuring::{self, RunningProgram, VirtualScreen};
use super::statistics::{Sorted, whole_count};

pub const MEASUREMENT: Measurement = Measurement {
    name: "scrolling",
    summary: "turns the wheel fast from the end of the large generated library to its start, with the info \
              sidebar open",
    take,
    report,
    in_each_note_order: true,
};

const LOG_FILE: &str = "scrolling.log";
const BUDGET_ROW: &str = "Scrolling fast through 200 notes";
const DRIFT_BUDGET_ROW: &str = "Drift while scrolling";
const FRAME_DRIFT: &str = "frame drift";
const PAPER_BUDGET_ROW: &str = "Paper in place of blocks while scrolling fast";
const APP_PART_BUDGET_ROW: &str = "The app's part of a frame while scrolling fast";
const FRAME_PAPER: &str = "frame paper in place of blocks";
const WHEEL_STARTED: &str = "wheel started";
const WHEEL_STOPPED: &str = "wheel stopped";
const CLICKS_PER_TURN: u32 = 100;
const MILLISECONDS_BETWEEN_CLICKS: u32 = 4;
const MOST_TURNS: u32 = 1000;
const WAIT_FOR_A_LATE_FRAME: Duration = Duration::from_millis(250);
const BUSY_APP_MILLISECONDS: f64 = 1.0;
const WAIT_AFTER_THE_FIRST_FRAME: Duration = Duration::from_secs(1);
const OPEN_INFO_SIDEBAR: &str = "ctrl+2";

fn take(root: &Path, folder: &Path, note_order: Option<&str>) -> Result<(), String> {
    let library = folder.join("library.sqlite");
    measuring::copy_large_library(root, &library, note_order)?;
    let mut screen = VirtualScreen::start(root, folder)?;
    let quiet = measuring::QuietLease::acquire()?;
    let program = screen.launch(root, &library, &folder.join(LOG_FILE))?;
    program.wait_for_first_frame()?;
    thread::sleep(WAIT_AFTER_THE_FIRST_FRAME);
    screen.point_at_the_window()?;
    screen.send_input(&format!("keys {OPEN_INFO_SIDEBAR}"))?;
    thread::sleep(WAIT_AFTER_THE_FIRST_FRAME);
    program.write_to_log(&format!(
        "{WHEEL_STARTED}: unix_ms={:.3}",
        measuring::unix_milliseconds()
    ))?;
    let (clicks, reached_start) = turn_wheel_to_the_start(&mut screen, &program)?;
    program.write_to_log(&format!(
        "{WHEEL_STOPPED}: unix_ms={:.3} clicks={clicks} reached_start={}",
        measuring::unix_milliseconds(),
        u8::from(reached_start)
    ))?;
    program.stop();
    quiet.release()
}

fn turn_wheel_to_the_start(
    screen: &mut VirtualScreen,
    program: &RunningProgram,
) -> Result<(u32, bool), String> {
    for turn in 0..MOST_TURNS {
        let frames_before = program.presented_frames();
        screen.send_input(&format!(
            "wheel up {CLICKS_PER_TURN} {MILLISECONDS_BETWEEN_CLICKS}"
        ))?;
        if program.presented_frames() == frames_before {
            thread::sleep(WAIT_FOR_A_LATE_FRAME);
        }
        if program.presented_frames() == frames_before {
            return Ok(((turn + 1) * CLICKS_PER_TURN, true));
        }
    }
    Ok((MOST_TURNS * CLICKS_PER_TURN, false))
}

fn report(root: &Path, folder: &Path) -> Result<bool, String> {
    let log = Log::read(&folder.join(LOG_FILE))?;
    let wheel_started = log.value(WHEEL_STARTED, "unix_ms")?;
    let clicks = log.value(WHEEL_STOPPED, "clicks")?;
    if log.value(WHEEL_STOPPED, "reached_start")? < 1.0 {
        return Err(format!(
            "{clicks} clicks of the wheel did not reach the start of the notebook"
        ));
    }
    let frames: Vec<PresentedFrame> = log
        .presented_frames()?
        .into_iter()
        .filter(|frame| frame.started_at() >= wheel_started)
        .collect();
    check_the_wheel_reached_the_window(clicks, &frames)?;
    let budget = budgets::slow_frame_share(root, BUDGET_ROW)?;
    println!(
        "Scrolling: {clicks} clicks of the wheel, {MILLISECONDS_BETWEEN_CLICKS} ms apart, from the end of the \
         notebook to its start\n"
    );
    print_frame_times(&frames);
    let is_slow = |frame: &PresentedFrame| frame.whole_frame() > budget.milliseconds;
    let slow_frames = frames.iter().filter(|frame| is_slow(frame)).count();
    let busy_app_frames: Vec<&PresentedFrame> = frames
        .iter()
        .filter(|frame| frame.app > BUSY_APP_MILLISECONDS)
        .collect();
    println!(
        "\nFrames: {}, of which {slow_frames} took over {} ms\n\
         Frames in which the app's part took over {BUSY_APP_MILLISECONDS} ms: {}, with a median of {:.1} ms, \
         and {} of them took over {} ms\n",
        frames.len(),
        budget.milliseconds,
        busy_app_frames.len(),
        Sorted::new(busy_app_frames.iter().map(|frame| frame.app).collect()).median(),
        busy_app_frames
            .iter()
            .filter(|frame| is_slow(frame))
            .count(),
        budget.milliseconds
    );
    let share = whole_count(slow_frames) / whole_count(frames.len()).max(1.0);
    let within_slow_frames = measuring::report_against_budget(
        root,
        BUDGET_ROW,
        &measuring::Reported {
            measured: format!(
                "{:.2} frames in {} over {} ms",
                share * budget.out_of,
                budget.out_of,
                budget.milliseconds
            ),
            within: share <= budget.fraction(),
            budget: format!("{} in {}", budget.count, budget.out_of),
        },
    )?;
    let within_drift = report_drift(root, &log, &folder.join(LOG_FILE))?;
    let within_paper = report_paper(root, &log, &folder.join(LOG_FILE))?;
    let within_app_part = report_longest_app_part(root, &frames)?;
    Ok(within_slow_frames && within_drift && within_paper && within_app_part)
}

fn report_paper(root: &Path, log: &Log, log_path: &Path) -> Result<bool, String> {
    let papers: Vec<f64> = log
        .values_of_every(FRAME_PAPER, &["pixels"])?
        .into_iter()
        .flatten()
        .collect();
    if papers.is_empty() {
        return Err(format!(
            "{} has no line \"{FRAME_PAPER}\"",
            log_path.display()
        ));
    }
    let budget = budgets::frames(root, PAPER_BUDGET_ROW)?;
    let with_paper = papers.iter().filter(|pixels| **pixels > 0.0).count();
    let most = Sorted::new(papers.clone()).largest();
    measuring::report_against_budget(
        root,
        PAPER_BUDGET_ROW,
        &measuring::Reported {
            measured: format!(
                "{with_paper} of {} frames, {most:.0} pixels at most",
                papers.len()
            ),
            within: u64::try_from(with_paper).unwrap_or(u64::MAX) <= budget,
            budget: format!("{budget} frames"),
        },
    )
}

fn report_longest_app_part(root: &Path, frames: &[PresentedFrame]) -> Result<bool, String> {
    let budget = budgets::milliseconds(root, APP_PART_BUDGET_ROW)?;
    let longest = Sorted::new(frames.iter().map(|frame| frame.app).collect()).largest();
    measuring::report_against_budget(
        root,
        APP_PART_BUDGET_ROW,
        &measuring::Reported {
            measured: format!("{longest:.1} ms at the longest"),
            within: longest <= budget,
            budget: format!("{budget} ms"),
        },
    )
}

fn report_drift(root: &Path, log: &Log, log_path: &Path) -> Result<bool, String> {
    let drifts: Vec<f64> = log
        .values_of_every(FRAME_DRIFT, &["pixels"])?
        .into_iter()
        .flatten()
        .collect();
    if drifts.is_empty() {
        return Err(format!(
            "{} has no line \"{FRAME_DRIFT}\"",
            log_path.display()
        ));
    }
    let budget = budgets::pixels(root, DRIFT_BUDGET_ROW)?;
    let drifted = drifts.iter().filter(|pixels| **pixels > 0.0).count();
    let most = Sorted::new(drifts.clone()).largest();
    measuring::report_against_budget(
        root,
        DRIFT_BUDGET_ROW,
        &measuring::Reported {
            measured: format!(
                "{most:.0} pixels at most, in {drifted} of {} frames",
                drifts.len()
            ),
            within: most <= f64::from(u32::try_from(budget).unwrap_or(u32::MAX)),
            budget: format!("{budget} pixels"),
        },
    )
}

type FramePart = (&'static str, fn(&PresentedFrame) -> f64);

fn print_frame_times(frames: &[PresentedFrame]) {
    println!("| Milliseconds | Median | 99 in 100 within | Slowest |");
    println!("|---|---|---|---|");
    let parts: [FramePart; 3] = [
        ("Frame", PresentedFrame::whole_frame),
        ("The app, with any wait for storage", |frame| frame.app),
        ("Drawing on the graphics card and presenting", |frame| {
            frame.drawing
        }),
    ];
    for (part, time_of) in parts {
        let times = Sorted::new(frames.iter().map(time_of).collect());
        println!(
            "| {part} | {:.1} | {:.1} | {:.1} |",
            times.median(),
            times.at_rank(0.99),
            times.largest()
        );
    }
}

fn check_the_wheel_reached_the_window(
    clicks: f64,
    frames: &[PresentedFrame],
) -> Result<(), String> {
    if frames.len() < usize::try_from(CLICKS_PER_TURN).unwrap_or(usize::MAX) {
        return Err(format!(
            "{clicks} clicks of the wheel presented {} frames: the wheel did not reach the window",
            frames.len()
        ));
    }
    Ok(())
}
