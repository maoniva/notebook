use std::path::Path;

use super::taking::{RUN, SCENARIO_STARTED, SCENARIO_STOPPED, SWITCHES};
use super::{RUNS_EACH_WAY, Scenario, Way, log_path};
use crate::speed::logs::{FRAME_FINISHED, FRAMES_LOST, Log, PresentedFrame, WallClockStretch};
use crate::speed::statistics::Sorted;

const SHARE_OF_FRAMES: f64 = 0.95;
const REFRESH_MILLISECONDS: f64 = 1000.0 / 60.0;
const FEWEST_FRAMES: usize = 100;
const BYTES_IN_A_MEGABYTE: f64 = 1_000_000.0;
const HEAD: &str = "\
| Scenario | Switches of the runs with layers off | Drawing with layers on, 95 in 100, ms | With them off | Spread | With layers on it is | Whole refreshes long frames took, on and off | Most kept, on and off, MB |
|---|---|---|---|---|---|---|---|
";

/// The table of the runs in `logs_folder`, one row for each scenario.
pub fn of_scenarios(logs_folder: &Path, scenarios: &[&Scenario]) -> Result<String, String> {
    let rows = scenarios
        .iter()
        .map(|scenario| row(logs_folder, scenario))
        .collect::<Result<String, String>>()?;
    Ok(HEAD.to_owned() + &rows)
}

fn row(logs_folder: &Path, scenario: &Scenario) -> Result<String, String> {
    let on = RunsOfOneWay::read(logs_folder, scenario, Way::On)?;
    let off = RunsOfOneWay::read(logs_folder, scenario, Way::Off)?;
    let spread = on.range().max(off.range());
    Ok(format!(
        "| {} | `{}` | {} | {} | {spread:.2} | {} | {} and {} | {} and {} |\n",
        scenario.shown_as,
        off.switches,
        on.drawing_words(),
        off.drawing_words(),
        comparison(on.middle_drawing(), off.middle_drawing(), spread),
        on.whole_refreshes_words(),
        off.whole_refreshes_words(),
        on.most_kept_words(),
        off.most_kept_words(),
    ))
}

fn comparison(on: f64, off: f64, spread: f64) -> String {
    let saved = off - on;
    if saved.abs() <= spread {
        "within the spread".to_owned()
    } else if saved > 0.0 {
        format!("faster by {saved:.2}")
    } else {
        format!("slower by {:.2}", -saved)
    }
}

struct RunsOfOneWay {
    switches: String,
    runs: Vec<RunResult>,
}

impl RunsOfOneWay {
    fn read(logs_folder: &Path, scenario: &Scenario, way: Way) -> Result<Self, String> {
        let logs = RUNS_EACH_WAY
            .iter()
            .map(|number| Log::read(&log_path(logs_folder, scenario, way, *number)))
            .collect::<Result<Vec<Log>, String>>()?;
        Ok(Self {
            switches: logs
                .iter()
                .flat_map(|log| log.quoted_after(RUN, RUN, SWITCHES))
                .next()
                .unwrap_or_default(),
            runs: logs
                .iter()
                .map(RunResult::of)
                .collect::<Result<Vec<RunResult>, String>>()?,
        })
    }

    fn drawings(&self) -> Sorted {
        Sorted::new(self.runs.iter().map(|run| run.drawing).collect())
    }

    fn middle_drawing(&self) -> f64 {
        self.drawings().median()
    }

    fn range(&self) -> f64 {
        let drawings = self.drawings();
        drawings.largest() - drawings.smallest()
    }

    fn drawing_words(&self) -> String {
        format!(
            "{:.2} ({})",
            self.middle_drawing(),
            self.of_each_run(|run| format!("{:.2}", run.drawing))
        )
    }

    fn whole_refreshes_words(&self) -> String {
        self.of_each_run(|run| format!("{:.0}", run.whole_refreshes_taken))
    }

    fn most_kept_words(&self) -> String {
        self.runs
            .iter()
            .filter_map(|run| run.most_bytes_kept)
            .max_by(f64::total_cmp)
            .map_or_else(
                || "none".to_owned(),
                |bytes| format!("{:.1}", bytes / BYTES_IN_A_MEGABYTE),
            )
    }

    fn of_each_run(&self, words: fn(&RunResult) -> String) -> String {
        self.runs.iter().map(words).collect::<Vec<_>>().join(", ")
    }
}

struct RunResult {
    drawing: f64,
    whole_refreshes_taken: f64,
    most_bytes_kept: Option<f64>,
}

impl RunResult {
    fn of(log: &Log) -> Result<Self, String> {
        let stretch = WallClockStretch::between(log, SCENARIO_STARTED, SCENARIO_STOPPED)?;
        let presented = log.presented_frames()?;
        let frames: Vec<PresentedFrame> = presented
            .iter()
            .copied()
            .filter(|frame| stretch.holds(frame.started_at()))
            .collect();
        let refused = |why: &str| Err(format!("{} has {why}", log.path().display()));
        if frames.iter().any(|frame| frame.on_software_driver) {
            return refused("frames the software driver drew in place of the graphics card");
        }
        let some_never_finished = log.has(FRAME_FINISHED)
            && frames
                .iter()
                .any(|frame| frame.drawing_to_finished.is_none());
        if log.has(FRAMES_LOST) || some_never_finished {
            return refused("frames the graphics card never reported finishing");
        }
        if frames.len() < FEWEST_FRAMES {
            return refused(&format!(
                "{} frames in its scenario, fewer than {FEWEST_FRAMES}: the input did not reach the window",
                frames.len()
            ));
        }
        Ok(Self {
            drawing: Sorted::new(frames.iter().map(PresentedFrame::whole_drawing).collect())
                .at_rank(SHARE_OF_FRAMES),
            whole_refreshes_taken: frames
                .iter()
                .map(|frame| ((frame.app + frame.whole_drawing()) / REFRESH_MILLISECONDS).floor())
                .sum(),
            most_bytes_kept: presented
                .iter()
                .filter(|frame| !stretch.stopped_before(frame.presented_at))
                .filter_map(|frame| frame.bytes_kept)
                .max_by(f64::total_cmp),
        })
    }
}
