use std::path::Path;

use super::posts::ScenariosPost;
use super::taking::{RUN, SWITCHES};
use super::{RUNS_EACH_WAY, RunsTaken, Scenario, Way, log_path};
use crate::speed::logs::Log;
use crate::speed::scenario_frames::ScenarioFrames;
use crate::speed::statistics::Sorted;

const SHARE_OF_FRAMES: f64 = 0.95;
const REFRESH_MILLISECONDS: f64 = 1000.0 / 60.0;
const BYTES_IN_A_MEGABYTE: f64 = 1_000_000.0;
const HEAD: &str = "\
| Scenario | Switches of the runs with layers off | Drawing with layers on, 95 in 100, ms | With them off | Spread | With layers on it is | Whole refreshes long frames took, on and off | Most kept, on and off, MB |
|---|---|---|---|---|---|---|---|
";

/// The table of the runs taken, one row for each scenario.
pub fn of_scenarios(runs_taken: &RunsTaken, scenarios: &[&Scenario]) -> Result<String, String> {
    let rows = scenarios
        .iter()
        .map(|scenario| row(runs_taken, scenario))
        .collect::<Result<String, String>>()?;
    Ok(HEAD.to_owned() + &rows)
}

fn row(runs_taken: &RunsTaken, scenario: &Scenario) -> Result<String, String> {
    let on = RunsOfOneWay::read(runs_taken, scenario, Way::On)?;
    let off = RunsOfOneWay::read(runs_taken, scenario, Way::Off)?;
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
    fn read(runs_taken: &RunsTaken, scenario: &Scenario, way: Way) -> Result<Self, String> {
        match runs_taken {
            RunsTaken::Logs(folder) => Self::in_logs(folder, scenario, way),
            RunsTaken::Posts(folder) => Self::in_posts(folder, scenario, way),
        }
    }

    fn in_posts(posts_folder: &Path, scenario: &Scenario, way: Way) -> Result<Self, String> {
        let posts = RUNS_EACH_WAY
            .iter()
            .map(|number| ScenariosPost::read(posts_folder, way, *number))
            .collect::<Result<Vec<ScenariosPost>, String>>()?;
        Ok(Self {
            switches: posts
                .first()
                .map(ScenariosPost::switches)
                .unwrap_or_default(),
            runs: posts
                .iter()
                .map(|post| post.result_of(scenario))
                .collect::<Result<Vec<RunResult>, String>>()?,
        })
    }

    fn in_logs(logs_folder: &Path, scenario: &Scenario, way: Way) -> Result<Self, String> {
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

/// What one run of a scenario shows.
pub struct RunResult {
    drawing: f64,
    whole_refreshes_taken: f64,
    most_bytes_kept: Option<f64>,
}

impl RunResult {
    fn of(log: &Log) -> Result<Self, String> {
        let frames = ScenarioFrames::read(log)?;
        Ok(Self::of_frames(
            (frames.measured.iter()).map(|frame| (frame.app, frame.whole_drawing())),
            frames.most_bytes_kept,
        ))
    }

    /// The result of frames given as the app's part and the drawing of each, in milliseconds.
    pub fn of_frames(
        frames: impl Iterator<Item = (f64, f64)>,
        most_bytes_kept: Option<f64>,
    ) -> Self {
        let frames: Vec<(f64, f64)> = frames.collect();
        Self {
            drawing: Sorted::new(frames.iter().map(|(_, drawing)| *drawing).collect())
                .at_rank(SHARE_OF_FRAMES),
            whole_refreshes_taken: frames
                .iter()
                .map(|(app, drawing)| ((app + drawing) / REFRESH_MILLISECONDS).floor())
                .sum(),
            most_bytes_kept,
        }
    }
}
