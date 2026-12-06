use crate::script::steps::{InputStep, Step};

use super::ScriptRun;

const MOST_REPEATS: u32 = 100_000;

/// A run that takes the steps inside a repeat: a script's own run and a run on a page of controls.
pub trait RepeatedSteps {
    /// Takes one step inside a repeat, saying what differed if it is not met.
    fn take_repeated(&mut self, step: &Step) -> Result<(), String>;

    /// Whether the last refresh drew a frame, or `None` before the first.
    fn last_refresh_drew(&self) -> Option<bool>;
}

/// Takes `steps` round after round until a refresh among them draws no frame, failing after a most of rounds.
pub fn repeat_until_no_frame(run: &mut impl RepeatedSteps, steps: &[Step]) -> Result<(), String> {
    for round in 1..=MOST_REPEATS {
        for step in steps {
            run.take_repeated(step)
                .map_err(|message| format!("in round {round}, {message}"))?;
            if *step == Step::Input(InputStep::Refresh) && run.last_refresh_drew() == Some(false) {
                return Ok(());
            }
        }
    }
    Err(format!(
        "expected a refresh to draw no frame within {MOST_REPEATS} rounds, but each drew one"
    ))
}

/// Takes `steps` `rounds` times.
pub fn repeat_rounds(
    run: &mut impl RepeatedSteps,
    rounds: u32,
    steps: &[Step],
) -> Result<(), String> {
    for round in 1..=rounds {
        for step in steps {
            run.take_repeated(step)
                .map_err(|message| format!("in round {round}, {message}"))?;
        }
    }
    Ok(())
}

impl RepeatedSteps for ScriptRun {
    fn take_repeated(&mut self, step: &Step) -> Result<(), String> {
        self.take_one(step)
    }

    fn last_refresh_drew(&self) -> Option<bool> {
        self.last_refresh_drew
    }
}
