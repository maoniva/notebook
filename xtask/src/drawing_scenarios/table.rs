use std::path::Path;

use super::{RUNS, Scenario, log_path};
use crate::speed::logs::Log;
use crate::speed::scenario_frames::ScenarioFrames;
use crate::speed::statistics::Sorted;

const SHARE_OF_FRAMES: f64 = 0.95;
const REFRESH_MILLISECONDS: f64 = 1000.0 / 60.0;
const HEAD: &str = "\
| Scenario | Drawing, 95 in 100, ms | Spread | Whole refreshes long frames took |
|---|---|---|---|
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
    let runs = RUNS
        .iter()
        .map(|number| RunResult::of(&Log::read(&log_path(logs_folder, scenario, *number))?))
        .collect::<Result<Vec<RunResult>, String>>()?;
    let drawings = Sorted::new(runs.iter().map(|run| run.drawing).collect());
    let of_each_run =
        |words: fn(&RunResult) -> String| runs.iter().map(words).collect::<Vec<_>>().join(", ");
    Ok(format!(
        "| {} | {:.2} ({}) | {:.2} | {} |\n",
        scenario.shown_as,
        drawings.median(),
        of_each_run(|run| format!("{:.2}", run.drawing)),
        drawings.largest() - drawings.smallest(),
        of_each_run(|run| format!("{:.0}", run.whole_refreshes_taken)),
    ))
}

struct RunResult {
    drawing: f64,
    whole_refreshes_taken: f64,
}

impl RunResult {
    fn of(log: &Log) -> Result<Self, String> {
        let frames = ScenarioFrames::read(log)?;
        Ok(Self {
            drawing: frames.drawings().at_rank(SHARE_OF_FRAMES),
            whole_refreshes_taken: frames
                .measured
                .iter()
                .map(|frame| ((frame.app + frame.whole_drawing()) / REFRESH_MILLISECONDS).floor())
                .sum(),
        })
    }
}
